use crate::com::*;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

#[link(name = "user32")]
extern "system" {
    fn SetTimer(h: usize, id: usize, ms: u32, f: unsafe extern "system" fn(usize, u32, usize, u32)) -> usize;
    fn KillTimer(h: usize, id: usize) -> i32;
}
#[link(name = "kernel32")]
extern "system" { fn GetTickCount() -> u32; }

const DURATION_MS: u32 = 250;
const VTBL_SLOTS: [usize; 2] = [0xa9b480, 0xa9ccb0];
const CHANGE_VIEW: usize = 0x523d50;
type ChangeView = unsafe extern "system" fn(*mut Obj, *mut Obj, *mut Obj, *mut Obj, *mut u8) -> Hr;
static ORIG: AtomicUsize = AtomicUsize::new(0);

struct Anim { sv: *mut Obj, from: [f64; 2], to: [f64; 2], start: u32 }
thread_local! {
    static ANIMS: RefCell<Vec<Anim>> = const { RefCell::new(Vec::new()) };
    static TIMER: Cell<usize> = const { Cell::new(0) };
}

pub unsafe fn hook(m: *mut u8) {
    for rva in VTBL_SLOTS {
        let e = m.add(rva) as *mut usize;
        if *e != m.add(CHANGE_VIEW) as usize { crate::diag::trace("change view: vtable not found, carousel scrolling left unanimated"); continue; }
        ORIG.store(*e, Relaxed);
        crate::diag::patch(e as *mut u8, &(change_view as *const () as usize).to_le_bytes());
    }
    for rva in WHEEL_SLOTS {
        let e = m.add(rva) as *mut usize;
        if *e != m.add(ON_WHEEL) as usize { crate::diag::trace("wheel: vtable not found, rows take the wheel from the page"); continue; }
        ORIG_WHEEL.store(*e, Relaxed);
        crate::diag::patch(e as *mut u8, &(on_wheel as *const () as usize).to_le_bytes());
    }
}

/// ScrollViewer::OnPointerWheelChanged in the two IControlOverrides tables. Apple's rows (AMP.UI.Controls.dll, ShelfView) forbid vertical
/// scrolling and mean a normal wheel to move the page: they switch horizontal scrolling off at each turn of it. Here the row still took
/// it and went sideways. A list that forbids vertical scrolling now leaves the vertical wheel to what lies behind it.
const WHEEL_SLOTS: [usize; 2] = [0xa9acd0, 0xa9c500];
const ON_WHEEL: usize = 0x897100;
const IID_ISCROLLVIEWER: Guid = Guid(0x1dc28c2e, 0x996c, 0x5394, [0x89, 0xc3, 0x4d, 0xc6, 0x56, 0xb4, 0xad, 0x46]);
static ORIG_WHEEL: AtomicUsize = AtomicUsize::new(0);

unsafe fn get<T: Default>(o: *mut Obj, i: usize) -> Option<T> {
    let mut v = T::default();
    (slot::<unsafe extern "system" fn(*mut Obj, *mut T) -> Hr>(o, i)(o, &mut v) >= 0).then_some(v)
}
unsafe fn is_vertical(args: *mut Obj) -> bool {
    let mut point = std::ptr::null_mut();
    if slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *mut *mut Obj) -> Hr>(args, 11)(args, std::ptr::null_mut(), &mut point) < 0 || point.is_null() { return false; }
    let mut props: *mut Obj = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(point, 11)(point, &mut props);
    release(point);
    if props.is_null() { return false; }
    let sideways = get::<u8>(props, 10);
    release(props);
    sideways == Some(0)
}
unsafe extern "system" fn on_wheel(this: *mut Obj, args: *mut Obj) -> Hr {
    if !args.is_null() {
        let sv = qi(this, &IID_ISCROLLVIEWER);
        if !sv.is_null() {
            let (across, down) = (get::<i32>(sv, 24), get::<i32>(sv, 26));   // HorizontalScrollMode, VerticalScrollMode: 0 = disabled
            release(sv);
            if down == Some(0) && is_vertical(args) {
                static N: AtomicUsize = AtomicUsize::new(0);
                if N.fetch_add(1, Relaxed) < 6 { crate::diag::trace(&format!("wheel: left to the page by a row, its horizontal scroll mode {across:?}")); }
                return S_OK;
            }
        }
    }
    std::mem::transmute::<usize, unsafe extern "system" fn(*mut Obj, *mut Obj) -> Hr>(ORIG_WHEEL.load(Relaxed))(this, args)
}

unsafe fn get_f64(o: *mut Obj, i: usize) -> Option<f64> {
    let mut v = 0.0;
    (slot::<unsafe extern "system" fn(*mut Obj, *mut f64) -> Hr>(o, i)(o, &mut v) >= 0).then_some(v)
}

