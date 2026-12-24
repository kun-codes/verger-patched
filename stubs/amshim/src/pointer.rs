use crate::pointerconv::{translate, wheel_steps, WHEEL_SPLIT};
use std::ffi::c_void;
use std::sync::Mutex;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct PointerInfo {
    pub ty: u32, id: u32, frame: u32, pub flags: u32, device: usize, hwnd: usize,
    pub px: [i32; 2], pub himetric: [i32; 2], px_raw: [i32; 2], himetric_raw: [i32; 2],
    pub time: u32, history: u32, input_data: i32, keys: u32, perf: u64, change: u32,
}
const _: () = assert!(std::mem::size_of::<PointerInfo>() == 96);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Msg { hwnd: usize, message: u32, wparam: usize, lparam: isize, time: u32, pt: [i32; 2] }

#[link(name = "user32")]
extern "system" {
    fn SetWindowsHookExW(id: i32, f: unsafe extern "system" fn(i32, usize, isize) -> isize, m: *mut c_void, tid: u32) -> *mut c_void;
    fn CallNextHookEx(h: *mut c_void, code: i32, w: usize, l: isize) -> isize;
    fn GetSystemMetrics(i: i32) -> i32;
    fn GetWindowThreadProcessId(h: *mut c_void, pid: *mut u32) -> u32;
    fn PostThreadMessageW(tid: u32, msg: u32, w: usize, l: isize) -> i32;
    fn PostMessageW(h: usize, msg: u32, w: usize, l: isize) -> i32;
    fn IsChild(parent: *mut c_void, h: *mut c_void) -> i32;
    fn GetParent(h: *mut c_void) -> *mut c_void;
    fn ClientToScreen(h: *mut c_void, p: *mut [i32; 2]) -> i32;
    fn GetClassNameW(h: *mut c_void, b: *mut u16, n: i32) -> i32;
    fn GetWindowRect(h: *mut c_void, r: *mut [i32; 4]) -> i32;
    fn IsWindow(h: *mut c_void) -> i32;
    fn GetCursorPos(p: *mut [i32; 2]) -> i32;
    fn WindowFromPoint(p: u64) -> usize;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(n: *const u16) -> *mut c_void;
    fn GetProcAddress(m: *mut c_void, name: *const u8) -> *mut c_void;
}
#[link(name = "kernel32")]
extern "system" { fn GetCurrentThreadId() -> u32; fn QueryPerformanceCounter(c: *mut u64) -> i32; fn SetLastError(e: u32); }

static LAST: Mutex<Option<PointerInfo>> = Mutex::new(None);
thread_local! { static CUR: std::cell::Cell<Option<PointerInfo>> = const { std::cell::Cell::new(None) }; }
static RECENT: Mutex<std::collections::VecDeque<PointerInfo>> = Mutex::new(std::collections::VecDeque::new());
static REPOSTED: Mutex<Vec<(usize, PointerInfo)>> = Mutex::new(Vec::new());
static THREADS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static HOOKED: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static DELEGATES: Mutex<Vec<(usize, u32, usize, usize)>> = Mutex::new(Vec::new());
static PENDING: Mutex<Vec<(u32, Msg, usize, usize, PointerInfo)>> = Mutex::new(Vec::new());
const WM_DELIVER: u32 = 0x8000 + 0x3a1;
const WM_CURSOR: u32 = 0x8000 + 0x3a5;

unsafe fn ensure_hook(tid: u32) {
    let mut h = HOOKED.lock().unwrap();
    if !h.contains(&tid) && !SetWindowsHookExW(3, hook, std::ptr::null_mut(), tid).is_null() { h.push(tid); }
}
static SINKS: Mutex<Vec<(usize, usize, usize)>> = Mutex::new(Vec::new());

