pub fn insert_index(children: &[usize], insert_above: bool, reference: Option<usize>) -> usize {
    match reference.and_then(|r| children.iter().position(|&c| c == r)) {
        Some(i) => if insert_above { i + 1 } else { i },
        None => if insert_above { children.len() } else { 0 },
    }
}

/// 2D affine matrix in the order of D2D1_MATRIX_3X2_F: x' = x*m[0] + y*m[2] + m[4], y' = x*m[1] + y*m[3] + m[5].
pub type Affine = [f32; 6];
/// "No limit" for clip rectangles.
pub const FAR: f32 = 2097152.0;

/// First `a`, then `b`.
pub fn mul(a: &Affine, b: &Affine) -> Affine {
    [a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3], a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3],
     a[4] * b[0] + a[5] * b[2] + b[4], a[4] * b[1] + a[5] * b[3] + b[5]]
}
/// The rectangle around the transformed rectangle.
pub fn bounds(m: &Affine, r: [f32; 4]) -> [f32; 4] {
    let p = [(r[0], r[1]), (r[2], r[1]), (r[0], r[3]), (r[2], r[3])].map(|(x, y)| (x * m[0] + y * m[2] + m[4], x * m[1] + y * m[3] + m[5]));
    let f = |v: fn(&(f32, f32)) -> f32, g: fn(f32, f32) -> f32| p[1..].iter().map(v).fold(v(&p[0]), g);
    [f(|p| p.0, f32::min), f(|p| p.1, f32::min), f(|p| p.0, f32::max), f(|p| p.1, f32::max)]
}
/// Whole pixels when the matrix only moves.
pub fn translation(m: &Affine) -> Option<(i32, i32)> {
    let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
    (near(m[0], 1.0) && near(m[1], 0.0) && near(m[2], 0.0) && near(m[3], 1.0)).then(|| (m[4].round() as i32, m[5].round() as i32))
}

pub fn clip_copy(x: i32, y: i32, sw: u32, sh: u32, bw: u32, bh: u32) -> Option<(u32, u32, [u32; 4])> {
    let (l, t) = ((-x).max(0), (-y).max(0));
    let r = (sw as i64).min(bw as i64 - x as i64);
    let b = (sh as i64).min(bh as i64 - y as i64);
    if (l as i64) >= r || (t as i64) >= b { return None; }
    Some(((x + l) as u32, (y + t) as u32, [l as u32, t as u32, r as u32, b as u32]))
}

pub fn bmp(w: u32, h: u32, pitch: usize, px: &[u8]) -> Vec<u8> {
    let row = w as usize * 4;
    let size = 54 + row * h as usize;
    let mut v = Vec::with_capacity(size);
    v.extend_from_slice(b"BM");
    v.extend_from_slice(&(size as u32).to_le_bytes());
    v.extend_from_slice(&[0, 0, 0, 0]);
    v.extend_from_slice(&54u32.to_le_bytes());
    v.extend_from_slice(&40u32.to_le_bytes());
    v.extend_from_slice(&(w as i32).to_le_bytes());
    v.extend_from_slice(&(-(h as i32)).to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&32u16.to_le_bytes());
    v.extend_from_slice(&[0u8; 24]);
    for y in 0..h as usize { v.extend_from_slice(&px[y * pitch..y * pitch + row]); }
    v
}

#[cfg(windows)]
pub use win::*;

#[cfg(windows)]
mod win {
    use super::{bmp, bounds, clip_copy, insert_index, mul, translation, Affine, FAR};
    use crate::geom::Rect;
    use crate::com::*;
    use crate::diag::trace;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
    use std::sync::{LazyLock, Mutex};

    const fn g(a: u32, b: u16, c: u16, d: [u8; 8]) -> Guid { Guid(a, b, c, d) }
    const IID_DEVICE: Guid = g(0xc37ea93a, 0xe7aa, 0x450d, [0xb1, 0x6f, 0x97, 0x46, 0xcb, 0x04, 0x07, 0xf3]);
    const IID_DEVICE2: Guid = g(0x75f6468d, 0x1b8e, 0x447c, [0x9b, 0xc6, 0x75, 0xfe, 0xa8, 0x0b, 0x5b, 0x25]);
    const IID_DESKTOP: Guid = g(0x5f4633fe, 0x1e08, 0x4cb8, [0x8c, 0x75, 0xce, 0x24, 0x33, 0x3f, 0x56, 0x02]);
    const IID_DESKTOP_PARTNER: Guid = g(0xd14b6158, 0xc3fa, 0x4bce, [0x9c, 0x1f, 0xb6, 0x1d, 0x86, 0x65, 0xea, 0xb0]);
    const IID_DESKTOP_PARTNER3: Guid = g(0x28d6ad3d, 0xee2a, 0x4bcd, [0x94, 0x19, 0x7d, 0x54, 0x80, 0x04, 0x35, 0xb1]);
    const IID_DEVICE_INTERNAL: Guid = g(0x6b556968, 0x2d25, 0x11e2, [0x99, 0xf6, 0x8b, 0xc3, 0x60, 0x88, 0x70, 0x9b]);
    const IID_DEVICE3: Guid = g(0x0987cb06, 0xf916, 0x48bf, [0x8d, 0x35, 0xce, 0x76, 0x41, 0x78, 0x1b, 0xd9]);
    const IID_VISUAL: Guid = g(0x4d93059d, 0x097b, 0x4651, [0x9a, 0x60, 0xf0, 0xf2, 0x51, 0x16, 0xe2, 0xf3]);
    const IID_VISUAL2: Guid = g(0xe8de1639, 0x4331, 0x4b26, [0xbc, 0x5f, 0x6a, 0x32, 0x1d, 0x34, 0x7a, 0x85]);
    const IID_VISUAL_DEBUG: Guid = g(0xfed2b808, 0x5eb4, 0x43a0, [0xae, 0xa3, 0x35, 0xf6, 0x52, 0x80, 0xf9, 0x1b]);
    const IID_VISUAL3: Guid = g(0x2775f462, 0xb6c1, 0x4015, [0xb0, 0xbe, 0xb3, 0xe7, 0xd6, 0xa4, 0x97, 0x6d]);
    const IID_VISUAL_PARTNER: Guid = g(0x2c4eef28, 0x1bc0, 0x4736, [0xb7, 0xdd, 0xb6, 0x26, 0x92, 0xf9, 0xbd, 0x67]);
    const IID_TARGET: Guid = g(0xeacdd04c, 0x117e, 0x4e17, [0x88, 0xf4, 0xd1, 0xb1, 0x2b, 0x0e, 0x3d, 0x89]);
    const IID_SURFACE: Guid = g(0xbb8a4953, 0x2c99, 0x4f5a, [0x96, 0xf5, 0x48, 0x19, 0x02, 0x7f, 0xa3, 0xac]);
    const IID_VSURFACE: Guid = g(0xae471c51, 0x5f53, 0x4a24, [0x8d, 0x3e, 0xd0, 0xc3, 0x9c, 0x30, 0xb3, 0xf0]);
    const IID_SURFACE_INTERNAL: Guid = g(0x5680c979, 0x14c8, 0x48b5, [0x8b, 0x92, 0x32, 0x47, 0x37, 0x9f, 0xd9, 0x07]);
    const IID_SURFACE_FACTORY: Guid = g(0xe334bc12, 0x3937, 0x4e02, [0x85, 0xeb, 0xfc, 0xf4, 0xeb, 0x30, 0xd2, 0xc8]);
    const IID_D3D11_DEVICE: Guid = g(0xdb6f6ddb, 0xac77, 0x4e88, [0x82, 0x53, 0x81, 0x9d, 0xf9, 0xbb, 0xf1, 0x40]);
    const IID_TEXTURE2D: Guid = g(0x6f15aaf2, 0xd208, 0x4e89, [0x9a, 0xb4, 0x48, 0x95, 0x35, 0xd3, 0x4f, 0x9c]);
    const IID_DXGI_DEVICE: Guid = g(0x54ec77fa, 0x1377, 0x44e6, [0x8c, 0x32, 0x88, 0xfd, 0x5f, 0x44, 0xc8, 0x4c]);
    const IID_DXGI_FACTORY2: Guid = g(0x50c83a1c, 0xe072, 0x4c48, [0x87, 0xb0, 0x36, 0x30, 0xfa, 0x36, 0xa6, 0xd0]);

    const FMT_B8G8R8A8: u32 = 87;

    #[link(name = "user32")]
    extern "system" { fn GetClientRect(h: *mut c_void, r: *mut [i32; 4]) -> i32; fn GetClassNameW(h: *mut c_void, b: *mut u16, n: i32) -> i32; fn InternalGetWindowText(h: *mut c_void, b: *mut u16, n: i32) -> i32; fn GetAncestor(h: *mut c_void, f: u32) -> *mut c_void; fn IsWindowVisible(h: *mut c_void) -> i32; fn PostMessageW(h: *mut c_void, msg: u32, w: usize, l: isize) -> i32; }
    #[link(name = "kernel32")]
    extern "system" {
        fn QueryPerformanceCounter(v: *mut i64) -> i32;
        fn QueryPerformanceFrequency(v: *mut i64) -> i32;
        fn CreateEventW(a: *mut c_void, manual: i32, init: i32, name: *const u16) -> *mut c_void;
        fn SetEvent(h: *mut c_void) -> i32;
        fn CloseHandle(h: *mut c_void) -> i32;
        fn GetCurrentProcess() -> *mut c_void;
        fn DuplicateHandle(sp: *mut c_void, h: *mut c_void, tp: *mut c_void, out: *mut *mut c_void, access: u32, inherit: i32, opts: u32) -> i32;
        fn LoadLibraryW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(m: *mut c_void, name: *const u8) -> *mut c_void;
    }

