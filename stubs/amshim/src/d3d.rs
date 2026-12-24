use crate::com::*;
use crate::extend::{add_interface, outer, t_addref, t_qi, t_release};
use std::ffi::c_void;

const IID_PARTNER: Guid = Guid(0x26c5dc23, 0xe49c, 0x4b0a, [0x8f, 0x79, 0xe7, 0xb1, 0xac, 0x80, 0x4d, 0x32]);
const IID_D3D11_DEVICE1: Guid = Guid(0xa04bfb29, 0x08ef, 0x43d6, [0xa4, 0x9c, 0xa9, 0xbd, 0xbd, 0xcb, 0xe6, 0x86]);
const IID_DXGI_RESOURCE1: Guid = Guid(0x30961379, 0x4609, 0x4a41, [0x99, 0x8e, 0x54, 0xfe, 0x56, 0x7e, 0xe0, 0xc1]);
const IID_D3D11_DEVICE: Guid = Guid(0xdb6f6ddb, 0xac77, 0x4e88, [0x82, 0x53, 0x81, 0x9d, 0xf9, 0xbb, 0xf1, 0x40]);

unsafe extern "system" fn p_create_texture(o: *mut Obj, desc: *const c_void, init: *const c_void, out: *mut *mut Obj) -> Hr {
    let dev = qi(outer(o), &IID_D3D11_DEVICE);
    if dev.is_null() { return E_NOINTERFACE; }
    let mut d = if desc.is_null() { [0u32; 11] } else { *(desc as *const [u32; 11]) };
    d[10] &= !(0x2 | 0x800);
    let desc = if desc.is_null() { desc } else { &d as *const _ as *const c_void };
    let hr = slot::<unsafe extern "system" fn(*mut Obj, *const c_void, *const c_void, *mut *mut Obj) -> Hr>(dev, 5)(dev, desc, init, out);
    release(dev);
    if !desc.is_null() { let d = &*(desc as *const [u32; 11]); crate::diag::trace(&format!("partner CreateTexture2D {}x{} fmt {} usage {} bind {:#x} misc {:#x} -> {:?}", d[0], d[1], d[4], d[7], d[8], d[10], *out)); }
    hr
}
unsafe extern "system" fn p_ok(_: *mut Obj) -> Hr { S_OK }
unsafe extern "system" fn p_unk<const S: usize>(_: *mut Obj) -> Hr {
    crate::diag::trace(&format!("ID3D11PartnerDevice slot {S} not implemented"));
    E_NOTIMPL
}

static GUARDS: std::sync::Mutex<Vec<(usize, Option<[i32; 4]>)>> = std::sync::Mutex::new(Vec::new());
pub unsafe fn set_guard(tex: *mut Obj, r: Option<[i32; 4]>) {
    let unk = qi(tex, &IID_IUNKNOWN);
    if unk.is_null() { return; }
    release(unk);
    let mut g = GUARDS.lock().unwrap();
    g.retain(|e| e.0 != unk as usize);
    g.push((unk as usize, r));
}
unsafe extern "system" fn p_set_guard(_: *mut Obj, tex: *mut Obj, r: *const [i32; 4]) -> Hr {
    if tex.is_null() || r.is_null() { return E_INVALIDARG; }
    set_guard(tex, Some(*r));
    S_OK
}
unsafe extern "system" fn p_empty_guard(_: *mut Obj, tex: *mut Obj) -> Hr { if !tex.is_null() { set_guard(tex, None); } S_OK }
unsafe extern "system" fn p_remove_guard(_: *mut Obj, tex: *mut Obj) -> Hr { remove_guard(tex); S_OK }
pub unsafe fn remove_guard(tex: *mut Obj) {
    let unk = qi(tex, &IID_IUNKNOWN);
    if !unk.is_null() { release(unk); GUARDS.lock().unwrap().retain(|e| e.0 != unk as usize); }
}