pub unsafe fn new_sink(mit_window: usize) -> *mut c_void {
    let mut s = SINKS.lock().unwrap();
    let site = SITES.lock().unwrap().iter().rev().copied().find(|h| !s.iter().any(|e| e.2 == *h) && IsWindow(*h as *mut c_void) != 0).unwrap_or(0);
    s.push((0, mit_window, site));
    drop(s);
    hook_attach();
    std::ptr::null_mut()
}
static SITES: Mutex<Vec<usize>> = Mutex::new(Vec::new());
pub fn site_created(hwnd: usize) { SITES.lock().unwrap().push(hwnd); }
unsafe extern "system" fn sink_attached(luid: usize, sink: usize, _ctx: *const c_void) {
    let mut s = SINKS.lock().unwrap();
    let site = SITES.lock().unwrap().iter().copied().find(|h| !s.iter().any(|e| e.2 == *h) && IsWindow(*h as *mut c_void) != 0).unwrap_or(0);
    if let Some(e) = s.iter_mut().rev().find(|e| e.2 == 0) { e.2 = site; }
    let (mut c, h) = ([0u16; 64], site as *mut c_void);
    let n = GetClassNameW(h, c.as_mut_ptr(), 64).max(0) as usize;
    crate::diag::trace(&format!("input sink {luid:#x}/{sink:#x} attached to hwnd {site:#x} [{} parent {:?}], sinks {:x?}", String::from_utf16_lossy(&c[..n]), GetParent(h), *s));
}
unsafe fn hook_attach() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let n: Vec<u16> = "Microsoft.InputStateManager.dll\0".encode_utf16().collect();
        let m = GetModuleHandleW(n.as_ptr()) as *mut u8;
        if !m.is_null() { crate::diag::jump(m.add(0x12420), sink_attached as *const ()); }
        patch_xaml_wheel();
        let n: Vec<u16> = "AMP.Services.dll\0".encode_utf16().collect();
        let services = GetModuleHandleW(n.as_ptr()) as *mut u8;
        if !services.is_null() { crate::emptylist::hook(services); }
        crate::artwork::hook();
        crate::scaler::hook();
    });
}
unsafe fn patch_xaml_wheel() {
    const SITE: usize = 0x89736b;
    let n: Vec<u16> = "Microsoft.UI.Xaml.dll\0".encode_utf16().collect();
    let m = GetModuleHandleW(n.as_ptr()) as *mut u8;
    if m.is_null() { return; }
    patch_xaml_change_view(m);
    crate::artwork::hook_width(m);
    crate::surfaces::hook(m);
    const NEW: [u8; 5] = [0x31, 0xc0, 0x0f, 0x1f, 0x00];
    let cur = std::slice::from_raw_parts(m.add(SITE), 5);
    if cur == NEW { return; }
    if !crate::pointerconv::is_call_to(cur, SITE, 0xd1990) {
        crate::diag::trace("wheel: unknown Microsoft.UI.Xaml.dll build, ScrollViewer wheel left to DirectManipulation");
        return;
    }
    crate::diag::patch(m.add(SITE), &NEW);
}
unsafe fn patch_xaml_change_view(m: *mut u8) {
    const SITE: usize = 0x523e12;
    let cur = std::slice::from_raw_parts(m.add(SITE), 5);
    if cur != [0xc6, 0x44, 0x24, 0x48, 0x00] { crate::diag::trace("change view: unknown Microsoft.UI.Xaml.dll build, animated ChangeView left to DirectManipulation"); return; }
    crate::diag::patch(m.add(SITE + 4), &[1]);
    crate::scrollanim::hook(m);
}
unsafe fn split_wheel(m: &mut Msg) {
    let steps = wheel_steps((m.wparam >> 16) as u16 as i16);
    if steps.len() < 2 { return; }
    let low = m.wparam & 0xffff;
    m.wparam = low | ((steps[0] as u16 as usize) << 16);
    let (hwnd, msg, lparam) = (m.hwnd, m.message, m.lparam);
    std::thread::spawn(move || for s in &steps[1..] {
        std::thread::sleep(std::time::Duration::from_millis(16));
        PostMessageW(hwnd, msg, low | WHEEL_SPLIT | ((*s as u16 as usize) << 16), lparam);
    });
}
fn delegate_of(hwnd: usize) -> Option<(usize, u32, usize, usize)> {
    let sinks = SINKS.lock().unwrap().clone();
    let (site, mit) = sinks.iter().find(|e| e.2 != 0 && unsafe {
        e.2 == hwnd || GetParent(e.2 as *mut c_void) as usize == hwnd || IsChild(e.2 as *mut c_void, hwnd as *mut c_void) != 0
    }).map(|e| (e.2, e.1))?;
    DELEGATES.lock().unwrap().iter().find(|d| d.0 == mit).map(|d| (site, d.1, d.2, d.3))
}