    fn gs(i: &Guid) -> String {
        format!("{{{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{}}}", i.0, i.1, i.2, i.3[0], i.3[1],
                i.3[2..].iter().map(|b| format!("{b:02x}")).collect::<String>())
    }

    struct Own(*mut Obj);
    unsafe impl Send for Own {}
    unsafe impl Sync for Own {}
    impl Own {
        unsafe fn add(o: *mut Obj) -> Own { slot::<unsafe extern "system" fn(*mut Obj) -> u32>(o, 1)(o); Own(o) }
    }
    impl Clone for Own { fn clone(&self) -> Own { unsafe { Own::add(self.0) } } }
    impl Drop for Own { fn drop(&mut self) { if !self.0.is_null() { unsafe { release(self.0) } } } }

    #[repr(C)]
    struct Com<T> { vt: *const *const (), refs: AtomicU32, d: T }
    /// With AMSHIM_TRACE: how many objects of each kind live; written when a window's target goes, to see what a window leaves behind.
    static LIVE: Mutex<std::collections::BTreeMap<&'static str, i64>> = Mutex::new(std::collections::BTreeMap::new());
    fn count<T>(by: i64) { if crate::diag::tracing() { *LIVE.lock().unwrap().entry(std::any::type_name::<T>().rsplit("::").next().unwrap_or("")).or_insert(0) += by; } }
    fn new_com<T, const N: usize>(vt: &'static Vtbl<N>, d: T) -> *mut Obj {
        count::<T>(1);
        Box::into_raw(Box::new(Com { vt: vt.0.as_ptr(), refs: AtomicU32::new(1), d })) as *mut Obj
    }
    unsafe fn data<'a, T>(o: *mut Obj) -> &'a T { &(*(o as *mut Com<T>)).d }
    unsafe fn is<const N: usize>(o: *mut Obj, vt: &'static Vtbl<N>) -> bool { !o.is_null() && (*o).vtbl == vt.0.as_ptr() }
    unsafe extern "system" fn c_addref<T>(o: *mut Obj) -> u32 { (*(o as *mut Com<T>)).refs.fetch_add(1, Ordering::Relaxed) + 1 }
    unsafe extern "system" fn c_release<T>(o: *mut Obj) -> u32 {
        let n = (*(o as *mut Com<T>)).refs.fetch_sub(1, Ordering::AcqRel) - 1;
        if n == 0 { let _dl = crate::d2d::D2dLock::new(); drop(Box::from_raw(o as *mut Com<T>)); count::<T>(-1); }
        n
    }
    unsafe fn answer(o: *mut Obj, out: *mut *mut Obj) -> Hr {
        slot::<unsafe extern "system" fn(*mut Obj) -> u32>(o, 1)(o);
        *out = o;
        S_OK
    }
    unsafe fn miss(what: &str, iid: *const Guid, out: *mut *mut Obj) -> Hr {
        trace(&format!("dcomp {what} QI miss {}", gs(&*iid)));
        *out = std::ptr::null_mut();
        E_NOINTERFACE
    }
    unsafe extern "system" fn ok(_: *mut Obj) -> Hr { S_OK }

    unsafe extern "system" fn sink_qi(o: *mut Obj, _: *const Guid, out: *mut *mut Obj) -> Hr { *out = o; S_OK }
    static SINK_VTBL: Vtbl<64> = {
        let mut v = [ok as *const (); 64];
        v[0] = sink_qi as *const ();
        v[1] = addref as *const ();
        v[2] = release_static as *const ();
        Vtbl(v)
    };
    static SINK: Obj = Obj { vtbl: SINK_VTBL.0.as_ptr() };
    unsafe extern "system" fn create_sink(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = &SINK as *const Obj as *mut Obj; S_OK }

    struct Effect { opacity: std::sync::atomic::AtomicU32 }
    unsafe extern "system" fn e_qi(o: *mut Obj, _: *const Guid, out: *mut *mut Obj) -> Hr { answer(o, out) }
    unsafe extern "system" fn e_opacity(o: *mut Obj, v: f32) -> Hr { data::<Effect>(o).opacity.store(v.to_bits(), Ordering::Relaxed); S_OK }
    unsafe extern "system" fn e_opacity_anim(_: *mut Obj, _a: *mut Obj) -> Hr { trace("dcomp EffectGroup animated opacity ignored"); S_OK }
    static EFFECT_VTBL: Vtbl<6> = Vtbl([e_qi as *const (), c_addref::<Effect> as *const (), c_release::<Effect> as *const (),
        e_opacity_anim as *const (), e_opacity as *const (), ok as *const ()]);
    unsafe extern "system" fn create_effect_group(_: *mut Obj, out: *mut *mut Obj) -> Hr {
        *out = new_com(&EFFECT_VTBL, Effect { opacity: std::sync::atomic::AtomicU32::new(1f32.to_bits()) });
        S_OK
    }
    unsafe fn hidden(e: &Option<Own>) -> bool { e.as_ref().is_some_and(|e| f32::from_bits(data::<Effect>(e.0).opacity.load(Ordering::Relaxed)) <= 0.0) }

    struct Tex { tex: Own, w: u32, h: u32 }
    struct Surface { d3d: Own, fmt: u32, tex: Mutex<Tex>, opaque: bool, external: Option<Mutex<Affine>> }

    unsafe fn texture(d3d: *mut Obj, w: u32, h: u32, fmt: u32) -> Result<Own, Hr> {
        #[repr(C)]
        struct Desc { w: u32, h: u32, mips: u32, arr: u32, fmt: u32, samples: u32, quality: u32, usage: u32, bind: u32, cpu: u32, misc: u32 }
        let misc = if fmt == FMT_B8G8R8A8 || fmt == 91 { 0x200 } else { 0 };
        let d = Desc { w: w.max(1), h: h.max(1), mips: 1, arr: 1, fmt, samples: 1, quality: 0, usage: 0, bind: 0x20 | 0x8, cpu: 0, misc };
        let mut t = std::ptr::null_mut();
        let hr = slot::<unsafe extern "system" fn(*mut Obj, *const Desc, *const c_void, *mut *mut Obj) -> Hr>(d3d, 5)(d3d, &d, std::ptr::null(), &mut t);
        if hr < 0 { trace(&format!("dcomp CreateTexture2D {w}x{h} fmt {fmt} failed {hr:#x}")); return Err(hr); }
        Ok(Own(t))
    }
    unsafe fn context(d3d: *mut Obj) -> Own {
        let mut c = std::ptr::null_mut();
        slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(d3d, 40)(d3d, &mut c);
        Own(c)
    }
    unsafe fn copy(ctx: *mut Obj, dst: *mut Obj, x: u32, y: u32, src: *mut Obj, bx: [u32; 4]) {
        let b = [bx[0], bx[1], 0, bx[2], bx[3], 1];
        slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, u32, u32, u32, u32, *mut Obj, u32, *const [u32; 6])>(ctx, 46)(ctx, dst, 0, x, y, 0, src, 0, &b);
    }

    unsafe extern "system" fn s_qi(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
        let i = *iid;
        if i == IID_IUNKNOWN || i == IID_SURFACE || i == IID_VSURFACE { return answer(o, out); }
        if i == IID_SURFACE_INTERNAL { *out = new_com(&SURF_INTERNAL_VTBL, Own::add(o)); return S_OK; }
        miss("surface", iid, out)
    }
    unsafe extern "system" fn s_begin(o: *mut Obj, rect: *const [i32; 4], iid: *const Guid, out: *mut *mut Obj, off: *mut [i32; 2]) -> Hr {
        let _dl = crate::d2d::D2dLock::new();
        let t = data::<Surface>(o).tex.lock().unwrap();
        let hr = slot::<unsafe extern "system" fn(*mut Obj, *const Guid, *mut *mut Obj) -> Hr>(t.tex.0, 0)(t.tex.0, iid, out);
        if hr < 0 { trace(&format!("dcomp BeginDraw wants {}", gs(&*iid))); return hr; }
        if FRAMES.load(Ordering::Relaxed) < 5 { trace(&format!("dcomp BeginDraw {o:?} -> {:?} as {} rect {:?}", *out, gs(&*iid), rect.as_ref())); }
        if !off.is_null() { *off = if rect.is_null() { [0, 0] } else { [(*rect)[0], (*rect)[1]] }; }
        if !rect.is_null() { crate::d3d::set_guard(t.tex.0, Some(*rect)); }
        S_OK
    }
    unsafe extern "system" fn s_end(o: *mut Obj) -> Hr {
        let _dl = crate::d2d::D2dLock::new();
        crate::d3d::remove_guard(data::<Surface>(o).tex.lock().unwrap().tex.0);
        S_OK
    }
    unsafe extern "system" fn s_scroll(_: *mut Obj) -> Hr { trace("dcomp Surface::Scroll ignored"); S_OK }
    unsafe extern "system" fn s_resize(o: *mut Obj, w: u32, h: u32) -> Hr {
        let _dl = crate::d2d::D2dLock::new();
        let s = data::<Surface>(o);
        let mut t = s.tex.lock().unwrap();
        if (t.w, t.h) == (w, h) { return S_OK; }
        let new = match texture(s.d3d.0, w, h, s.fmt) { Ok(n) => n, Err(hr) => return hr };
        let ctx = context(s.d3d.0);
        copy(ctx.0, new.0, 0, 0, t.tex.0, [0, 0, t.w.min(w).max(1), t.h.min(h).max(1)]);
        *t = Tex { tex: new, w, h };
        S_OK
    }
    static SURFACE_VTBL: Vtbl<10> = Vtbl([
        s_qi as *const (), c_addref::<Surface> as *const (), c_release::<Surface> as *const (),
        s_begin as *const (), s_end as *const (), ok as *const (), ok as *const (), s_scroll as *const (),
        s_resize as *const (), ok as *const (),
    ]);

