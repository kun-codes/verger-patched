//! Stand-in for the app's own Direct2D effect "Mesh" (AMP.UI.Controls, the moving cover background).
//!
//! The effect needs ID2D1DrawInfo::SetVertexProcessing and drawing of custom effects; Wine's d2d1 has neither. The app only
//! logs the failed creation and then uses the missing effect in every frame, which ends it. Here the effect is registered
//! with an implementation that does nothing, and DrawImage of its output paints the effect's source bitmap, blurred by
//! scaling it down and up again on the GPU. The pinch distortion is left out.
use crate::com::*;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

pub const CLSID_MESH: Guid = Guid(0x287715a1, 0x8c73, 0x40b3, [0x98, 0xb2, 0xd8, 0x46, 0x9a, 0xa2, 0x99, 0x4a]);
const IID_EFFECT_IMPL: Guid = Guid(0xa248fd3f, 0x3e6c, 0x4e63, [0x9f, 0x03, 0x7f, 0x68, 0xec, 0xc9, 0x1d, 0xb4]);

static ORIG_REGISTER: OnceLock<usize> = OnceLock::new();
type RegisterFn = unsafe extern "system" fn(*mut Obj, *const Guid, *const u16, *const c_void, u32, *const ()) -> Hr;

static IMPL_VTBL: Vtbl<6> = Vtbl([
    impl_qi as *const (), addref as *const (), release_static as *const (),
    impl_initialize as *const (), impl_prepare as *const (), impl_set_graph as *const (),
]);
static IMPL: OnceLock<Ptr> = OnceLock::new();

unsafe extern "system" fn impl_qi(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    if *iid == IID_IUNKNOWN || *iid == IID_EFFECT_IMPL { *out = o; return S_OK; }
    *out = std::ptr::null_mut();
    E_NOINTERFACE
}
unsafe extern "system" fn impl_initialize(_: *mut Obj, _ctx: *mut Obj, graph: *mut Obj) -> Hr {
    // Wine may not implement the passthrough graph; nothing here depends on it.
    if !graph.is_null() { slot::<unsafe extern "system" fn(*mut Obj, u32) -> Hr>(graph, 11)(graph, 0); }
    S_OK
}
unsafe extern "system" fn impl_prepare(_: *mut Obj, _change: u32) -> Hr { S_OK }
unsafe extern "system" fn impl_set_graph(_: *mut Obj, _graph: *mut Obj) -> Hr { S_OK }

unsafe extern "system" fn make_impl(out: *mut *mut Obj) -> Hr {
    if out.is_null() { return E_INVALIDARG; }
    *out = IMPL.get_or_init(|| Ptr(Box::into_raw(Box::new(Obj { vtbl: IMPL_VTBL.0.as_ptr() })))).0;
    S_OK
}

unsafe extern "system" fn register_effect(f: *mut Obj, clsid: *const Guid, xml: *const u16, bindings: *const c_void, n: u32, create: *const ()) -> Hr {
    let orig: RegisterFn = std::mem::transmute(*ORIG_REGISTER.get().unwrap());
    let create = if !clsid.is_null() && *clsid == CLSID_MESH {
        crate::diag::trace("d2d: the app's Mesh effect is replaced by a stand-in");
        make_impl as *const ()
    } else { create };
    orig(f, clsid, xml, bindings, n, create)
}

/// `f` is an ID2D1Factory1; its vtable is shared by all factories of the process.
pub unsafe fn hook_factory(f: *mut Obj) {
    ORIG_REGISTER.get_or_init(|| {
        let orig = *(*f).vtbl.add(23) as usize;
        patch_vtbl(f, 23, register_effect as *const ());
        orig
    });
}

/// Sizes of the scaled-down copies: halved until the longer side is at most 24 px.
pub fn levels(w: u32, h: u32) -> Vec<[u32; 2]> {
    let (mut w, mut h, mut v) = (w, h, Vec::new());
    while w.max(h) > 24 && v.len() < 12 {
        w = (w / 2).max(1);
        h = (h / 2).max(1);
        v.push([w, h]);
    }
    v
}

struct Chain { dev: usize, size: [u32; 2], bitmaps: Vec<(usize, [u32; 2])> }
static CHAIN: Mutex<Option<Chain>> = Mutex::new(None);

#[repr(C)]
struct Props { fmt: u32, alpha: u32, dpi_x: f32, dpi_y: f32, options: u32, ctx: *mut c_void }

fn take_chain() -> Option<Chain> { CHAIN.lock().unwrap_or_else(|e| e.into_inner()).take() }

unsafe fn drop_chain(c: Option<Chain>) {
    let Some(c) = c else { return };
    c.bitmaps.iter().for_each(|b| release(b.0 as *mut Obj));
    if c.dev != 0 { release(c.dev as *mut Obj); }
}