unsafe fn current_guard(ctx: *mut Obj) -> Option<Option<[i32; 4]>> {
    if GUARDS.lock().unwrap().is_empty() { return None; }
    let mut rtv = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, u32, *mut *mut Obj, *mut *mut Obj)>(ctx, 89)(ctx, 1, &mut rtv, std::ptr::null_mut());
    if rtv.is_null() { return None; }
    let mut res = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(rtv, 7)(rtv, &mut res);
    release(rtv);
    if res.is_null() { return None; }
    let unk = qi(res, &IID_IUNKNOWN);
    release(res);
    if unk.is_null() { return None; }
    release(unk);
    GUARDS.lock().unwrap().iter().find(|e| e.0 == unk as usize).map(|e| e.1)
}
unsafe fn guarded(ctx: *mut Obj, draw: impl FnOnce()) {
    match current_guard(ctx) {
        None => draw(),
        Some(None) => {}
        Some(Some(g)) => {
            let (mut n, mut old) = (1u32, [0i32; 4]);
            slot::<unsafe extern "system" fn(*mut Obj, *mut u32, *mut [i32; 4])>(ctx, 96)(ctx, &mut n, &mut old);
            let f = |r: [i32; 4]| r.map(|v| v as f32);
            let r = if n == 0 { g } else {
                let Some(r) = crate::geom::intersect(f(old), f(g)) else { return };
                r.map(|v| v as i32)
            };
            slot::<unsafe extern "system" fn(*mut Obj, u32, *const [i32; 4])>(ctx, 45)(ctx, 1, &r);
            draw();
            slot::<unsafe extern "system" fn(*mut Obj, u32, *const [i32; 4])>(ctx, 45)(ctx, n.min(1), &old);
        }
    }
}
static SHADOW_SOURCES: std::sync::Mutex<Vec<(usize, usize)>> = std::sync::Mutex::new(Vec::new());
unsafe fn texture_of(img: *mut Obj) -> *mut Obj {
    const IID_BITMAP1: Guid = Guid(0xa898a84c, 0x3873, 0x4588, [0xb0, 0x8b, 0xeb, 0xbf, 0x97, 0x8d, 0xf0, 0x41]);
    let b = qi(img, &IID_BITMAP1);
    if b.is_null() { return b; }
    let mut surf = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(b, 13)(b, &mut surf);
    release(b);
    if surf.is_null() { return surf; }
    let t = qi(surf, &IID_IUNKNOWN);
    release(surf);
    t
}
pub unsafe fn note_shadow_source(source: *mut Obj, atlas: *mut Obj) {
    let (s, a) = (texture_of(source), texture_of(atlas));
    if s.is_null() || a.is_null() { if !s.is_null() { release(s); } if !a.is_null() { release(a); } return; }
    let mut l = SHADOW_SOURCES.lock().unwrap();
    l.push((s as usize, a as usize));
    if l.len() > 16 { let (s, a) = l.remove(0); release(s as *mut Obj); release(a as *mut Obj); }
}
unsafe fn view_resource(v: *mut Obj) -> usize {
    if v.is_null() { return 0; }
    let mut res = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(v, 7)(v, &mut res);
    release(v);
    if res.is_null() { return 0; }
    let unk = qi(res, &IID_IUNKNOWN);
    release(res);
    if !unk.is_null() { release(unk); }
    unk as usize
}
unsafe fn cut_out_shadow_source(ctx: *mut Obj, draw: impl FnOnce()) {
    if SHADOW_SOURCES.lock().unwrap().is_empty() { return draw(); }
    let (mut srv, mut rtv) = (std::ptr::null_mut(), std::ptr::null_mut());
    slot::<unsafe extern "system" fn(*mut Obj, u32, u32, *mut *mut Obj)>(ctx, 73)(ctx, 0, 1, &mut srv);
    slot::<unsafe extern "system" fn(*mut Obj, u32, *mut *mut Obj, *mut *mut Obj)>(ctx, 89)(ctx, 1, &mut rtv, std::ptr::null_mut());
    let key = (view_resource(srv), view_resource(rtv));
    let pair = { let mut l = SHADOW_SOURCES.lock().unwrap(); l.iter().position(|&p| p == key).map(|i| l.remove(i)) };
    let Some((s, a)) = pair else { return draw() };
    release(s as *mut Obj); release(a as *mut Obj);
    static CUT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let cut = *CUT.get_or_init(|| {
        let mut dev = std::ptr::null_mut();
        slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(ctx, 3)(ctx, &mut dev);
        let mut d = [0u32; 66];
        d[2..10].copy_from_slice(&[1, 1, 6, 1, 1, 6, 1, 15]);
        let mut bs = std::ptr::null_mut();
        slot::<unsafe extern "system" fn(*mut Obj, *const [u32; 66], *mut *mut Obj) -> Hr>(dev, 20)(dev, &d, &mut bs);
        release(dev);
        bs as usize
    });
    if cut == 0 { return draw(); }
    let (mut old, mut factor, mut mask) = (std::ptr::null_mut(), [0f32; 4], 0u32);
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj, *mut [f32; 4], *mut u32)>(ctx, 91)(ctx, &mut old, &mut factor, &mut mask);
    slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *const [f32; 4], u32)>(ctx, 35)(ctx, cut as *mut Obj, &factor, mask);
    draw();
    slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *const [f32; 4], u32)>(ctx, 35)(ctx, old, &factor, mask);
    if !old.is_null() { release(old); }
}