    unsafe fn inner(o: *mut Obj) -> *mut Obj { data::<Own>(o).0 }
    unsafe extern "system" fn i_qi(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
        if *iid == IID_SURFACE_INTERNAL { return answer(o, out); }
        s_qi(inner(o), iid, out)
    }
    unsafe extern "system" fn i_begin(o: *mut Obj, rect: *const [i32; 4], iid: *const Guid, out: *mut *mut Obj, off: *mut [i32; 2]) -> Hr { s_begin(inner(o), rect, iid, out, off) }
    unsafe extern "system" fn i_end(o: *mut Obj) -> Hr { s_end(inner(o)) }
    unsafe extern "system" fn i_scroll(o: *mut Obj) -> Hr { s_scroll(inner(o)) }
    unsafe extern "system" fn i_resize(o: *mut Obj, w: u32, h: u32) -> Hr { s_resize(inner(o), w, h) }
    unsafe extern "system" fn i_other<const S: usize>(_: *mut Obj) -> Hr { trace(&format!("dcomp SurfacePartner slot {S} not implemented")); E_NOTIMPL }
    static SURF_INTERNAL_VTBL: Vtbl<15> = Vtbl([
        i_qi as *const (), c_addref::<Own> as *const (), c_release::<Own> as *const (),
        i_begin as *const (), i_end as *const (), ok as *const (), ok as *const (), i_scroll as *const (),
        i_begin as *const (), i_begin as *const (), i_resize as *const (), i_other::<11> as *const (), i_other::<12> as *const (),
        i_other::<13> as *const (), i_other::<14> as *const (),
    ]);

    unsafe fn new_surface(d3d: &Own, w: u32, h: u32, fmt: u32, out: *mut *mut Obj) -> Hr {
        trace(&format!("dcomp CreateSurface {w}x{h} fmt {fmt}"));
        let fmt = if fmt == 0 { FMT_B8G8R8A8 } else { fmt };
        match texture(d3d.0, w, h, fmt) {
            Ok(tex) => { *out = new_com(&SURFACE_VTBL, Surface { d3d: d3d.clone(), fmt, tex: Mutex::new(Tex { tex, w, h }), opaque: false, external: None }); S_OK }
            Err(hr) => { *out = std::ptr::null_mut(); hr }
        }
    }

    unsafe fn d3d_of(dev: *mut Obj) -> Option<Own> {
        if !dev.is_null() {
            let d = qi(dev, &IID_D3D11_DEVICE);
            if !d.is_null() { return Some(Own(d)); }
            trace("dcomp rendering device is not a D3D11 device");
        }
        static OWN: LazyLock<Option<Own>> = LazyLock::new(|| unsafe {
            let mut d = std::ptr::null_mut();
            let hr = crate::d3d::create_device(std::ptr::null_mut(), 1, std::ptr::null_mut(), 0x20, std::ptr::null(), 0, 7, &mut d,
                                       std::ptr::null_mut(), std::ptr::null_mut());
            if hr < 0 { None } else { Some(Own(d)) }
        });
        OWN.clone()
    }

    struct Factory { d3d: Own }
    unsafe extern "system" fn f_qi(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
        if *iid == IID_IUNKNOWN || *iid == IID_SURFACE_FACTORY { return answer(o, out); }
        miss("surface factory", iid, out)
    }
    unsafe extern "system" fn f_create(o: *mut Obj, w: u32, h: u32, fmt: u32, _alpha: u32, out: *mut *mut Obj) -> Hr {
        new_surface(&data::<Factory>(o).d3d, w, h, fmt, out)
    }
    static FACTORY_VTBL: Vtbl<5> = Vtbl([
        f_qi as *const (), c_addref::<Factory> as *const (), c_release::<Factory> as *const (), f_create as *const (), f_create as *const (),
    ]);

    #[derive(Default)]
    struct VisualState { x: f32, y: f32, content: Option<Own>, children: Vec<Own>, portal: Option<usize>, effect: Option<Own>,
        transform: Option<Own>, clip: Option<Own>, opacity: Option<f32>, gone: bool }
    struct Visual { st: Mutex<VisualState> }

    unsafe extern "system" fn v_qi(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
        let i = *iid;
        if i == IID_IUNKNOWN || i == IID_VISUAL || i == IID_VISUAL2 || i == IID_VISUAL_DEBUG || i == IID_VISUAL3 || i == IID_VISUAL_PARTNER { return answer(o, out); }
        miss("visual", iid, out)
    }
    unsafe fn vst<'a>(o: *mut Obj) -> std::sync::MutexGuard<'a, VisualState> { data::<Visual>(o).st.lock().unwrap() }
    unsafe extern "system" fn v_x(o: *mut Obj, x: f32) -> Hr { vst(o).x = x; S_OK }
    unsafe extern "system" fn v_y(o: *mut Obj, y: f32) -> Hr { vst(o).y = y; S_OK }
    unsafe extern "system" fn v_content(o: *mut Obj, c: *mut Obj) -> Hr {
        let _dl = crate::d2d::D2dLock::new();
        trace(&format!("dcomp SetContent visual {o:?} <- {c:?}"));
        let c = if is(c, &SURF_INTERNAL_VTBL) { inner(c) } else { c };
        vst(o).content = if c.is_null() { None } else if is(c, &SURFACE_VTBL) { Some(Own::add(c)) } else {
            trace("dcomp SetContent: unsupported content (not one of our surfaces)");
            None
        };
        S_OK
    }
    unsafe extern "system" fn v_transform(o: *mut Obj, t: *mut Obj) -> Hr {
        let _dl = crate::d2d::D2dLock::new();
        if !t.is_null() && !is_matrix(t) { trace("dcomp SetTransform: only matrix transforms are supported"); }
        vst(o).transform = is_matrix(t).then(|| Own::add(t));
        S_OK
    }
    unsafe extern "system" fn v_matrix(o: *mut Obj, m: *const Affine) -> Hr {
        if m.is_null() { return E_INVALIDARG; }
        let _dl = crate::d2d::D2dLock::new();
        vst(o).transform = Some(Own(new_com(&MATRIX_VTBL, Matrix { m: Mutex::new(*m) })));
        S_OK
    }
    unsafe extern "system" fn v_clip(o: *mut Obj, c: *mut Obj) -> Hr {
        let _dl = crate::d2d::D2dLock::new();
        vst(o).clip = is(c, &CLIP_VTBL).then(|| Own::add(c));
        S_OK
    }
    unsafe extern "system" fn v_opacity(o: *mut Obj, v: f32) -> Hr { vst(o).opacity = Some(v); S_OK }
    unsafe extern "system" fn v_visible(o: *mut Obj, v: i32) -> Hr { vst(o).gone = v == 0; S_OK }

    /// IDCompositionMatrixTransform (3x2) and IDCompositionMatrixTransform3D (4x4, only its 2D part counts). The compositor
    /// places external content (swap chains) with them.
    struct Matrix { m: Mutex<Affine> }
    const IDENTITY: Affine = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    unsafe fn is_matrix(t: *mut Obj) -> bool { is(t, &MATRIX_VTBL) || is(t, &MATRIX3_VTBL) }
    unsafe extern "system" fn m_qi(o: *mut Obj, _: *const Guid, out: *mut *mut Obj) -> Hr { answer(o, out) }
    unsafe extern "system" fn m_set(o: *mut Obj, m: *const Affine) -> Hr {
        if m.is_null() { return E_INVALIDARG; }
        *data::<Matrix>(o).m.lock().unwrap() = *m;
        S_OK
    }
    unsafe extern "system" fn m_element(o: *mut Obj, row: i32, col: i32, v: f32) -> Hr {
        if !(0..3).contains(&row) || !(0..2).contains(&col) { return E_INVALIDARG; }
        data::<Matrix>(o).m.lock().unwrap()[(row * 2 + col) as usize] = v;
        S_OK
    }
    unsafe extern "system" fn m3_set(o: *mut Obj, m: *const [f32; 16]) -> Hr {
        if m.is_null() { return E_INVALIDARG; }
        let m = &*m;
        *data::<Matrix>(o).m.lock().unwrap() = [m[0], m[1], m[4], m[5], m[12], m[13]];
        S_OK
    }
    unsafe extern "system" fn m3_element(o: *mut Obj, row: i32, col: i32, v: f32) -> Hr {
        if !(0..4).contains(&row) || !(0..4).contains(&col) { return E_INVALIDARG; }
        let row = match row { 0 | 1 => row, 3 => 2, _ => return S_OK };
        if col > 1 { return S_OK; }
        m_element(o, row, col, v)
    }
    static MATRIX_VTBL: Vtbl<6> = Vtbl([m_qi as *const (), c_addref::<Matrix> as *const (), c_release::<Matrix> as *const (),
        m_set as *const (), ok as *const (), m_element as *const ()]);
    static MATRIX3_VTBL: Vtbl<6> = Vtbl([m_qi as *const (), c_addref::<Matrix> as *const (), c_release::<Matrix> as *const (),
        m3_set as *const (), ok as *const (), m3_element as *const ()]);
    unsafe extern "system" fn create_matrix(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = new_com(&MATRIX_VTBL, Matrix { m: Mutex::new(IDENTITY) }); S_OK }
    unsafe extern "system" fn create_matrix3(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = new_com(&MATRIX3_VTBL, Matrix { m: Mutex::new(IDENTITY) }); S_OK }