/// The pointer shape the input thread asked for last, until the thread that owns the window has applied it.
static CURSOR: Mutex<Option<usize>> = Mutex::new(None);
unsafe fn real_set_cursor(h: usize) -> usize {
    static REAL: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let f = *REAL.get_or_init(|| { let n: Vec<u16> = "user32.dll\0".encode_utf16().collect(); GetProcAddress(GetModuleHandleW(n.as_ptr()), b"SetCursor\0".as_ptr()) as usize });
    std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> usize>(f)(h)
}
/// WinUI sets the pointer shape on the thread of its input window, not on that of the window the user sees. Windows shares
/// the shape between the two, Wine listens only to the thread that owns the window under the pointer. Without this the
/// shape of the window's edge (a resize arrow) stays over the whole page, and hands and text cursors never show.
#[export_name = "SetCursor"]
pub unsafe extern "system" fn set_cursor(h: usize) -> usize {
    let prev = real_set_cursor(h);
    let me = GetCurrentThreadId();
    let thread_of = |w: usize| GetWindowThreadProcessId(w as *mut c_void, std::ptr::null_mut());
    let sinks = SINKS.lock().unwrap().clone();
    let owner = sinks.iter().rev().filter(|e| e.2 != 0 && thread_of(e.1) == me).map(|e| thread_of(e.2)).find(|t| *t != 0).unwrap_or(0);
    if owner != 0 && owner != me {
        ensure_hook(owner);
        *CURSOR.lock().unwrap() = Some(h);
        PostThreadMessageW(owner, WM_CURSOR, 0, 0);
    }
    prev
}
unsafe fn apply_cursor() {
    let Some(h) = CURSOR.lock().unwrap().take() else { return };
    let mut p = [0i32; 2];
    GetCursorPos(&mut p);
    let under = WindowFromPoint(p[0] as u32 as u64 | (p[1] as u32 as u64) << 32);
    // Over an edge or a title bar the window itself has the say.
    if under != 0 && delegate_of(under).is_some() { real_set_cursor(h); }
}