static ORIG_DRAW_INDEXED: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
static ORIG_DRAW: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
unsafe extern "system" fn draw_indexed(ctx: *mut Obj, n: u32, start: u32, base: i32) {
    let f = std::mem::transmute::<usize, unsafe extern "system" fn(*mut Obj, u32, u32, i32)>(*ORIG_DRAW_INDEXED.get().unwrap());
    cut_out_shadow_source(ctx, || guarded(ctx, || f(ctx, n, start, base)));
}
unsafe extern "system" fn draw(ctx: *mut Obj, n: u32, start: u32) {
    let f = std::mem::transmute::<usize, unsafe extern "system" fn(*mut Obj, u32, u32)>(*ORIG_DRAW.get().unwrap());
    cut_out_shadow_source(ctx, || guarded(ctx, || f(ctx, n, start)));
}

static ORIG_SWAP_STATE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
thread_local! { static SWAP_LOCKS: std::cell::RefCell<Vec<(usize, crate::d2d::D2dLock)>> = const { std::cell::RefCell::new(Vec::new()) }; }
unsafe extern "system" fn swap_state(ctx: *mut Obj, state: *mut Obj, prev: *mut *mut Obj) {
    let f = std::mem::transmute::<usize, unsafe extern "system" fn(*mut Obj, *mut Obj, *mut *mut Obj)>(*ORIG_SWAP_STATE.get().unwrap());
    let restoring = SWAP_LOCKS.with(|l| l.borrow().last().map_or(false, |e| e.0 == state as usize));
    if restoring {
        f(ctx, state, prev);
        SWAP_LOCKS.with(|l| l.borrow_mut().pop());
        return;
    }
    let lock = crate::d2d::D2dLock::new();
    let mut old = std::ptr::null_mut();
    f(ctx, state, &mut old);
    if old.is_null() { return; }
    if prev.is_null() { release(old); return; }
    *prev = old;
    let depth = SWAP_LOCKS.with(|l| { let mut l = l.borrow_mut(); l.push((old as usize, lock)); l.len() });
    if depth > 1 { crate::diag::trace(&format!("SwapDeviceContextState nested depth {depth} from {}", crate::diag::caller(1))); }
}

static PARTNER_VTBL: Vtbl<16> = Vtbl([
    t_qi::<0> as *const (), t_addref::<0> as *const (), t_release::<0> as *const (),
    p_ok as *const (), p_unk::<4> as *const (), p_create_texture as *const (), p_set_guard as *const (), p_empty_guard as *const (), p_remove_guard as *const (),
    p_unk::<9> as *const (), p_unk::<10> as *const (), p_unk::<11> as *const (), p_unk::<12> as *const (), p_unk::<13> as *const (),
    p_unk::<14> as *const (), p_unk::<15> as *const (),
]);

static SHARED: std::sync::Mutex<Vec<(usize, usize)>> = std::sync::Mutex::new(Vec::new());

/// Textures kept for a shared handle, clear areas: for the count when a window closes.
pub fn kept() -> (usize, usize) { (SHARED.lock().unwrap().len(), GUARDS.lock().unwrap().len()) }
pub unsafe fn last_handle(h: usize) -> bool {
    let mut info = [0u32; 14];
    NtQueryObject(h as *mut c_void, 0, info.as_mut_ptr() as _, 56, std::ptr::null_mut()) >= 0 && info[2] <= 1
}
unsafe fn prune_shared(list: &mut Vec<(usize, usize)>) {
    list.retain(|&(dup, r)| {
        let alive = !last_handle(dup);
        if !alive { CloseHandle(dup as *mut c_void); release(r as *mut Obj); }
        alive
    });
}