    /// IDCompositionRectangleClip without the corner radii.
    struct Clip { r: Mutex<[f32; 4]> }
    unsafe extern "system" fn cl_qi(o: *mut Obj, _: *const Guid, out: *mut *mut Obj) -> Hr { answer(o, out) }
    unsafe extern "system" fn cl_set<const I: usize>(o: *mut Obj, v: f32) -> Hr { data::<Clip>(o).r.lock().unwrap()[I] = v; S_OK }
    static CLIP_VTBL: Vtbl<27> = {
        let mut v = [ok as *const (); 27];
        v[0] = cl_qi as *const ();
        v[1] = c_addref::<Clip> as *const ();
        v[2] = c_release::<Clip> as *const ();
        v[4] = cl_set::<0> as *const ();
        v[6] = cl_set::<1> as *const ();
        v[8] = cl_set::<2> as *const ();
        v[10] = cl_set::<3> as *const ();
        Vtbl(v)
    };
    unsafe extern "system" fn create_rect_clip(_: *mut Obj, out: *mut *mut Obj) -> Hr {
        *out = new_com(&CLIP_VTBL, Clip { r: Mutex::new([-FAR, -FAR, FAR, FAR]) });
        S_OK
    }
    unsafe extern "system" fn v_effect(o: *mut Obj, e: *mut Obj) -> Hr {
        let _dl = crate::d2d::D2dLock::new();
        vst(o).effect = if !e.is_null() && is(e, &EFFECT_VTBL) { Some(Own::add(e)) } else { None };
        S_OK
    }
    unsafe extern "system" fn v_add(o: *mut Obj, v: *mut Obj, above: i32, reference: *mut Obj) -> Hr {
        let _dl = crate::d2d::D2dLock::new();
        if !is(v, &VISUAL_VTBL) { trace("dcomp AddVisual: foreign visual"); return E_INVALIDARG; }
        let mut s = vst(o);
        let ids: Vec<usize> = s.children.iter().map(|c| c.0 as usize).collect();
        let at = insert_index(&ids, above != 0, (!reference.is_null()).then_some(reference as usize));
        trace(&format!("dcomp AddVisual {o:?} += {v:?} at {at}"));
        s.children.insert(at, Own::add(v));
        S_OK
    }
    unsafe extern "system" fn v_remove(o: *mut Obj, v: *mut Obj) -> Hr {
        let _dl = crate::d2d::D2dLock::new();
        let mut s = vst(o);
        match s.children.iter().position(|c| c.0 == v) { Some(i) => { s.children.remove(i); S_OK } None => E_INVALIDARG }
    }
    unsafe extern "system" fn v_remove_all(o: *mut Obj) -> Hr { let _dl = crate::d2d::D2dLock::new(); vst(o).children.clear(); S_OK }
    unsafe extern "system" fn visual_partner<const S: usize>(_: *mut Obj) -> Hr {
        static SEEN: std::sync::Mutex<u128> = std::sync::Mutex::new(0);
        let mut seen = SEEN.lock().unwrap();
        if *seen & (1 << S) == 0 { *seen |= 1 << S; trace(&format!("dcomp VisualPartner slot {S} ignored")); }
        S_OK
    }
    macro_rules! visual_stubs { ($v:ident; $($s:literal)*) => { $( $v[$s] = visual_partner::<$s> as *const (); )* } }
    static VISUAL_VTBL: Vtbl<80> = {
        let mut v = [ok as *const (); 80];
        visual_stubs!(v; 34 35 36 37 38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63
                         64 65 66 67 68 69 70 71 72 73 74 75 76 77 78 79);
        v[0] = v_qi as *const ();
        v[1] = c_addref::<Visual> as *const ();
        v[2] = c_release::<Visual> as *const ();
        v[4] = v_x as *const ();
        v[6] = v_y as *const ();
        v[7] = v_transform as *const ();
        v[8] = v_matrix as *const ();
        v[10] = v_effect as *const ();
        v[13] = v_clip as *const ();
        v[15] = v_content as *const ();
        v[16] = v_add as *const ();
        v[17] = v_remove as *const ();
        v[18] = v_remove_all as *const ();
        v[30] = v_opacity as *const ();
        v[31] = v_transform as *const ();
        v[33] = v_visible as *const ();
        Vtbl(v)
    };
    unsafe extern "system" fn create_visual(_: *mut Obj, out: *mut *mut Obj) -> Hr {
        *out = new_com(&VISUAL_VTBL, Visual { st: Mutex::new(VisualState::default()) });
        S_OK
    }

    static PORTALS: Mutex<Vec<(usize, usize, Own)>> = Mutex::new(Vec::new());

    pub unsafe fn same_object(a: usize, b: usize) -> bool {
        if a == b { return true; }
        static CMP: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let f = *CMP.get_or_init(|| {
            let name: Vec<u16> = "kernelbase.dll\0".encode_utf16().collect();
            GetProcAddress(LoadLibraryW(name.as_ptr()), b"CompareObjectHandles\0".as_ptr()) as usize
        });
        f != 0 && std::mem::transmute::<usize, unsafe extern "system" fn(usize, usize) -> i32>(f)(a, b) != 0
    }
    unsafe fn portal_roots(handle: usize) -> Vec<Own> {
        PORTALS.lock().unwrap().iter().filter(|e| same_object(e.1, handle)).map(|e| e.2.clone()).collect()
    }