unsafe fn make_chain(ctx: *mut Obj, dev: *mut Obj, size: [u32; 2]) -> Chain {
    let mut bitmaps = Vec::new();
    for l in levels(size[0], size[1]) {
        let p = Props { fmt: 87, alpha: 1, dpi_x: 96.0, dpi_y: 96.0, options: 1, ctx: std::ptr::null_mut() };
        let mut b = std::ptr::null_mut();
        let packed = l[0] as u64 | (l[1] as u64) << 32;
        if slot::<unsafe extern "system" fn(*mut Obj, u64, *const c_void, u32, *const Props, *mut *mut Obj) -> Hr>(ctx, 57)(ctx, packed, std::ptr::null(), 0, &p, &mut b) < 0 || b.is_null() { break; }
        bitmaps.push((b as usize, l));
    }
    Chain { dev: dev as usize, size, bitmaps }
}

unsafe fn set_target(ctx: *mut Obj, t: *mut Obj) { slot::<unsafe extern "system" fn(*mut Obj, *mut Obj)>(ctx, 74)(ctx, t) }
unsafe fn set_transform(ctx: *mut Obj, m: &[f32; 6]) { slot::<unsafe extern "system" fn(*mut Obj, *const [f32; 6])>(ctx, 30)(ctx, m) }
unsafe fn get_dpi(ctx: *mut Obj) -> [f32; 2] {
    let mut d = [96f32; 2];
    let p = d.as_mut_ptr();
    slot::<unsafe extern "system" fn(*mut Obj, *mut f32, *mut f32)>(ctx, 52)(ctx, p, p.add(1));
    if d[0] > 0.0 && d[1] > 0.0 { d } else { [96.0; 2] }
}
unsafe fn draw_bitmap(ctx: *mut Obj, b: *mut Obj, dst: &[f32; 4]) {
    slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *const [f32; 4], f32, u32, *const [f32; 4])>(ctx, 26)(ctx, b, dst, 1.0, 1, std::ptr::null());
}

/// Paints `src` (an ID2D1Bitmap) blurred at `offset`, between the app's BeginDraw and EndDraw.
pub unsafe fn draw(ctx: *mut Obj, src: *mut Obj, offset: [f32; 2]) {
    let (mut px, mut dip) = ([0u32; 2], [0f32; 2]);
    slot::<unsafe extern "system" fn(*mut Obj, *mut [f32; 2]) -> *mut [f32; 2]>(src, 4)(src, &mut dip);
    slot::<unsafe extern "system" fn(*mut Obj, *mut [u32; 2]) -> *mut [u32; 2]>(src, 5)(src, &mut px);
    if px[0] == 0 || px[1] == 0 { return; }
    let dst = [offset[0], offset[1], offset[0] + dip[0], offset[1] + dip[1]];

    let mut dev = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(ctx, 73)(ctx, &mut dev);
    // Taken out while in use: no lock is held during Direct2D calls, and a second thread makes a chain of its own.
    let cached = take_chain();
    // The chain owns a reference to the device, so a new device cannot reuse its address.
    let chain = match cached {
        Some(c) if c.dev == dev as usize && c.size == px => { if !dev.is_null() { release(dev); } c }
        other => { drop_chain(other); make_chain(ctx, dev, px) }
    };
    if chain.bitmaps.is_empty() { draw_bitmap(ctx, src, &dst); drop_chain(Some(chain)); return; }

    let mut target = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(ctx, 75)(ctx, &mut target);
    let mut saved = [0f32; 6];
    slot::<unsafe extern "system" fn(*mut Obj, *mut [f32; 6])>(ctx, 31)(ctx, &mut saved);
    let dpi = get_dpi(ctx);

    let scale = |from: *mut Obj, (to, size): (usize, [u32; 2])| {
        set_target(ctx, to as *mut Obj);
        set_transform(ctx, &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        slot::<unsafe extern "system" fn(*mut Obj, *const [f32; 4])>(ctx, 47)(ctx, &[0.0; 4]);
        let d = get_dpi(ctx);
        draw_bitmap(ctx, from, &[0.0, 0.0, size[0] as f32 * 96.0 / d[0], size[1] as f32 * 96.0 / d[1]]);
    };
    let mut from = src;
    for &l in &chain.bitmaps { scale(from, l); from = l.0 as *mut Obj; }
    for &l in chain.bitmaps.iter().rev().skip(1) { scale(from, l); from = l.0 as *mut Obj; }

    set_target(ctx, target);
    if !target.is_null() { release(target); }
    slot::<unsafe extern "system" fn(*mut Obj, f32, f32)>(ctx, 51)(ctx, dpi[0], dpi[1]);
    set_transform(ctx, &saved);
    draw_bitmap(ctx, from, &dst);
    let replaced = CHAIN.lock().unwrap_or_else(|e| e.into_inner()).replace(chain);
    drop_chain(replaced);
}