unsafe extern "system" fn create_shared_handle(res: *mut Obj, _attrs: *const c_void, _access: u32, name: *const u16, out: *mut *mut c_void) -> Hr {
    if !name.is_null() { crate::diag::trace("CreateSharedHandle: named sharing not supported"); return E_NOTIMPL; }
    let mut list = SHARED.lock().unwrap();
    prune_shared(&mut list);
    let unk = qi(res, &IID_IUNKNOWN);
    let h = CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null());
    let mut dup = std::ptr::null_mut();
    if unk.is_null() || h.is_null() || DuplicateHandle(GetCurrentProcess(), h, GetCurrentProcess(), &mut dup, 0, 0, 2) == 0 {
        if !unk.is_null() { release(unk); }
        if !h.is_null() { CloseHandle(h); }
        return E_FAIL;
    }
    list.push((dup as usize, unk as usize));
    *out = h;
    S_OK
}
unsafe extern "system" fn open_shared(_dev: *mut Obj, h: *mut c_void, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    *out = std::ptr::null_mut();
    let Some(&(_, r)) = SHARED.lock().unwrap().iter().find(|e| crate::dcomp::same_object(e.0, h as usize)) else {
        crate::diag::trace(&format!("OpenSharedResource: unknown handle {h:?}"));
        return E_INVALIDARG;
    };
    slot::<unsafe extern "system" fn(*mut Obj, *const Guid, *mut *mut Obj) -> Hr>(r as *mut Obj, 0)(r as *mut Obj, iid, out)
}

static ORIG_CREATE_PS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
static ORIG_CREATE_VS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
static ORIG_CREATE_IL: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
static SHADER_N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
unsafe extern "system" fn create_ps_dump(dev: *mut Obj, code: *const u8, len: usize, link: *mut Obj, out: *mut *mut Obj) -> Hr {
    let hr = std::mem::transmute::<usize, unsafe extern "system" fn(*mut Obj, *const u8, usize, *mut Obj, *mut *mut Obj) -> Hr>(*ORIG_CREATE_PS.get().unwrap())(dev, code, len, link, out);
    disasm("ps", code, len, hr, out);
    hr
}
unsafe extern "system" fn create_vs_dump(dev: *mut Obj, code: *const u8, len: usize, link: *mut Obj, out: *mut *mut Obj) -> Hr {
    let hr = std::mem::transmute::<usize, unsafe extern "system" fn(*mut Obj, *const u8, usize, *mut Obj, *mut *mut Obj) -> Hr>(*ORIG_CREATE_VS.get().unwrap())(dev, code, len, link, out);
    disasm("vs", code, len, hr, out);
    hr
}
unsafe extern "system" fn create_il_dump(dev: *mut Obj, el: *const [u32; 8], n: u32, code: *const u8, len: usize, out: *mut *mut Obj) -> Hr {
    let hr = std::mem::transmute::<usize, unsafe extern "system" fn(*mut Obj, *const [u32; 8], u32, *const u8, usize, *mut *mut Obj) -> Hr>(*ORIG_CREATE_IL.get().unwrap())(dev, el, n, code, len, out);
    let items: Vec<String> = (0..n as usize).map(|i| {
        let e = &*el.add(i);
        let name = std::ffi::CStr::from_ptr(*(e as *const _ as *const *const std::ffi::c_char)).to_string_lossy();
        format!("{name}{} fmt {} slot {} off {} class {}", e[2], e[3], e[4], e[5], e[6])
    }).collect();
    crate::diag::trace(&format!("InputLayout {:?}: {}", if out.is_null() { std::ptr::null_mut() } else { *out }, items.join(", ")));
    hr
}
unsafe fn disasm(kind: &str, code: *const u8, len: usize, hr: Hr, out: *mut *mut Obj) {
    if let (Some(dir), false) = (std::env::var_os("AMSHIM_DUMP"), code.is_null()) {
        let n = SHADER_N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let name: Vec<u16> = "d3dcompiler_47.dll\0".encode_utf16().collect();
        let f = GetProcAddress(LoadLibraryW(name.as_ptr()), b"D3DDisassemble\0".as_ptr());
        let mut blob = std::ptr::null_mut();
        let mut text = format!("// shader {:?} hr {hr:#x}\n", if out.is_null() { std::ptr::null_mut() } else { *out });
        if !f.is_null() && std::mem::transmute::<*mut c_void, unsafe extern "system" fn(*const u8, usize, u32, *const u8, *mut *mut Obj) -> Hr>(f)(code, len, 0, std::ptr::null(), &mut blob) >= 0 && !blob.is_null() {
            let p = slot::<unsafe extern "system" fn(*mut Obj) -> *const u8>(blob, 3)(blob);
            let l = slot::<unsafe extern "system" fn(*mut Obj) -> usize>(blob, 4)(blob);
            text.push_str(&String::from_utf8_lossy(std::slice::from_raw_parts(p, l)));
            release(blob);
        }
        let _ = std::fs::write(std::path::Path::new(&dir).join(format!("{kind}-{n}.txt")), text);
    }
}