    #[no_mangle]
    pub unsafe extern "system" fn DCompositionCreateSharedVisualHandle(out: *mut *mut c_void) -> Hr {
        *out = CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null());
        trace(&format!("dcomp CreateSharedVisualHandle -> {:?}", *out));
        if (*out).is_null() { E_FAIL } else { S_OK }
    }

    pub unsafe fn visual_for_handle(handle: *mut c_void) -> *mut Obj {
        let mut v = std::ptr::null_mut();
        create_visual(std::ptr::null_mut(), &mut v);
        vst(v).portal = Some(handle as usize);
        v
    }

    struct Swap { chain: Option<Own>, d3d: usize, w: u32, h: u32, fmt: u32 }
    struct Target { hwnd: usize, handle: usize, root: Mutex<Option<Own>>, swap: Mutex<Swap> }
    static TARGETS: LazyLock<Mutex<Vec<usize>>> = LazyLock::new(Default::default);

    unsafe extern "system" fn t_qi(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
        if *iid == IID_IUNKNOWN || *iid == IID_TARGET { return answer(o, out); }
        miss("target", iid, out)
    }
    unsafe extern "system" fn t_release(o: *mut Obj) -> u32 {
        let _dl = crate::d2d::D2dLock::new();
        let mut list = TARGETS.lock().unwrap();
        let n = (*(o as *mut Com<Target>)).refs.fetch_sub(1, Ordering::AcqRel) - 1;
        if n == 0 {
            list.retain(|&t| t != o as usize);
            let t = Box::from_raw(o as *mut Com<Target>);
            if t.d.handle != 0 { PORTALS.lock().unwrap().retain(|e| e.0 != o as usize); }
            let hwnd = t.d.hwnd;
            drop(t);
            count::<Target>(-1);
            if hwnd != 0 && crate::diag::tracing() {
                let left = LIVE.lock().unwrap().clone();
                trace(&format!("window {hwnd:#x} gone, left: {left:?}, shared and clear areas {:?}, commit events {}", crate::d3d::kept(), COMMIT_EVENTS.lock().unwrap().len()));
            }
        }
        n
    }
    unsafe extern "system" fn t_set_root(o: *mut Obj, v: *mut Obj) -> Hr {
        let _dl = crate::d2d::D2dLock::new();
        if !v.is_null() && !is(v, &VISUAL_VTBL) { trace("dcomp SetRoot: foreign visual"); return E_INVALIDARG; }
        let t = data::<Target>(o);
        trace(&format!("dcomp SetRoot target hwnd={:#x} handle={:#x} root={v:?}", t.hwnd, t.handle));
        let root = (!v.is_null()).then(|| Own::add(v));
        if t.handle != 0 {
            let mut p = PORTALS.lock().unwrap();
            p.retain(|e| e.0 != o as usize);
            if let Some(r) = &root { p.push((o as usize, t.handle, r.clone())); }
        }
        *t.root.lock().unwrap() = root;
        S_OK
    }
    static TARGET_VTBL: Vtbl<4> = Vtbl([t_qi as *const (), c_addref::<Target> as *const (), t_release as *const (), t_set_root as *const ()]);

    unsafe fn new_target(hwnd: usize, handle: usize) -> *mut Obj {
        let o = new_com(&TARGET_VTBL, Target { hwnd, handle, root: Mutex::new(None), swap: Mutex::new(Swap { chain: None, d3d: 0, w: 0, h: 0, fmt: 0 }) });
        if hwnd != 0 { TARGETS.lock().unwrap().push(o as usize); }
        o
    }
    unsafe extern "system" fn create_target_hwnd(_: *mut Obj, hwnd: *mut c_void, _topmost: i32, out: *mut *mut Obj) -> Hr {
        trace(&format!("dcomp CreateTargetForHwnd {hwnd:?}"));
        *out = new_target(hwnd as usize, 0);
        S_OK
    }

    #[no_mangle]
    pub unsafe extern "system" fn DCompositionCreateTargetForHandle(handle: *mut c_void, out: *mut *mut Obj) -> Hr {
        trace(&format!("dcomp CreateTargetForHandle {handle:?}"));
        *out = new_target(0, handle as usize);
        S_OK
    }

    /// One surface of a window: where it goes, what may be seen of it and how strongly.
    struct Layer { s: Own, m: Affine, clip: Rect, opacity: f32 }
    impl Layer {
        fn at(&self) -> Option<(i32, i32)> { translation(&self.m) }
    }
    unsafe fn layers(root: *mut Obj) -> Vec<Layer> {
        let mut l = Vec::new();
        collect(root, IDENTITY, [-FAR, -FAR, FAR, FAR], 1.0, &mut l, 0);
        l
    }
    unsafe fn collect(v: *mut Obj, parent: Affine, parent_clip: Rect, parent_opacity: f32, out: &mut Vec<Layer>, depth: u32) {
        if depth > 64 { return; }
        let (m, clip, opacity, content, children, portal) = {
            let s = vst(v);
            if hidden(&s.effect) || s.gone { return; }
            let mut m = [1.0, 0.0, 0.0, 1.0, s.x, s.y];
            if let Some(t) = &s.transform {
                m = mul(&data::<Matrix>(t.0).m.lock().unwrap(), &m);
            }
            let m = mul(&m, &parent);
            let clip = match &s.clip {
                Some(c) => match crate::geom::intersect(parent_clip, bounds(&m, *data::<Clip>(c.0).r.lock().unwrap())) { Some(r) => r, None => return },
                None => parent_clip,
            };
            (m, clip, parent_opacity * s.opacity.unwrap_or(1.0), s.content.clone(), s.children.clone(), s.portal)
        };
        if opacity <= 0.0 { return; }
        if let Some(s) = content {
            let m = match &data::<Surface>(s.0).external { Some(own) => mul(&own.lock().unwrap(), &m), None => m };
            out.push(Layer { s, m, clip, opacity });
        }
        if let Some(h) = portal {
            for r in portal_roots(h) { collect(r.0, m, clip, opacity, out, depth + 1); }
        }
        for c in children { collect(c.0, m, clip, opacity, out, depth + 1); }
    }

    unsafe fn swapchain(t: &Target, sw: &mut Swap, d3d: *mut Obj, w: u32, h: u32, fmt: u32) -> Option<*mut Obj> {
        if sw.chain.is_some() && (sw.d3d != d3d as usize || sw.fmt != fmt) { sw.chain = None; }
        if sw.chain.is_none() {
            let dx = qi(d3d, &IID_DXGI_DEVICE);
            if dx.is_null() { return None; }
            let dx = Own(dx);
            let mut ad = std::ptr::null_mut();
            slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(dx.0, 7)(dx.0, &mut ad);
            if ad.is_null() { return None; }
            let ad = Own(ad);
            let mut f = std::ptr::null_mut();
            slot::<unsafe extern "system" fn(*mut Obj, *const Guid, *mut *mut Obj) -> Hr>(ad.0, 6)(ad.0, &IID_DXGI_FACTORY2, &mut f);
            if f.is_null() { return None; }
            let f = Own(f);
            let desc: [u32; 12] = [w, h, fmt, 0, 1, 0, 0x20, 1, 0, 0, 0, 0];
            let mut sc = std::ptr::null_mut();
            let hr = slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *mut c_void, *const [u32; 12], *const c_void, *mut Obj, *mut *mut Obj) -> Hr>(f.0, 15)(
                f.0, d3d, t.hwnd as *mut c_void, &desc, std::ptr::null(), std::ptr::null_mut(), &mut sc);
            trace(&format!("dcomp swapchain for hwnd {:#x} {w}x{h} fmt {fmt}: {hr:#x}", t.hwnd));
            if hr < 0 { return None; }
            *sw = Swap { chain: Some(Own(sc)), d3d: d3d as usize, w, h, fmt };
        } else if (sw.w, sw.h) != (w, h) {
            let sc = sw.chain.as_ref().unwrap().0;
            slot::<unsafe extern "system" fn(*mut Obj, u32, u32, u32, u32, u32) -> Hr>(sc, 13)(sc, 0, w, h, 0, 0);
            sw.w = w;
            sw.h = h;
        }
        sw.chain.as_ref().map(|c| c.0)
    }

    unsafe fn render(t: &Target) -> Option<(*mut Obj, Own)> {
        let Some(root) = t.root.lock().unwrap().clone() else { return None };
        let mut rc = [0i32; 4];
        if GetClientRect(t.hwnd as *mut c_void, &mut rc) == 0 { return None; }
        let (w, h) = ((rc[2] - rc[0]).max(0) as u32, (rc[3] - rc[1]).max(0) as u32);
        if w == 0 || h == 0 { return None; }
        let list = layers(root.0);
        if FRAMES.load(Ordering::Relaxed) < 12 {
            let items: Vec<String> = list.iter().map(|l| { let t = data::<Surface>(l.s.0).tex.lock().unwrap(); format!("{}x{}@{:?} clip {:?} opacity {}", t.w, t.h, l.m, l.clip, l.opacity) }).collect();
            let (mut c, mut n) = ([0u16; 64], [0u16; 64]);
            let cl = GetClassNameW(t.hwnd as *mut c_void, c.as_mut_ptr(), 64).max(0) as usize;
            let root_w = GetAncestor(t.hwnd as *mut c_void, 2);
            let tl = InternalGetWindowText(root_w, n.as_mut_ptr(), 64).max(0) as usize;
            trace(&format!("dcomp render hwnd={:#x} [{}|root {root_w:?} {} visible {}] {w}x{h}: {}", t.hwnd, String::from_utf16_lossy(&c[..cl]), String::from_utf16_lossy(&n[..tl]), IsWindowVisible(root_w), items.join(" ")));
        }
        // The compositor's own surfaces decide the window's format, not the content of a swap chain.
        let Some(first) = list.iter().find(|l| data::<Surface>(l.s.0).external.is_none()).or(list.first()) else { return None };
        let d3d = data::<Surface>(first.s.0).d3d.clone();
        let fmt = data::<Surface>(first.s.0).fmt;
        let mut sw = t.swap.lock().unwrap();
        let Some(sc) = swapchain(t, &mut sw, d3d.0, w, h, fmt) else { return None };
        let mut bb = std::ptr::null_mut();
        if slot::<unsafe extern "system" fn(*mut Obj, u32, *const Guid, *mut *mut Obj) -> Hr>(sc, 9)(sc, 0, &IID_TEXTURE2D, &mut bb) < 0 { return None; }
        let bb = Own(bb);
        let ctx = context(d3d.0);
        let layers: Vec<crate::d2d::Layer> = list.iter().filter(|l| data::<Surface>(l.s.0).d3d.0 == d3d.0).map(|l| {
            let s = data::<Surface>(l.s.0);
            let m = match l.at() { Some((x, y)) => [1.0, 0.0, 0.0, 1.0, x as f32, y as f32], None => l.m };
            let clip = (l.clip != [-FAR, -FAR, FAR, FAR]).then_some(l.clip);
            crate::d2d::Layer { tex: s.tex.lock().unwrap().tex.0, fmt: s.fmt, opaque: s.opaque, m, clip, opacity: l.opacity }
        }).collect();
        let bg = [if crate::uisettings::apps_dark() { 0x20 } else { 0xf3 } as f32 / 255.0; 3];
        if !crate::d2d::compose(d3d.0, bb.0, fmt, &layers, [bg[0], bg[1], bg[2], 1.0]) {
        let mut rtv = std::ptr::null_mut();
        if slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *const c_void, *mut *mut Obj) -> Hr>(d3d.0, 9)(d3d.0, bb.0, std::ptr::null(), &mut rtv) >= 0 {
            let rtv = Own(rtv);
            slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *const [f32; 4])>(ctx.0, 50)(ctx.0, rtv.0, &[0.0, 0.0, 0.0, 1.0]);
        }
        for l in &list {
            let s = data::<Surface>(l.s.0);
            let Some((x, y)) = l.at() else { continue };
            if s.d3d.0 != d3d.0 { continue; }
            if s.fmt != fmt { continue; }
            let tex = s.tex.lock().unwrap();
            if let Some((dx, dy, bx)) = clip_copy(x, y, tex.w, tex.h, w, h) { copy(ctx.0, bb.0, dx, dy, tex.tex.0, bx); }
        }
        }
        if let Some(dir) = std::env::var_os("AMSHIM_DUMP") { dump(d3d.0, ctx.0, bb.0, w, h, fmt, &std::path::Path::new(&dir).join(format!("frame-{:x}.bmp", t.hwnd))); }
        Some((sc, ctx))
    }

    pub unsafe fn dump(d3d: *mut Obj, ctx: *mut Obj, bb: *mut Obj, w: u32, h: u32, fmt: u32, path: &std::path::Path) {
        let desc: [u32; 11] = [w, h, 1, 1, fmt, 1, 0, 3, 0, 0x20000, 0];
        let mut st = std::ptr::null_mut();
        if slot::<unsafe extern "system" fn(*mut Obj, *const [u32; 11], *const c_void, *mut *mut Obj) -> Hr>(d3d, 5)(d3d, &desc, std::ptr::null(), &mut st) < 0 { return; }
        let st = Own(st);
        slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *mut Obj)>(ctx, 47)(ctx, st.0, bb);
        #[repr(C)]
        struct Mapped { data: *const u8, pitch: u32, depth: u32 }
        let mut m = Mapped { data: std::ptr::null(), pitch: 0, depth: 0 };
        if slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, u32, u32, u32, *mut Mapped) -> Hr>(ctx, 14)(ctx, st.0, 0, 1, 0, &mut m) < 0 { return; }
        let mut px = std::slice::from_raw_parts(m.data, m.pitch as usize * h as usize).to_vec();
        if fmt != FMT_B8G8R8A8 { px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2)); }
        let _ = std::fs::write(path, bmp(w, h, m.pitch as usize, &px));
        slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, u32)>(ctx, 15)(ctx, st.0, 0);
    }

    static FRAMES: AtomicUsize = AtomicUsize::new(0);
    /// (event, whether it is our own copy of the handle)
    static COMMIT_EVENTS: Mutex<Vec<(usize, bool)>> = Mutex::new(Vec::new());
    /// Composes and presents the windows; with `only`, just those that show this surface.
    unsafe fn show_targets(list: &[usize], only: Option<*mut Obj>) {
        let shows = |t: &Target| {
            let Some(s) = only else { return true };
            let Some(root) = t.root.lock().unwrap().clone() else { return false };
            layers(root.0).iter().any(|l| l.s.0 == s)
        };
        let frames: Vec<_> = list.iter().map(|&t| data::<Target>(t as *mut Obj)).filter(|t| shows(t)).filter_map(|t| render(t)).collect();
        for (sc, ctx) in frames.iter().rev() {
            slot::<unsafe extern "system" fn(*mut Obj, u32, u32) -> Hr>(*sc, 8)(*sc, 0, 0);
            slot::<unsafe extern "system" fn(*mut Obj)>(ctx.0, 111)(ctx.0);
        }
    }
    unsafe fn show(only: Option<*mut Obj>) {
        let _lock = crate::d2d::D2dLock::new();
        let list = TARGETS.lock().unwrap();
        show_targets(&list, only);
    }
    /// Shows the last picture once more: the desktop waits for one (screen.rs, WM_REDRAW).
    pub unsafe fn redraw() { show(None); }
    unsafe extern "system" fn commit(_: *mut Obj) -> Hr {
        let _lock = crate::d2d::D2dLock::new();
        let list = TARGETS.lock().unwrap();
        if FRAMES.load(Ordering::Relaxed) < 20 { trace(&format!("dcomp Commit ({} hwnd targets)", list.len())); }
        show_targets(&list, None);
        FRAMES.fetch_add(1, Ordering::Relaxed);
        crate::diag::HEARTBEAT.fetch_add(1, Ordering::Relaxed);
        for &(e, _) in COMMIT_EVENTS.lock().unwrap().iter() { SetEvent(e as *mut c_void); }
        S_OK
    }
    unsafe extern "system" fn d_set_commit_event(_: *mut Obj, e: *mut c_void) -> Hr {
        trace(&format!("dcomp SetCommitCompletionEvent {e:?}"));
        if !e.is_null() {
            let mut d = std::ptr::null_mut();
            DuplicateHandle(GetCurrentProcess(), e, GetCurrentProcess(), &mut d, 0, 0, 2);
            let own = !d.is_null();
            if !own { d = e; }
            let mut list = COMMIT_EVENTS.lock().unwrap();
            list.retain(|&(e, own)| { let gone = own && crate::d3d::last_handle(e); if gone { CloseHandle(e as *mut c_void); } !gone });
            list.push((d as usize, own));
            drop(list);
            SetEvent(d);
        }
        S_OK
    }
    unsafe extern "system" fn internal_unk<const S: usize>(_: *mut Obj) -> Hr {
        trace(&format!("dcomp DeviceInternal slot {S} not implemented, from {}", crate::diag::caller(1)));
        E_NOTIMPL
    }
    unsafe extern "system" fn internal_title_bar(_: *mut Obj, a: u32, b: u32) -> Hr {
        trace(&format!("dcomp DeviceInternal slot 3 ({a:#x}, {b:#x}) ignored"));
        S_OK
    }
    unsafe extern "system" fn frame_stats(_: *mut Obj, s: *mut [i64; 5]) -> Hr {
        let (mut now, mut freq) = (0, 0);
        QueryPerformanceCounter(&mut now);
        QueryPerformanceFrequency(&mut freq);
        let hz = crate::d3d::frame_hz();
        *s = [now, hz | (1 << 32), now, freq, now + freq / hz];
        S_OK
    }
    unsafe extern "system" fn check_state(_: *mut Obj, valid: *mut i32) -> Hr { *valid = 1; S_OK }
    unsafe extern "system" fn not_supported(_: *mut Obj) -> Hr { trace("dcomp CreateSurfaceFromHwnd not supported"); E_NOTIMPL }

    // Swap chains made with CreateSwapChainForComposition (a XAML SwapChainPanel, for example the app's blurred artwork
    // background). dcompi.dll asks the swap chain for a private partner interface, takes a composition surface handle from it
    // and gets the content back through CreateSurfaceFromHandle. Here the content is one of our surfaces. Every Present copies
    // the new picture into it and composes the windows that show it again, because the compositor itself commits nothing then.
    const IID_SWAP_PARTNER: Guid = g(0x7652c85a, 0x0df5, 0x4567, [0xbc, 0xdd, 0x81, 0x76, 0xa3, 0x32, 0xb9, 0x9b]);
    const KEY_SWAP_GUARD: Guid = g(0x3f1d7c52, 0x6f0e, 0x4d0b, [0x9b, 0x6e, 0x52, 0x8c, 0x1d, 0x0a, 0x77, 0x41]);
    struct CompSwap { chain: usize, handle: usize, surface: Own }
    static COMP_SWAPS: Mutex<Vec<CompSwap>> = Mutex::new(Vec::new());
    static SWAP_ORIG: std::sync::OnceLock<[usize; 5]> = std::sync::OnceLock::new();
    type SwapQi = unsafe extern "system" fn(*mut Obj, *const Guid, *mut *mut Obj) -> Hr;
    type SwapPresent = unsafe extern "system" fn(*mut Obj, u32, u32) -> Hr;
    type SwapPresent1 = unsafe extern "system" fn(*mut Obj, u32, u32, *const c_void) -> Hr;

    /// Private data of the swap chain: its release is the sign that the swap chain is gone.
    /// `window`: the hidden window the chain was made for; it goes when the chain does.
    struct SwapGuard { chain: usize, window: usize }
    impl Drop for SwapGuard {
        fn drop(&mut self) {
            let gone = { let mut l = COMP_SWAPS.lock().unwrap(); l.iter().position(|e| e.chain == self.chain).map(|i| l.remove(i)) };
            if let Some(e) = gone { unsafe { CloseHandle(e.handle as *mut c_void) }; trace(&format!("dcomp composition swap chain {:#x} gone", e.chain)); }
            // Only its own thread can destroy a window, and the chain is still being taken apart here.
            unsafe { PostMessageW(self.window as *mut c_void, 0x10, 0, 0) };
        }
    }
    unsafe extern "system" fn sg_qi(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
        if *iid == IID_IUNKNOWN { return answer(o, out); }
        miss("swap guard", iid, out)
    }
    static SWAP_GUARD_VTBL: Vtbl<3> = Vtbl([sg_qi as *const (), c_addref::<SwapGuard> as *const (), c_release::<SwapGuard> as *const ()]);

    struct SwapPartner { handle: usize }
    unsafe extern "system" fn sp_qi(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
        if *iid == IID_IUNKNOWN || *iid == IID_SWAP_PARTNER { return answer(o, out); }
        miss("swap chain partner", iid, out)
    }
    unsafe extern "system" fn sp_unk<const S: usize>(_: *mut Obj) -> Hr { trace(&format!("dcomp SwapChainPartner slot {S} not implemented")); E_NOTIMPL }
    unsafe extern "system" fn sp_handle(o: *mut Obj, out: *mut usize) -> Hr {
        if out.is_null() { return E_INVALIDARG; }
        *out = data::<SwapPartner>(o).handle;
        S_OK
    }
    static SWAP_PARTNER_VTBL: Vtbl<24> = Vtbl([
        sp_qi as *const (), c_addref::<SwapPartner> as *const (), c_release::<SwapPartner> as *const (),
        sp_unk::<3> as *const (), sp_unk::<4> as *const (), sp_unk::<5> as *const (), sp_unk::<6> as *const (), sp_unk::<7> as *const (),
        sp_unk::<8> as *const (), sp_unk::<9> as *const (), sp_unk::<10> as *const (), sp_handle as *const (), sp_unk::<12> as *const (),
        sp_unk::<13> as *const (), sp_unk::<14> as *const (), sp_unk::<15> as *const (), sp_unk::<16> as *const (), sp_unk::<17> as *const (),
        sp_unk::<18> as *const (), sp_unk::<19> as *const (), sp_unk::<20> as *const (), sp_unk::<21> as *const (), sp_unk::<22> as *const (),
        sp_unk::<23> as *const (),
    ]);

    unsafe extern "system" fn sc_qi(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
        if !iid.is_null() && !out.is_null() && *iid == IID_SWAP_PARTNER {
            if let Some(handle) = COMP_SWAPS.lock().unwrap().iter().find(|e| e.chain == o as usize).map(|e| e.handle) {
                *out = new_com(&SWAP_PARTNER_VTBL, SwapPartner { handle });
                return S_OK;
            }
        }
        std::mem::transmute::<usize, SwapQi>(SWAP_ORIG.get().unwrap()[0])(o, iid, out)
    }
    /// Takes over the picture that is about to be presented. None: not one of the composition swap chains.
    unsafe fn take_frame(chain: *mut Obj) -> Option<Own> {
        let surface = comp_surface(chain)?;
        let _dl = crate::d2d::D2dLock::new();
        let mut bb = std::ptr::null_mut();
        if slot::<unsafe extern "system" fn(*mut Obj, u32, *const Guid, *mut *mut Obj) -> Hr>(chain, 9)(chain, 0, &IID_TEXTURE2D, &mut bb) < 0 { return None; }
        let bb = Own(bb);
        let mut d = [0u32; 11];
        slot::<unsafe extern "system" fn(*mut Obj, *mut [u32; 11])>(bb.0, 10)(bb.0, &mut d);
        if s_resize(surface.0, d[0], d[1]) < 0 { return None; }
        let s = data::<Surface>(surface.0);
        let ctx = context(s.d3d.0);
        copy(ctx.0, s.tex.lock().unwrap().tex.0, 0, 0, bb.0, [0, 0, d[0], d[1]]);
        Some(surface)
    }
    unsafe extern "system" fn sc_present(o: *mut Obj, sync: u32, flags: u32) -> Hr {
        let s = if flags & 1 == 0 { take_frame(o) } else { None };
        let hr = std::mem::transmute::<usize, SwapPresent>(SWAP_ORIG.get().unwrap()[1])(o, sync, flags);
        if let Some(s) = s { show(Some(s.0)); }
        hr
    }
    unsafe extern "system" fn sc_present1(o: *mut Obj, sync: u32, flags: u32, params: *const c_void) -> Hr {
        let s = if flags & 1 == 0 { take_frame(o) } else { None };
        let hr = std::mem::transmute::<usize, SwapPresent1>(SWAP_ORIG.get().unwrap()[2])(o, sync, flags, params);
        if let Some(s) = s { show(Some(s.0)); }
        hr
    }

    unsafe fn comp_surface(chain: *mut Obj) -> Option<Own> { COMP_SWAPS.lock().unwrap().iter().find(|e| e.chain == chain as usize).map(|e| e.surface.clone()) }
    unsafe extern "system" fn sc_set_matrix(o: *mut Obj, m: *const Affine) -> Hr {
        if let (Some(s), false) = (comp_surface(o), m.is_null()) {
            *data::<Surface>(s.0).external.as_ref().unwrap().lock().unwrap() = *m;
            return S_OK;
        }
        std::mem::transmute::<usize, unsafe extern "system" fn(*mut Obj, *const Affine) -> Hr>(SWAP_ORIG.get().unwrap()[3])(o, m)
    }
    unsafe extern "system" fn sc_get_matrix(o: *mut Obj, m: *mut Affine) -> Hr {
        if let (Some(s), false) = (comp_surface(o), m.is_null()) {
            *m = *data::<Surface>(s.0).external.as_ref().unwrap().lock().unwrap();
            return S_OK;
        }
        std::mem::transmute::<usize, unsafe extern "system" fn(*mut Obj, *mut Affine) -> Hr>(SWAP_ORIG.get().unwrap()[4])(o, m)
    }

    /// Called for every new composition swap chain.
    pub unsafe fn register_swapchain(chain: *mut Obj, window: *mut c_void) {
        let guard = new_com(&SWAP_GUARD_VTBL, SwapGuard { chain: chain as usize, window: window as usize });
        let hr = slot::<unsafe extern "system" fn(*mut Obj, *const Guid, *mut Obj) -> Hr>(chain, 4)(chain, &KEY_SWAP_GUARD, guard);
        if hr < 0 { trace(&format!("dcomp composition swap chain {chain:?} keeps no guard {hr:#x}")); std::mem::forget(Own(guard)); return; }
        release(guard);
        let mut dev = std::ptr::null_mut();
        if slot::<SwapQi>(chain, 7)(chain, &IID_D3D11_DEVICE, &mut dev) < 0 || dev.is_null() { trace("dcomp composition swap chain without a D3D11 device"); return; }
        let dev = Own(dev);
        let mut d = [0u32; 12];
        if slot::<unsafe extern "system" fn(*mut Obj, *mut [u32; 12]) -> Hr>(chain, 18)(chain, &mut d) < 0 { return; }
        let Ok(tex) = texture(dev.0, d[0], d[1], d[2]) else { return };
        let surface = Own(new_com(&SURFACE_VTBL, Surface { d3d: dev, fmt: d[2], tex: Mutex::new(Tex { tex, w: d[0], h: d[1] }), opaque: d[10] == 3, external: Some(Mutex::new(IDENTITY)) }));
        let handle = CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null());
        if handle.is_null() { return; }
        SWAP_ORIG.get_or_init(|| {
            let o = [*(*chain).vtbl as usize, *(*chain).vtbl.add(8) as usize, *(*chain).vtbl.add(22) as usize,
                     *(*chain).vtbl.add(34) as usize, *(*chain).vtbl.add(35) as usize];
            patch_vtbl(chain, 0, sc_qi as *const ());
            patch_vtbl(chain, 8, sc_present as *const ());
            patch_vtbl(chain, 22, sc_present1 as *const ());
            patch_vtbl(chain, 34, sc_set_matrix as *const ());
            patch_vtbl(chain, 35, sc_get_matrix as *const ());
            o
        });
        COMP_SWAPS.lock().unwrap().push(CompSwap { chain: chain as usize, handle: handle as usize, surface });
        trace(&format!("dcomp composition swap chain {chain:?} {}x{} fmt {} alpha {} scaling {} handle {handle:?}", d[0], d[1], d[2], d[10], d[8]));
    }
    unsafe extern "system" fn surface_from_handle(_: *mut Obj, h: *mut c_void, out: *mut *mut Obj) -> Hr {
        if out.is_null() { return E_INVALIDARG; }
        let s = COMP_SWAPS.lock().unwrap().iter().find(|e| same_object(e.handle, h as usize)).map(|e| e.surface.clone());
        trace(&format!("dcomp CreateSurfaceFromHandle {h:?} -> {}", if s.is_some() { "swap chain content" } else { "unknown handle" }));
        match s { Some(s) => answer(s.0, out), None => { *out = std::ptr::null_mut(); E_INVALIDARG } }
    }

    #[repr(C)]
    struct Device { vt: [*const *const (); 4], refs: AtomicU32, d3d: Option<Own> }
    unsafe fn dev<'a, const K: usize>(o: *mut Obj) -> &'a Device { &*((o as *mut *const *const ()).sub(K) as *const Device) }
    unsafe fn iface(d: &Device, k: usize) -> *mut Obj { &d.vt[k] as *const _ as *mut Obj }

    unsafe extern "system" fn d_qi<const K: usize>(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
        let d = dev::<K>(o);
        let i = *iid;
        let k = if i == IID_IUNKNOWN || i == IID_DEVICE2 || i == IID_DESKTOP || i == IID_DESKTOP_PARTNER || i == IID_DESKTOP_PARTNER3 { 1 } else if i == IID_DEVICE { 0 } else if i == IID_DEVICE3 { 2 } else if i == IID_DEVICE_INTERNAL { 3 } else {
            return miss("device", iid, out);
        };
        d_addref::<0>(iface(d, 0));
        *out = iface(d, k);
        S_OK
    }
    unsafe extern "system" fn d_addref<const K: usize>(o: *mut Obj) -> u32 { dev::<K>(o).refs.fetch_add(1, Ordering::Relaxed) + 1 }
    unsafe extern "system" fn d_release<const K: usize>(o: *mut Obj) -> u32 {
        let d = dev::<K>(o);
        let n = d.refs.fetch_sub(1, Ordering::AcqRel) - 1;
        if n == 0 { drop(Box::from_raw(d as *const Device as *mut Device)); }
        n
    }
    unsafe fn dev_d3d<const K: usize>(o: *mut Obj) -> Option<Own> { dev::<K>(o).d3d.clone().or_else(|| d3d_of(std::ptr::null_mut())) }
    unsafe extern "system" fn d_surface<const K: usize>(o: *mut Obj, w: u32, h: u32, fmt: u32, _alpha: u32, out: *mut *mut Obj) -> Hr {
        match dev_d3d::<K>(o) { Some(d) => new_surface(&d, w, h, fmt, out), None => E_FAIL }
    }
    unsafe extern "system" fn d_surface_factory(_: *mut Obj, rendering: *mut Obj, out: *mut *mut Obj) -> Hr {
        match d3d_of(rendering) { Some(d3d) => { *out = new_com(&FACTORY_VTBL, Factory { d3d }); S_OK } None => E_FAIL }
    }

    const fn device2_common<const N: usize, const K: usize>() -> [*const (); N] {
        let mut v = [create_sink as *const (); N];
        v[0] = d_qi::<K> as *const ();
        v[1] = d_addref::<K> as *const ();
        v[2] = d_release::<K> as *const ();
        v[3] = commit as *const ();
        v[4] = ok as *const ();
        v[5] = frame_stats as *const ();
        v[6] = create_visual as *const ();
        v[7] = d_surface_factory as *const ();
        v[8] = d_surface::<K> as *const ();
        v[9] = d_surface::<K> as *const ();
        v[14] = create_matrix as *const ();
        v[19] = create_matrix3 as *const ();
        v[21] = create_effect_group as *const ();
        v[22] = create_rect_clip as *const ();
        v
    }
    static DEVICE1_VTBL: Vtbl<27> = {
        let mut v = [create_sink as *const (); 27];
        v[0] = d_qi::<0> as *const ();
        v[1] = d_addref::<0> as *const ();
        v[2] = d_release::<0> as *const ();
        v[3] = commit as *const ();
        v[4] = ok as *const ();
        v[5] = frame_stats as *const ();
        v[6] = create_target_hwnd as *const ();
        v[7] = create_visual as *const ();
        v[8] = d_surface::<0> as *const ();
        v[9] = d_surface::<0> as *const ();
        v[10] = surface_from_handle as *const ();
        v[11] = not_supported as *const ();
        v[16] = create_matrix as *const ();
        v[21] = create_matrix3 as *const ();
        v[23] = create_effect_group as *const ();
        v[24] = create_rect_clip as *const ();
        v[26] = check_state as *const ();
        Vtbl(v)
    };
    unsafe extern "system" fn partner_unk<const S: usize>(_: *mut Obj) -> Hr {
        trace(&format!("dcomp DesktopDevicePartner slot {S} not implemented"));
        E_NOTIMPL
    }
    unsafe extern "system" fn d_open_shared(_: *mut Obj, h: *mut c_void, iid: *const Guid, out: *mut *mut Obj) -> Hr {
        trace(&format!("dcomp OpenSharedResourceHandle {h:?} as {}", gs(&*iid)));
        let v = if *iid == IID_TARGET { new_target(0, h as usize) } else { visual_for_handle(h) };
        let hr = slot::<unsafe extern "system" fn(*mut Obj, *const Guid, *mut *mut Obj) -> Hr>(v, 0)(v, iid, out);
        release(v);
        hr
    }
    unsafe extern "system" fn d_current_batch(_: *mut Obj, id: *mut u32) -> Hr { *id = FRAMES.load(Ordering::Relaxed) as u32 + 1; S_OK }
    unsafe extern "system" fn d_confirmed_batch(_: *mut Obj, id: *mut u32) -> Hr { *id = FRAMES.load(Ordering::Relaxed) as u32; S_OK }
    macro_rules! partner_stubs { ($v:ident; $($s:literal)*) => { $( $v[$s] = partner_unk::<$s> as *const (); )* } }
    static DESKTOP_VTBL: Vtbl<48> = {
        let mut v = device2_common::<48, 1>();
        v[24] = create_target_hwnd as *const ();
        v[25] = surface_from_handle as *const ();
        v[26] = not_supported as *const ();
        partner_stubs!(v; 27 28 30 31 32 33 34 35 36 37 38 39 40 41 42 43 44 47);
        v[29] = d_open_shared as *const ();
        v[45] = d_current_batch as *const ();
        v[46] = d_confirmed_batch as *const ();
        Vtbl(v)
    };
    static DEVICE3_VTBL: Vtbl<37> = Vtbl(device2_common::<37, 2>());
    static INTERNAL_VTBL: Vtbl<16> = Vtbl([
        d_qi::<3> as *const (), d_addref::<3> as *const (), d_release::<3> as *const (),
        internal_title_bar as *const (), internal_unk::<4> as *const (), internal_unk::<5> as *const (), internal_unk::<6> as *const (),
        internal_unk::<7> as *const (), d_set_commit_event as *const (), internal_unk::<9> as *const (), internal_unk::<10> as *const (),
        internal_unk::<11> as *const (), internal_unk::<12> as *const (), internal_unk::<13> as *const (), internal_unk::<14> as *const (),
        internal_unk::<15> as *const (),
    ]);

    unsafe fn create_device(rendering: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
        crate::heapbase::hook();
        trace(&format!("dcomp CreateDevice {} rendering={rendering:?}", gs(&*iid)));
        let d3d = if rendering.is_null() { None } else { d3d_of(rendering) };
        let d = Box::into_raw(Box::new(Device {
            vt: [DEVICE1_VTBL.0.as_ptr(), DESKTOP_VTBL.0.as_ptr(), DEVICE3_VTBL.0.as_ptr(), INTERNAL_VTBL.0.as_ptr()],
            refs: AtomicU32::new(1), d3d,
        }));
        let hr = d_qi::<0>(iface(&*d, 0), iid, out);
        d_release::<0>(iface(&*d, 0));
        hr
    }
    #[no_mangle]
    pub unsafe extern "system" fn DCompositionCreateDevice(dxgi: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr { create_device(dxgi, iid, out) }
    #[no_mangle]
    pub unsafe extern "system" fn DCompositionCreateDevice2(r: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
        static HOOK: std::sync::Once = std::sync::Once::new();
        HOOK.call_once(|| crate::diag::hook_dwmcore());
        create_device(r, iid, out)
    }
    #[no_mangle]
    pub unsafe extern "system" fn DCompositionCreateDevice3(r: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr { create_device(r, iid, out) }
    #[no_mangle]
    pub unsafe extern "system" fn DCompositionCreateSurfaceHandle(_access: u32, _sa: *mut std::ffi::c_void, out: *mut *mut std::ffi::c_void) -> Hr {
        #[link(name = "kernel32")]
        extern "system" { fn CreateEventW(sa: *mut std::ffi::c_void, manual: i32, initial: i32, name: *const u16) -> *mut std::ffi::c_void; }
        if out.is_null() { return E_INVALIDARG; }
        *out = CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null());
        trace("dcomp CreateSurfaceHandle (placeholder event)");
        if (*out).is_null() { E_FAIL } else { S_OK }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bmp_layout() {
        let px = [1, 2, 3, 4, 5, 6, 7, 8, 9, 9, 9, 9];
        let b = bmp(2, 1, 12, &px);
        assert_eq!(b.len(), 54 + 8);
        assert_eq!(&b[0..2], b"BM");
        assert_eq!(i32::from_le_bytes(b[22..26].try_into().unwrap()), -1);
        assert_eq!(u16::from_le_bytes(b[28..30].try_into().unwrap()), 32);
        assert_eq!(&b[54..], &px[..8]);
    }

    #[test]
    fn insert_order() {
        let c = [10, 20, 30];
        assert_eq!(insert_index(&c, true, None), 3);
        assert_eq!(insert_index(&c, false, None), 0);
        assert_eq!(insert_index(&c, true, Some(20)), 2);
        assert_eq!(insert_index(&c, false, Some(20)), 1);
        assert_eq!(insert_index(&c, false, Some(99)), 0);
    }

    #[test]
    fn matrices() {
        let (scale, shift) = ([2.0, 0.0, 0.0, 3.0, 0.0, 0.0], [1.0, 0.0, 0.0, 1.0, 10.0, 20.0]);
        assert_eq!(mul(&scale, &shift), [2.0, 0.0, 0.0, 3.0, 10.0, 20.0]);
        assert_eq!(mul(&shift, &scale), [2.0, 0.0, 0.0, 3.0, 20.0, 60.0]);
        assert_eq!(bounds(&mul(&scale, &shift), [0.0, 0.0, 5.0, 5.0]), [10.0, 20.0, 20.0, 35.0]);
        assert_eq!(bounds(&[0.0, 1.0, -1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 4.0, 2.0]), [-2.0, 0.0, 0.0, 4.0]);
        assert_eq!(translation(&shift), Some((10, 20)));
        assert_eq!(translation(&[1.0, 0.0, 0.0, 1.0, -0.6, 0.4]), Some((-1, 0)));
        assert_eq!(translation(&scale), None);
    }

    #[test]
    fn clipping() {
        assert_eq!(clip_copy(0, 0, 100, 50, 80, 80), Some((0, 0, [0, 0, 80, 50])));
        assert_eq!(clip_copy(-10, 5, 100, 50, 80, 80), Some((0, 5, [10, 0, 90, 50])));
        assert_eq!(clip_copy(70, 70, 20, 20, 80, 80), Some((70, 70, [0, 0, 10, 10])));
        assert_eq!(clip_copy(80, 0, 20, 20, 80, 80), None);
        assert_eq!(clip_copy(-20, 0, 20, 20, 80, 80), None);
    }
}