unsafe extern "system" fn change_view(sv: *mut Obj, h: *mut Obj, v: *mut Obj, zoom: *mut Obj, result: *mut u8) -> Hr {
    let orig = std::mem::transmute::<usize, ChangeView>(ORIG.load(Relaxed));
    let from = match (get_f64(sv, 40), get_f64(sv, 45)) { (Some(x), Some(y)) if zoom.is_null() => [x, y], _ => return orig(sv, h, v, zoom, result) };
    let target = |r: *mut Obj, cur: f64| if r.is_null() { Some(cur) } else { get_f64(r, 6) };
    let Some(to) = target(h, from[0]).zip(target(v, from[1])).map(|(x, y)| [x, y]) else { return orig(sv, h, v, zoom, result) };
    slot::<unsafe extern "system" fn(*mut Obj) -> u32>(sv, 1)(sv);
    let old = ANIMS.with(|a| { let mut a = a.borrow_mut(); let old = a.iter().position(|e| e.sv == sv).map(|i| a.remove(i)); a.push(Anim { sv, from, to, start: GetTickCount() }); old });
    if let Some(o) = old { release(o.sv); }
    if TIMER.get() == 0 { TIMER.set(SetTimer(0, 0, 10, tick)); }
    if !result.is_null() { *result = 1; }
    S_OK
}

unsafe extern "system" fn tick(_: usize, _: u32, _: usize, _: u32) {
    let now = GetTickCount();
    let list = ANIMS.with(|a| std::mem::take(&mut *a.borrow_mut()));
    let mut kept = Vec::new();
    for a in list {
        let elapsed = now.wrapping_sub(a.start);
        for (k, s) in [(0, 80), (1, 81)] {
            if a.from[k] != a.to[k] { slot::<unsafe extern "system" fn(*mut Obj, f64) -> Hr>(a.sv, s)(a.sv, crate::geom::ease_out(a.from[k], a.to[k], elapsed, DURATION_MS)); }
        }
        if elapsed < DURATION_MS { kept.push(a) } else { release(a.sv) }
    }
    ANIMS.with(|a| {
        let mut a = a.borrow_mut();
        for k in kept { if a.iter().any(|e| e.sv == k.sv) { release(k.sv) } else { a.push(k) } }
        if a.is_empty() { KillTimer(0, TIMER.replace(0)); }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    static MODES: [AtomicUsize; 3] = [AtomicUsize::new(2), AtomicUsize::new(0), AtomicUsize::new(0)];   // horizontal and vertical scroll mode, horizontal wheel
    static PASSED: AtomicUsize = AtomicUsize::new(0);
    static REFS: AtomicUsize = AtomicUsize::new(0);
    static mut OBJ: Obj = Obj { vtbl: std::ptr::null() };
    unsafe extern "system" fn query(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr { if *iid != IID_ISCROLLVIEWER { return E_NOINTERFACE; } REFS.fetch_add(1, Relaxed); *out = o; S_OK }
    unsafe extern "system" fn free(_: *mut Obj) -> u32 { REFS.fetch_sub(1, Relaxed); 1 }
    unsafe extern "system" fn mode<const I: usize>(_: *mut Obj, v: *mut i32) -> Hr { *v = MODES[I].load(Relaxed) as i32; S_OK }
    unsafe extern "system" fn sideways(_: *mut Obj, v: *mut u8) -> Hr { *v = MODES[2].load(Relaxed) as u8; S_OK }
    unsafe extern "system" fn original(_: *mut Obj, _: *mut Obj) -> Hr { PASSED.fetch_add(1, Relaxed); 7 }
    // slot 11 is GetCurrentPoint(element, out) of the arguments and get_Properties(out) of the point
    unsafe extern "system" fn point(_: *mut Obj, _: *mut Obj, out: *mut *mut Obj) -> Hr { REFS.fetch_add(1, Relaxed); *out = &raw mut POINT; S_OK }
    unsafe extern "system" fn props(_: *mut Obj, out: *mut *mut Obj) -> Hr { REFS.fetch_add(1, Relaxed); *out = &raw mut OBJ; S_OK }
    static mut POINT: Obj = Obj { vtbl: std::ptr::null() };
    static mut ARGS: Obj = Obj { vtbl: std::ptr::null() };
    #[test]
    fn wheel_over_a_row() { unsafe {
        let table = |eleven: *const ()| { let mut t = vec![std::ptr::null(); 30]; t[0] = query as *const (); t[2] = free as *const (); t[10] = sideways as *const (); t[11] = eleven; t[24] = mode::<0> as *const (); t[26] = mode::<1> as *const (); Vec::leak(t).as_ptr() };
        OBJ.vtbl = table(std::ptr::null()); POINT.vtbl = table(props as *const ()); ARGS.vtbl = table(point as *const ());
        ORIG_WHEEL.store(original as *const () as usize, Relaxed);
        let turn = |across: usize, down: usize, side: usize| { for (m, v) in MODES.iter().zip([across, down, side]) { m.store(v, Relaxed); } let before = PASSED.load(Relaxed); let r = on_wheel(&raw mut OBJ, &raw mut ARGS); (r, PASSED.load(Relaxed) - before) };
        assert_eq!(turn(2, 0, 0), (S_OK, 0));   // a row, normal wheel: left to the page
        assert_eq!(turn(0, 0, 0), (S_OK, 0));
        assert_eq!(turn(2, 0, 1), (7, 1));      // a row, wheel to the side: the row
        assert_eq!(turn(2, 1, 0), (7, 1));      // a page
        assert_eq!(turn(0, 2, 0), (7, 1));
        assert_eq!(REFS.load(Relaxed), 0);
    } }
}