static ORIG_SUBRESOURCE_SURFACE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
unsafe extern "system" fn subresource_surface(res: *mut Obj, index: u32, out: *mut *mut Obj) -> Hr {
    const IID_TEXTURE2D: Guid = Guid(0x6f15aaf2, 0xd208, 0x4e89, [0x9a, 0xb4, 0x48, 0x95, 0x35, 0xd3, 0x4f, 0x9c]);
    const IID_DXGI_SURFACE2: Guid = Guid(0xaba496dd, 0xb617, 0x4cb8, [0xa8, 0x66, 0xbc, 0x44, 0xd7, 0xeb, 0x1f, 0xa2]);
    let tex = qi(res, &IID_TEXTURE2D);
    if index == 0 && !tex.is_null() {
        let mut d = [0u32; 11];
        slot::<unsafe extern "system" fn(*mut Obj, *mut [u32; 11])>(tex, 10)(tex, &mut d);
        release(tex);
        if d[2] == 1 && d[3] == 1 && !out.is_null() {
            *out = qi(res, &IID_DXGI_SURFACE2);
            if !(*out).is_null() { return S_OK; }
        }
    } else if !tex.is_null() { release(tex); }
    let orig: unsafe extern "system" fn(*mut Obj, u32, *mut *mut Obj) -> Hr = std::mem::transmute(*ORIG_SUBRESOURCE_SURFACE.get().unwrap());
    orig(res, index, out)
}

unsafe extern "system" fn enqueue_set_event(o: *mut Obj, event: *mut c_void) -> Hr {
    let dev = qi(o, &IID_D3D11_DEVICE);
    if !dev.is_null() {
        let mut ctx = std::ptr::null_mut();
        slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(dev, 40)(dev, &mut ctx);
        if !ctx.is_null() { slot::<unsafe extern "system" fn(*mut Obj)>(ctx, 111)(ctx); release(ctx); }
        release(dev);
    }
    if SetEvent(event) == 0 { return E_INVALIDARG; }
    S_OK
}

#[link(name = "ntdll")]
extern "system" { fn RtlDllShutdownInProgress() -> u8; }
static ORIG_DEVICE_RELEASE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
/// While the process ends, its other threads are gone, wined3d's drawing threads too. Destroying a device waits for such a
/// thread and would never return (AMP.Utils.dll lets go of its Direct2D factory in a static destructor, which is harmless
/// on Windows). So nothing is destroyed any more at that point; the end of the process frees everything.
unsafe extern "system" fn device_release(o: *mut Obj) -> u32 {
    if RtlDllShutdownInProgress() != 0 { return 1; }
    std::mem::transmute::<usize, unsafe extern "system" fn(*mut Obj) -> u32>(*ORIG_DEVICE_RELEASE.get().unwrap())(o)
}