unsafe extern "system" fn hook(code: i32, w: usize, l: isize) -> isize {
    if code == 0 && w == 1 {
        let m = &mut *(l as *mut Msg);
        if m.hwnd == 0 && m.message == crate::dragdrop::WM_DRAG { crate::dragdrop::pump(); m.message = 0; }
        if m.hwnd != 0 && m.message == crate::screen::WM_SCALE { m.message = 0; crate::screen::changed(m.hwnd, m.wparam as u64, m.lparam as u32); }
        if m.hwnd != 0 && m.message == crate::screen::WM_STATE_SIZE { m.message = 0; crate::screen::state_size(m.hwnd, m.wparam as u32, (m.wparam as u64 >> 32) as u32, m.lparam as u32); }
        if m.hwnd != 0 && m.message == crate::screen::WM_REDRAW { m.message = 0; crate::diag::trace("screen: drawn again for the desktop"); crate::dcomp::redraw(); }
        if m.hwnd == 0 && m.message == WM_CURSOR { apply_cursor(); m.message = 0; }
        if m.hwnd == 0 && m.message == crate::surfaces::WM_LAST { m.message = 0; crate::surfaces::let_go(); }
        if m.hwnd != 0 && m.message == crate::screen::WM_POINTER_PLACE { m.message = 0; crate::folders::pointer_known(); }
        if crate::folders::drop_click(m.message) { m.message = 0; }
        if m.hwnd == 0 && m.message == WM_DELIVER {
            let tid = GetCurrentThreadId();
            let mine: Vec<_> = { let mut p = PENDING.lock().unwrap(); let (a, b) = p.drain(..).partition(|e| e.0 == tid); *p = b; a };
            for (_, mut msg, cb, ctx, info) in mine {
                if crate::dragdrop::active() { crate::dragdrop::pointer(info.flags, info.px); if info.flags & 4 != 0 { continue; } }
                CUR.with(|c| c.set(Some(info)));
                let r = std::mem::transmute::<usize, unsafe extern "system" fn(*mut Msg, usize) -> isize>(cb)(&mut msg, ctx);
                if r == 1 { delegated_input_verdict(&msg, 1); }
                static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                if N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 6 { crate::diag::trace(&format!("delegated {:#x} to callback: {r}", msg.message)); }
            }
            m.message = 0;
            return CallNextHookEx(std::ptr::null_mut(), code, w, l);
        }
        let delegate = if translate(m.message, m.wparam).is_some() { delegate_of(m.hwnd) } else { None };
        if delegate.is_some() && !matches!(m.message, 0x20a | 0x20e) {
            let mut p = [m.lparam as i16 as i32, (m.lparam >> 16) as i16 as i32];
            if ClientToScreen(m.hwnd as *mut c_void, &mut p) != 0 { m.pt = p; }
        }
        if let Some(d) = delegate { m.hwnd = d.0; }
        if (0x245..=0x24f).contains(&m.message) {
            let mut q = REPOSTED.lock().unwrap();
            if let Some(k) = q.iter().position(|e| e.0 == m.hwnd) { let (_, i) = q.remove(k); CUR.with(|c| c.set(Some(i))); }
        }
        if delegate.is_none() && !THREADS.lock().unwrap().contains(&GetCurrentThreadId()) { return CallNextHookEx(std::ptr::null_mut(), code, w, l); }
        if matches!(m.message, 0x20a | 0x20e) {
            if m.wparam & WHEEL_SPLIT != 0 { m.wparam &= !WHEEL_SPLIT; } else { split_wheel(m); }
        }
        {
            static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            if (0x200..=0x20e).contains(&m.message) && N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 6 {
                crate::diag::trace(&format!("pointer hook: msg {:#x} hwnd {:#x} parent {:?} pt {:?}", m.message, m.hwnd, GetParent(m.hwnd as *mut c_void), m.pt));
            }
        }
        if let Some(p) = translate(m.message, m.wparam) {
            let mut last = LAST.lock().unwrap();
            let frame = last.map_or(1, |i| i.frame.wrapping_add(1));
            let mut perf = 0;
            QueryPerformanceCounter(&mut perf);
            let info = PointerInfo {
                ty: 4, id: 1, frame, flags: p.flags, hwnd: m.hwnd, px: m.pt, px_raw: m.pt,
                time: m.time, history: 1, input_data: p.wheel as i32, keys: m.wparam as u32 & 0xc, perf, change: p.change, ..Default::default()
            };
            *last = Some(info);
            { let mut r = RECENT.lock().unwrap(); if r.len() >= 64 { r.pop_front(); } r.push_back(info); }
            CUR.with(|c| c.set(Some(info)));
            m.message = p.msg;
            m.wparam = 1 | ((p.hiword as usize) << 16);
            m.lparam = ((m.pt[1] as u16 as isize) << 16) | m.pt[0] as u16 as isize;
            if let Some((hwnd, tid, cb, ctx)) = delegate {
                let mut msg = *m;
                let _ = hwnd;
                drop(last);
                PENDING.lock().unwrap().push((tid, msg, cb, ctx, info));
                PostThreadMessageW(tid, WM_DELIVER, 0, 0);
                m.message = 0;
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, w, l)
}

/// A message for the hook on another thread.
pub unsafe fn wake(tid: u32, msg: u32) { ensure_hook(tid); PostThreadMessageW(tid, msg, 0, 0); }
unsafe fn enable_for_thread() -> i32 { enable_on(GetCurrentThreadId()) }
unsafe fn enable_on(tid: u32) -> i32 {
    ensure_hook(tid);
    let mut t = THREADS.lock().unwrap();
    if !t.contains(&tid) { t.push(tid); crate::diag::trace(&format!("EnableMouseInPointer on thread {tid}")); }
    1
}

#[export_name = "DelegateInput"]
pub unsafe extern "system" fn delegate_input(tid: u32, cb: usize, ctx: usize, hwnd: *mut c_void, _flags: u32, _x: u32) -> i32 {
    if cb == 0 || hwnd.is_null() { SetLastError(87); return 0; }
    let owner = GetWindowThreadProcessId(hwnd, std::ptr::null_mut());
    ensure_hook(tid);
    if owner != 0 { ensure_hook(owner); }
    DELEGATES.lock().unwrap().push((hwnd as usize, tid, cb, ctx));
    let (mut c, mut r) = ([0u16; 64], [0i32; 4]);
    let n = GetClassNameW(hwnd, c.as_mut_ptr(), 64).max(0) as usize;
    GetWindowRect(hwnd, &mut r);
    crate::diag::trace(&format!("DelegateInput hwnd {hwnd:?} [{} {r:?} parent {:?}] to thread {tid}", String::from_utf16_lossy(&c[..n]), GetParent(hwnd)));
    1
}

#[export_name = "EnableMouseInPointer"]
pub unsafe extern "system" fn enable_mouse_in_pointer(on: i32) -> i32 { if on != 0 { enable_for_thread() } else { 1 } }
#[export_name = "EnableMouseInPointerForThread"]
pub unsafe extern "system" fn enable_mouse_in_pointer_for_thread() -> i32 { enable_for_thread() }
#[export_name = "EnableMouseInPointerForWindow"]
pub unsafe extern "system" fn enable_mouse_in_pointer_for_window(hwnd: *mut c_void, _on: i32) -> i32 {
    let tid = if hwnd.is_null() { 0 } else { GetWindowThreadProcessId(hwnd, std::ptr::null_mut()) };
    if tid == 0 { enable_for_thread() } else { enable_on(tid) }
}
#[export_name = "IsMouseInPointerEnabled"]
pub unsafe extern "system" fn is_mouse_in_pointer_enabled() -> i32 { THREADS.lock().unwrap().contains(&GetCurrentThreadId()) as i32 }

unsafe fn current(id: u32) -> Option<PointerInfo> {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 6 { crate::diag::trace(&format!("pointer query id {id} from {}", crate::diag::caller(2))); }
    let l = CUR.with(|c| c.get()).or(*LAST.lock().unwrap());
    if id != 1 || l.is_none() { SetLastError(87); return None; }
    l
}

#[export_name = "GetPointerType"]
pub unsafe extern "system" fn get_pointer_type(id: u32, ty: *mut u32) -> i32 {
    if id != 1 || ty.is_null() { SetLastError(87); return 0; }
    *ty = 4;
    1
}
#[export_name = "GetPointerInfo"]
pub unsafe extern "system" fn get_pointer_info(id: u32, out: *mut PointerInfo) -> i32 {
    match current(id) { Some(i) if !out.is_null() => { *out = i; 1 } _ => 0 }
}
unsafe fn one(id: u32, count: *mut u32, out: *mut PointerInfo) -> i32 {
    let Some(i) = current(id) else { return 0 };
    if count.is_null() { SetLastError(87); return 0; }
    if out.is_null() || *count < 1 { *count = 1; return if out.is_null() { 1 } else { SetLastError(122); 0 }; }
    *count = 1;
    *out = i;
    1
}
#[export_name = "GetPointerFrameInfo"]
pub unsafe extern "system" fn get_pointer_frame_info(id: u32, count: *mut u32, out: *mut PointerInfo) -> i32 { one(id, count, out) }
#[export_name = "GetPointerInfoHistory"]
pub unsafe extern "system" fn get_pointer_info_history(id: u32, count: *mut u32, out: *mut PointerInfo) -> i32 { one(id, count, out) }
#[export_name = "GetPointerFrameInfoHistory"]
pub unsafe extern "system" fn get_pointer_frame_info_history(id: u32, entries: *mut u32, count: *mut u32, out: *mut PointerInfo) -> i32 {
    if !entries.is_null() { *entries = 1; }
    one(id, count, out)
}
#[export_name = "GetPointerTouchInfo"]
pub unsafe extern "system" fn get_pointer_touch_info(_: u32, _: *mut c_void) -> i32 { SetLastError(1629); 0 }
#[export_name = "GetPointerPenInfo"]
pub unsafe extern "system" fn get_pointer_pen_info(_: u32, _: *mut c_void) -> i32 { SetLastError(1629); 0 }
#[export_name = "GetPointerDeviceRects"]
pub unsafe extern "system" fn get_pointer_device_rects(_: *mut c_void, dev: *mut [i32; 4], disp: *mut [i32; 4]) -> i32 {
    let r = [GetSystemMetrics(76), GetSystemMetrics(77), GetSystemMetrics(76) + GetSystemMetrics(78), GetSystemMetrics(77) + GetSystemMetrics(79)];
    if !dev.is_null() { *dev = r; }
    if !disp.is_null() { *disp = r; }
    1
}
#[export_name = "GetPointerInputTransform"]
pub unsafe extern "system" fn get_pointer_input_transform(id: u32, n: u32, out: *mut [f32; 16]) -> i32 {
    if current(id).is_none() || out.is_null() { return 0; }
    for i in 0..n.max(1) as usize {
        let mut m = [0f32; 16];
        m[0] = 1.0; m[5] = 1.0; m[10] = 1.0; m[15] = 1.0;
        *out.add(i) = m;
    }
    1
}
#[export_name = "GetPointerDeviceProperties"]
pub unsafe extern "system" fn get_pointer_device_properties(_: *mut c_void, count: *mut u32, _: *mut c_void) -> i32 {
    if !count.is_null() { *count = 0; }
    1
}
#[export_name = "GetPointerCursorId"]
pub unsafe extern "system" fn get_pointer_cursor_id(id: u32, out: *mut u32) -> i32 {
    if current(id).is_none() || out.is_null() { return 0; }
    *out = 0;
    1
}

#[export_name = "amshim_delegated_input_verdict"]
pub unsafe extern "system" fn delegated_input_verdict(m: *const Msg, option: u32) -> i32 {
    if m.is_null() { return 0; }
    let m = &*m;
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 6 { crate::diag::trace(&format!("delegated input verdict {option} for {:#x} hwnd {:#x}", m.message, m.hwnd)); }
    let mit = SINKS.lock().unwrap().iter().find(|e| e.2 == m.hwnd).map_or(m.hwnd, |e| e.1);
    if option == 1 {
        let info = CUR.with(|c| c.get()).filter(|i| i.time == m.time && i.px == m.pt)
            .or_else(|| RECENT.lock().unwrap().iter().rev().find(|i| i.time == m.time && i.px == m.pt).copied());
        if let Some(i) = info { let mut q = REPOSTED.lock().unwrap(); if q.len() >= 256 { q.remove(0); } q.push((mit as usize, i)); }
        PostMessageW(mit, m.message, m.wparam, m.lparam);
    }
    1
}

#[no_mangle]
pub extern "system" fn amshim_dpi_convert_point(_pt: *mut [i32; 2], _to: isize, _from: isize) -> i32 { 1 }

#[no_mangle]
pub extern "system" fn TF_Notify(_msg: u32, _w: usize, _l: isize) -> i32 { 0 }