unsafe fn hook_sharing(dev: *mut Obj) {
    let mut ctx = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(dev, 40)(dev, &mut ctx);
    if !ctx.is_null() {
        ORIG_DRAW_INDEXED.get_or_init(|| *(*ctx).vtbl.add(12) as usize);
        ORIG_DRAW.get_or_init(|| *(*ctx).vtbl.add(13) as usize);
        patch_vtbl(ctx, 12, draw_indexed as *const ());
        patch_vtbl(ctx, 13, draw as *const ());
        ORIG_SWAP_STATE.get_or_init(|| *(*ctx).vtbl.add(131) as usize);
        patch_vtbl(ctx, 131, swap_state as *const ());
        release(ctx);
    }
    if std::env::var_os("AMSHIM_DUMP").is_some() {
        ORIG_CREATE_PS.get_or_init(|| *(*dev).vtbl.add(15) as usize);
        patch_vtbl(dev, 15, create_ps_dump as *const ());
        ORIG_CREATE_VS.get_or_init(|| *(*dev).vtbl.add(12) as usize);
        patch_vtbl(dev, 12, create_vs_dump as *const ());
        ORIG_CREATE_IL.get_or_init(|| *(*dev).vtbl.add(11) as usize);
        patch_vtbl(dev, 11, create_il_dump as *const ());
    }
    const IID_DXGI_DEVICE2: Guid = Guid(0x05008617, 0xfbfd, 0x4051, [0xa7, 0x90, 0x14, 0x48, 0x84, 0xb4, 0xf6, 0xa9]);
    let d2 = qi(dev, &IID_DXGI_DEVICE2);
    if !d2.is_null() {
        patch_vtbl(d2, 16, enqueue_set_event as *const ());
        ORIG_DEVICE_RELEASE.get_or_init(|| *(*d2).vtbl.add(2) as usize);
        patch_vtbl(d2, 2, device_release as *const ());
        release(d2);
    }
    patch_vtbl(dev, 28, open_shared as *const ());
    let d1 = qi(dev, &IID_D3D11_DEVICE1);
    if !d1.is_null() { patch_vtbl(d1, 28, open_shared as *const ()); patch_vtbl(d1, 48, open_shared as *const ()); release(d1); }
    let desc: [u32; 11] = [1, 1, 1, 1, 87, 1, 0, 0, 0x28, 0, 0];
    let mut t = std::ptr::null_mut();
    if slot::<unsafe extern "system" fn(*mut Obj, *const [u32; 11], *const c_void, *mut *mut Obj) -> Hr>(dev, 5)(dev, &desc, std::ptr::null(), &mut t) >= 0 {
        let r1 = qi(t, &IID_DXGI_RESOURCE1);
        if !r1.is_null() {
            patch_vtbl(r1, 13, create_shared_handle as *const ());
            ORIG_SUBRESOURCE_SURFACE.get_or_init(|| *(*r1).vtbl.add(12) as usize);
            patch_vtbl(r1, 12, subresource_surface as *const ());
            release(r1);
        }
        release(t);
    }
}

unsafe extern "system" fn event_register(_: *mut Obj, _event: *mut c_void, cookie: *mut u32) -> Hr {
    if cookie.is_null() { return E_INVALIDARG; }
    *cookie = 1;
    S_OK
}
unsafe extern "system" fn event_unregister(_: *mut Obj, _cookie: u32) -> Hr { S_OK }

pub unsafe fn hook_dxgi() {
    const IID_IDXGIFACTORY7: Guid = Guid(0xa4966eed, 0x76db, 0x44da, [0x84, 0xc1, 0xee, 0x9a, 0x7a, 0xfb, 0x20, 0xa8]);
    let name: Vec<u16> = "dxgi.dll\0".encode_utf16().collect();
    let f = GetProcAddress(LoadLibraryW(name.as_ptr()), b"CreateDXGIFactory1\0".as_ptr());
    if f.is_null() { return; }
    let create: unsafe extern "system" fn(*const Guid, *mut *mut Obj) -> Hr = std::mem::transmute(f);
    let mut fac = std::ptr::null_mut();
    if create(&IID_IDXGIFACTORY7, &mut fac) < 0 || fac.is_null() { return; }
    patch_vtbl(fac, 22, event_register as *const ());
    patch_vtbl(fac, 23, event_unregister as *const ());
    patch_vtbl(fac, 30, event_register as *const ());
    patch_vtbl(fac, 31, event_unregister as *const ());
    patch_vtbl(fac, 24, swapchain_for_composition as *const ());
    let mut ad = std::ptr::null_mut();
    if slot::<unsafe extern "system" fn(*mut Obj, u32, *mut *mut Obj) -> Hr>(fac, 12)(fac, 0, &mut ad) >= 0 && !ad.is_null() {
        let mut out = std::ptr::null_mut();
        if slot::<unsafe extern "system" fn(*mut Obj, u32, *mut *mut Obj) -> Hr>(ad, 7)(ad, 0, &mut out) >= 0 && !out.is_null() {
            patch_vtbl(out, 10, wait_vblank as *const ());
            release(out);
        }
        release(ad);
    }
    release(fac);
}

#[link(name = "user32")]
extern "system" { fn DestroyWindow(h: *mut c_void) -> i32; }
unsafe extern "system" fn swapchain_for_composition(fac: *mut Obj, dev: *mut Obj, desc: *const c_void, restrict: *mut Obj, out: *mut *mut Obj) -> Hr {
    let class: Vec<u16> = "Static\0".encode_utf16().collect();
    let hwnd = crate::folders::create_window_ex_w(0, class.as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 1, 1,
        std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
    if hwnd.is_null() { return E_FAIL; }
    let hr = slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *mut c_void, *const c_void, *const c_void, *mut Obj, *mut *mut Obj) -> Hr>(fac, 15)(
        fac, dev, hwnd, desc, std::ptr::null(), restrict, out);
    if hr >= 0 && !out.is_null() && !(*out).is_null() { crate::dcomp::register_swapchain(*out, hwnd); } else { DestroyWindow(hwnd); }
    hr
}

unsafe extern "system" fn wait_vblank(_: *mut Obj) -> Hr {
    let (mut now, mut freq) = (0i64, 0i64);
    QueryPerformanceCounter(&mut now);
    QueryPerformanceFrequency(&mut freq);
    // Sleep counts in whole milliseconds, which is 0.3 to 0.5 ms of jitter; this waits in steps of 100 ns.
    let wait = crate::geom::until_next_tick_100ns(now, freq, frame_hz());
    if wait > 0 { NtDelayExecution(0, &-wait); }
    S_OK
}
#[link(name = "ntdll")]
extern "system" { fn NtDelayExecution(alertable: u8, interval: *const i64) -> i32; }

/// Frames per second of the app's compositor: what suits the screen the window is on (screen.rs), or the number in AMSHIM_HZ (30 to 500).
pub fn frame_hz() -> i64 {
    static FIXED: std::sync::OnceLock<Option<i64>> = std::sync::OnceLock::new();
    FIXED.get_or_init(|| crate::geom::hz_from(std::env::var("AMSHIM_HZ").ok().as_deref())).unwrap_or_else(|| SCREEN_HZ.load(std::sync::atomic::Ordering::Relaxed))
}
pub static SCREEN_HZ: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(60);

#[repr(C)]
pub struct QueryAdapterInfo { adapter: u32, ty: u32, data: *mut c_void, size: u32 }
const KMTQAITYPE_ADAPTERTYPE: u32 = 15;
const ADAPTERTYPE_RENDER_AND_DISPLAY: u32 = 0b11;

#[export_name = "D3DKMTQueryAdapterInfo"]
pub unsafe extern "system" fn query_adapter_info(q: *const QueryAdapterInfo) -> i32 {
    if !q.is_null() && (*q).ty == KMTQAITYPE_ADAPTERTYPE {
        if (*q).data.is_null() || (*q).size < 4 { return 0xC000_000Du32 as i32; }
        *((*q).data as *mut u32) = ADAPTERTYPE_RENDER_AND_DISPLAY;
        return 0;
    }
    static REAL: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let real = *REAL.get_or_init(|| {
        let name: Vec<u16> = "gdi32.dll\0".encode_utf16().collect();
        GetProcAddress(LoadLibraryW(name.as_ptr()), b"D3DKMTQueryAdapterInfo\0".as_ptr()) as usize
    });
    if real == 0 { return 0xC000_0002u32 as i32; }
    std::mem::transmute::<usize, unsafe extern "system" fn(*const QueryAdapterInfo) -> i32>(real)(q)
}

#[link(name = "ntdll")]
extern "system" { fn NtQueryObject(h: *mut c_void, class: u32, info: *mut c_void, len: u32, ret: *mut u32) -> i32; }
#[link(name = "kernel32")]
extern "system" {
    fn CloseHandle(h: *mut c_void) -> i32;
    fn GetCurrentProcess() -> *mut c_void;
    fn DuplicateHandle(sp: *mut c_void, h: *mut c_void, tp: *mut c_void, out: *mut *mut c_void, access: u32, inherit: i32, opts: u32) -> i32;
    fn SetEvent(h: *mut c_void) -> i32;
    fn QueryPerformanceCounter(c: *mut i64) -> i32;
    fn QueryPerformanceFrequency(f: *mut i64) -> i32;
    fn CreateEventW(a: *mut c_void, manual: i32, init: i32, name: *const u16) -> *mut c_void;
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(m: *mut c_void, name: *const u8) -> *mut c_void;
    fn GetModuleHandleW(n: *const u16) -> *mut c_void;
}

unsafe fn patch_dwmcore_last_release() {
    const SITE: usize = 0x760cb;
    const OLD: [u8; 9] = [0xe8, 0x40, 0x5f, 0x13, 0x00, 0x85, 0xc0, 0x75, 0x06];
    let n: Vec<u16> = "dwmcorei.dll\0".encode_utf16().collect();
    let m = GetModuleHandleW(n.as_ptr()) as *mut u8;
    if m.is_null() { return; }
    let cur = std::slice::from_raw_parts(m.add(SITE), 9);
    if cur[7..] == [0x90, 0x90] { return; }
    if cur != OLD { crate::diag::trace("d3d: unknown dwmcorei.dll build, last-release check kept"); return; }
    crate::diag::patch(m.add(SITE + 7), &[0x90, 0x90]);
}

type CreateDevice = unsafe extern "system" fn(*mut c_void, u32, *mut c_void, u32, *const u32, u32, u32, *mut *mut Obj, *mut u32, *mut *mut Obj) -> Hr;

type CreateDeviceAndSwapChain = unsafe extern "system" fn(*mut c_void, u32, *mut c_void, u32, *const u32, u32, u32,
    *const c_void, *mut *mut Obj, *mut *mut Obj, *mut u32, *mut *mut Obj) -> Hr;
static REAL_CREATE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();

pub unsafe fn real_create_device() -> Option<CreateDevice> {
    let f = *REAL_CREATE.get_or_init(|| {
        let name: Vec<u16> = "d3d11.dll\0".encode_utf16().collect();
        GetProcAddress(LoadLibraryW(name.as_ptr()), b"D3D11CreateDeviceAndSwapChain\0".as_ptr()) as usize
    });
    if f == 0 { return None; }
    unsafe extern "system" fn call(ad: *mut c_void, ty: u32, sw: *mut c_void, flags: u32, fl: *const u32, nfl: u32, sdk: u32,
                                   dev: *mut *mut Obj, got: *mut u32, ctx: *mut *mut Obj) -> Hr {
        let f: CreateDeviceAndSwapChain = std::mem::transmute(*REAL_CREATE.get().unwrap());
        f(ad, ty, sw, flags, fl, nfl, sdk, std::ptr::null(), std::ptr::null_mut(), dev, got, ctx)
    }
    Some(call)
}

pub unsafe fn hook_create_device() {
    let _ = real_create_device();
    let name: Vec<u16> = "d3d11.dll\0".encode_utf16().collect();
    let f = GetProcAddress(LoadLibraryW(name.as_ptr()), b"D3D11CreateDevice\0".as_ptr()) as *mut u8;
    if !f.is_null() && f as usize != create_device as *const () as usize { crate::diag::jump(f, create_device as *const ()); }
}

const IID_D3D10_MULTITHREAD: Guid = Guid(0x9b7e4e00, 0x342c, 0x4106, [0xa1, 0x9f, 0x4f, 0x27, 0x04, 0xf6, 0x89, 0xf0]);
static MULTITHREAD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub fn multithread() -> *mut Obj { MULTITHREAD.load(std::sync::atomic::Ordering::Acquire) as *mut Obj }

#[export_name = "D3D11CreateDevice"]
pub unsafe extern "system" fn create_device(ad: *mut c_void, ty: u32, sw: *mut c_void, flags: u32, fl: *const u32, nfl: u32, sdk: u32,
                                            dev: *mut *mut Obj, got: *mut u32, ctx: *mut *mut Obj) -> Hr {
    let Some(real) = real_create_device() else { return E_NOTIMPL };
    crate::diag::trace(&format!("D3D11CreateDevice adapter {ad:?} type {ty} flags {flags:#x} dev {} from {}", !dev.is_null(), crate::diag::caller(1)));
    if dev.is_null() { return real(ad, ty, sw, flags, fl, nfl, sdk, dev, got, ctx); }
    static DEVICE: std::sync::Mutex<usize> = std::sync::Mutex::new(0);
    let mut shared = DEVICE.lock().unwrap();
    if *shared == 0 {
        let mut d = std::ptr::null_mut();
        let hr = real(ad, ty, sw, (flags & !3) | 0x20, fl, nfl, sdk, &mut d, std::ptr::null_mut(), std::ptr::null_mut());
        if hr < 0 { return hr; }
        add_interface(d, &[IID_D3D11_DEVICE], IID_PARTNER, &PARTNER_VTBL.0);
        let mt = qi(d, &IID_D3D10_MULTITHREAD);
        if !mt.is_null() { MULTITHREAD.store(mt as usize, std::sync::atomic::Ordering::Release); }
        hook_sharing(d);
        *shared = d as usize;
    }
    let d = *shared as *mut Obj;
    slot::<unsafe extern "system" fn(*mut Obj) -> u32>(d, 1)(d);
    patch_dwmcore_last_release();
    *dev = d;
    if !got.is_null() { *got = slot::<unsafe extern "system" fn(*mut Obj) -> u32>(d, 37)(d); }
    if !ctx.is_null() { slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(d, 40)(d, ctx); }
    S_OK
}

