use crate::com::*;
use crate::extend::{add_interface, outer, t_addref, t_qi, t_release};
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

const IID_PRIVATE: Guid = Guid(0x6f72c0a2, 0x6db7, 0x46e9, [0x9b, 0x62, 0xb5, 0x8a, 0x23, 0xf4, 0x92, 0x8b]);
const IID_ID2D1DEVICE: Guid = Guid(0x47dd575d, 0xac05, 0x4cdd, [0x80, 0x49, 0x9b, 0x02, 0xcd, 0x16, 0xf4, 0x4c]);
const IID_ID2D1DEVICECONTEXT: Guid = Guid(0xe8f7fe7a, 0x191c, 0x466d, [0xad, 0x95, 0x97, 0x56, 0x78, 0xbd, 0xa9, 0x98]);
const IID_DEVICE_PRIVATE: Guid = Guid(0x46fdbfea, 0x53f8, 0x440c, [0xb9, 0xe2, 0x81, 0xdf, 0xec, 0x61, 0x2a, 0x72]);
const IID_CONTEXT_PRIVATE: Guid = Guid(0x2ea67ed7, 0xd42e, 0x4c07, [0x9d, 0xd5, 0xa9, 0x1e, 0xa2, 0x3e, 0x01, 0xd2]);
const IID_ID2D1FACTORY1: Guid = Guid(0xbb12d362, 0xdaee, 0x4b9a, [0xaa, 0x1d, 0x14, 0xba, 0x40, 0x1c, 0xfa, 0x1f]);

type QiFn = unsafe extern "system" fn(*mut Obj, *const Guid, *mut *mut Obj) -> Hr;
static ORIG_QI: OnceLock<usize> = OnceLock::new();

#[repr(C)]
struct Priv { vtbl: *const *const (), refs: std::sync::atomic::AtomicU32, fac: *mut Obj }

unsafe extern "system" fn p_qi(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    if *iid == IID_IUNKNOWN || *iid == IID_PRIVATE { p_addref(o); *out = o; return S_OK; }
    *out = std::ptr::null_mut();
    E_NOINTERFACE
}
unsafe extern "system" fn p_addref(o: *mut Obj) -> u32 { (*(o as *mut Priv)).refs.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1 }
unsafe extern "system" fn p_release(o: *mut Obj) -> u32 {
    let p = o as *mut Priv;
    let n = (*p).refs.fetch_sub(1, std::sync::atomic::Ordering::AcqRel) - 1;
    if n == 0 { release((*p).fac); drop(Box::from_raw(p)); }
    n
}
unsafe extern "system" fn p_notimpl(_: *mut Obj) -> Hr { E_NOTIMPL }
unsafe extern "system" fn p_ok(_: *mut Obj, _flag: u32) -> Hr { S_OK }

#[repr(C)]
struct RectF { l: f32, t: f32, r: f32, b: f32 }

unsafe extern "system" fn p_region(o: *mut Obj, rects: *const [i32; 4], n: u32, out: *mut *mut Obj) -> Hr {
    let f = (*(o as *mut Priv)).fac;
    let rect: unsafe extern "system" fn(*mut Obj, *const RectF, *mut *mut Obj) -> Hr = slot(f, 5);
    let group: unsafe extern "system" fn(*mut Obj, u32, *const *mut Obj, u32, *mut *mut Obj) -> Hr = slot(f, 8);
    let mut geoms = Vec::with_capacity(n as usize);
    for i in 0..n as usize {
        let r = &*rects.add(i);
        let mut g = std::ptr::null_mut();
        let hr = rect(f, &RectF { l: r[0] as f32, t: r[1] as f32, r: r[2] as f32, b: r[3] as f32 }, &mut g);
        if hr < 0 { geoms.into_iter().for_each(|g| release(g)); return hr; }
        geoms.push(g);
    }
    let hr = group(f, 1, geoms.as_ptr(), geoms.len() as u32, out);
    geoms.into_iter().for_each(|g| release(g));
    hr
}

unsafe extern "system" fn p_create_device(o: *mut Obj, _flags: u32, dxgi: *mut Obj, out: *mut *mut Obj) -> Hr {
    let f = (*(o as *mut Priv)).fac;
    let hr = slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *mut *mut Obj) -> Hr>(f, 17)(f, dxgi, out);
    if hr >= 0 {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| add_private_ifaces(*out));
    }
    hr
}

unsafe extern "system" fn priv_unk<const S: usize>(_: *mut Obj) -> Hr {
    crate::diag::trace(&format!("d2d private slot {S} not implemented, from {}", crate::diag::caller(1)));
    E_NOTIMPL
}
macro_rules! priv_vtbl {
    ($($s:literal),*) => { [t_qi::<0> as *const (), t_addref::<0> as *const (), t_release::<0> as *const (), $(priv_unk::<$s> as *const ()),*] };
}
static DEVICE_PRIV_VTBL: Vtbl<20> = Vtbl(priv_vtbl!(3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19));
/// Clip rectangle of the next draw-list batches, per device context.
static BATCH_CLIPS: Mutex<Vec<(usize, [f32; 4])>> = Mutex::new(Vec::new());
/// Private slot 10: replaces the clip rectangle (target pixels, the caller resets the transform first); null takes it away.
/// Without it, everything the compositor draws in small pieces (edges, text) runs over the edge of scrolled areas.
unsafe extern "system" fn ctx_set_clip(o: *mut Obj, r: *const [f32; 4], _antialias: u32) -> Hr {
    let dc = outer(o) as usize;
    let mut clips = BATCH_CLIPS.lock().unwrap();
    clips.retain(|c| c.0 != dc);
    if let Some(r) = r.as_ref() { clips.push((dc, *r)); }
    S_OK
}
unsafe fn bind_target(dc: *mut Obj) {
    const IID_BITMAP1: Guid = Guid(0xa898a84c, 0x3873, 0x4588, [0xb0, 0x8b, 0xeb, 0xbf, 0x97, 0x8d, 0xf0, 0x41]);
    const IID_TEXTURE2D: Guid = Guid(0x6f15aaf2, 0xd208, 0x4e89, [0x9a, 0xb4, 0x48, 0x95, 0x35, 0xd3, 0x4f, 0x9c]);
    let mut img = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(dc, 75)(dc, &mut img);
    if img.is_null() { return; }
    let bmp = qi(img, &IID_BITMAP1);
    release(img);
    if bmp.is_null() { return; }
    let mut surf = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(bmp, 13)(bmp, &mut surf);
    release(bmp);
    if surf.is_null() { return; }
    let tex = qi(surf, &IID_TEXTURE2D);
    release(surf);
    if tex.is_null() { return; }
    let mut dev = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(tex, 3)(tex, &mut dev);
    let mut d = [0u32; 11];
    slot::<unsafe extern "system" fn(*mut Obj, *mut [u32; 11])>(tex, 10)(tex, &mut d);
    if !dev.is_null() {
        let mut rtv = std::ptr::null_mut();
        if slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *const c_void, *mut *mut Obj) -> Hr>(dev, 9)(dev, tex, std::ptr::null(), &mut rtv) >= 0 {
            let mut ctx = std::ptr::null_mut();
            slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(dev, 40)(dev, &mut ctx);
            if !ctx.is_null() {
                slot::<unsafe extern "system" fn(*mut Obj, u32, *const *mut Obj, *mut Obj)>(ctx, 33)(ctx, 1, &rtv, std::ptr::null_mut());
                let vp = [0.0f32, 0.0, d[0] as f32, d[1] as f32, 0.0, 1.0];
                slot::<unsafe extern "system" fn(*mut Obj, u32, *const [f32; 6])>(ctx, 44)(ctx, 1, &vp);
                let sc = crate::geom::scissor(BATCH_CLIPS.lock().unwrap().iter().find(|c| c.0 == dc as usize).map(|c| c.1), d[0], d[1]);
                slot::<unsafe extern "system" fn(*mut Obj, u32, *const [i32; 4])>(ctx, 45)(ctx, 1, &sc);
                release(ctx);
            }
            release(rtv);
        }
        release(dev);
    }
    release(tex);
}

unsafe fn dump_sources(dc: *mut Obj, dir: &std::path::Path) {
    const IID_TEXTURE2D: Guid = Guid(0x6f15aaf2, 0xd208, 0x4e89, [0x9a, 0xb4, 0x48, 0x95, 0x35, 0xd3, 0x4f, 0x9c]);
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let mut img = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(dc, 75)(dc, &mut img);
    if img.is_null() { return; }
    let bmp = qi(img, &Guid(0xa898a84c, 0x3873, 0x4588, [0xb0, 0x8b, 0xeb, 0xbf, 0x97, 0x8d, 0xf0, 0x41]));
    release(img);
    if bmp.is_null() { return; }
    let mut surf = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(bmp, 13)(bmp, &mut surf);
    release(bmp);
    if surf.is_null() { return; }
    let t = qi(surf, &IID_TEXTURE2D);
    release(surf);
    if t.is_null() { return; }
    let mut d3d = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(t, 3)(t, &mut d3d);
    if d3d.is_null() { release(t); return; }
    let mut ctx = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(d3d, 40)(d3d, &mut ctx);
    let mut td = [0u32; 11];
    slot::<unsafe extern "system" fn(*mut Obj, *mut [u32; 11])>(t, 10)(t, &mut td);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if n < 8 { crate::dcomp::dump(d3d, ctx, t, td[0], td[1], td[4], &dir.join(format!("target-{n}-{}x{}.bmp", td[0], td[1]))); }
    crate::diag::trace(&format!("dumped target tex {t:?} fmt {}", td[4]));
    release(t);
    let (mut nv, mut vp) = (1u32, [0f32; 6]);
    slot::<unsafe extern "system" fn(*mut Obj, *mut u32, *mut [f32; 6])>(ctx, 95)(ctx, &mut nv, &mut vp);
    let (mut ns, mut sc) = (1u32, [0i32; 4]);
    slot::<unsafe extern "system" fn(*mut Obj, *mut u32, *mut [i32; 4])>(ctx, 96)(ctx, &mut ns, &mut sc);
    let mut rs = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(ctx, 94)(ctx, &mut rs);
    let mut rd = [0i32; 10];
    if !rs.is_null() { slot::<unsafe extern "system" fn(*mut Obj, *mut [i32; 10])>(rs, 7)(rs, &mut rd); release(rs); }
    let (mut bs, mut bf, mut bm) = (std::ptr::null_mut(), [0f32; 4], 0u32);
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj, *mut [f32; 4], *mut u32)>(ctx, 91)(ctx, &mut bs, &mut bf, &mut bm);
    let mut bd = [0i32; 2 + 8 * 8];
    if !bs.is_null() { slot::<unsafe extern "system" fn(*mut Obj, *mut [i32; 66])>(bs, 7)(bs, &mut bd); release(bs); }
    crate::diag::trace(&format!("batch state: vp {nv} {vp:?} scissor {ns} {sc:?} raster {rd:?} blend {:?} mask {bm:#x}", &bd[..10]));
    let read = |b: *mut Obj, off: u32, n: usize| -> Vec<u8> {
        if b.is_null() { return vec![]; }
        let mut bd = [0u32; 6];
        slot::<unsafe extern "system" fn(*mut Obj, *mut [u32; 6])>(b, 10)(b, &mut bd);
        let sd: [u32; 6] = [bd[0], 3, 0, 0x20000, 0, 0];
        let mut st = std::ptr::null_mut();
        let mut out = vec![];
        if slot::<unsafe extern "system" fn(*mut Obj, *const [u32; 6], *const c_void, *mut *mut Obj) -> Hr>(d3d, 3)(d3d, &sd, std::ptr::null(), &mut st) >= 0 {
            slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *mut Obj)>(ctx, 47)(ctx, st, b);
            let mut m: (*const u8, u32, u32) = (std::ptr::null(), 0, 0);
            if slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, u32, u32, u32, *mut (*const u8, u32, u32)) -> Hr>(ctx, 14)(ctx, st, 0, 1, 0, &mut m) >= 0 {
                let end = (off as usize + n).min(bd[0] as usize);
                if (off as usize) < end { out = std::slice::from_raw_parts(m.0.add(off as usize), end - off as usize).to_vec(); }
                slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, u32)>(ctx, 15)(ctx, st, 0);
            }
            release(st);
        }
        out
    };
    let floats = |v: Vec<u8>| -> Vec<f32> { v.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect() };
    let mut cb = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, u32, u32, *mut *mut Obj)>(ctx, 72)(ctx, 0, 1, &mut cb);
    crate::diag::trace(&format!("batch VS cb0 {:?}", floats(read(cb, 0, 96))));
    if !cb.is_null() { release(cb); }
    let mut cb = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, u32, u32, *mut *mut Obj)>(ctx, 77)(ctx, 0, 1, &mut cb);
    crate::diag::trace(&format!("batch PS cb0 {:?}", floats(read(cb, 0, 64))));
    if !cb.is_null() { release(cb); }
    let (mut vb, mut stride, mut voff) = (std::ptr::null_mut(), 0u32, 0u32);
    slot::<unsafe extern "system" fn(*mut Obj, u32, u32, *mut *mut Obj, *mut u32, *mut u32)>(ctx, 79)(ctx, 0, 1, &mut vb, &mut stride, &mut voff);
    let all = floats(read(vb, voff, 32 * 1200));
    let big: Vec<String> = all.chunks_exact(8).enumerate().filter(|(_, v)| v[0] > 150.0 || v[1] > 150.0).take(12)
        .map(|(i, v)| format!("#{i} ({},{}) z{} c{:08x} uv0({:.4},{:.4}) uv1({:.4},{:.4})", v[0], v[1], v[2], v[3].to_bits(), v[4], v[5], v[6], v[7])).collect();
    crate::diag::trace(&format!("batch VB big verts: {}", big.join(" | ")));
    let v8: Vec<&[f32]> = all.chunks_exact(8).collect();
    let v8: Vec<&[f32]> = v8.into_iter().take(624).collect();
    let text = v8.iter().filter(|v| v[6] * 704.0 < 114.0 && v[7] * 704.0 < 29.0).count();
    let mut hist = std::collections::BTreeMap::new();
    for v in &v8 { *hist.entry(((v[6] * 704.0) as i32 / 10 * 10, (v[7] * 704.0) as i32 / 10 * 10)).or_insert(0) += 1; }
    crate::diag::trace(&format!("batch uv1 histogram (10px cells): {hist:?}"));
    for (i, v) in v8.iter().enumerate().filter(|(_, v)| { let (u, w) = (v[6] * 704.0, v[7] * 704.0); (u < 45.0 && w > 0.5 && w < 28.0) || (u > 71.0 && u < 113.0 && w > 0.5 && w < 13.0) }).take(16) {
        crate::diag::trace(&format!("text vert #{i} pos ({},{}) color {:08x} uv0 ({:.5},{:.5}) = px ({:.1},{:.1}) uv1 px ({:.1},{:.1})", v[0], v[1], v[3].to_bits(), v[4], v[5], v[4] * 2048.0, v[5] * 8.0, v[6] * 704.0, v[7] * 704.0));
    }
    let mut uvs: Vec<String> = v8.iter().map(|v| format!("{:.0},{:.0}", v[6] * 704.0, v[7] * 704.0)).collect();
    uvs.dedup();
    crate::diag::trace(&format!("batch VB {} verts, {text} in text area; uv1 px: {}", v8.len(), uvs.iter().take(60).cloned().collect::<Vec<_>>().join(" ")));
    if !vb.is_null() { release(vb); }
    let (mut ib, mut ifmt, mut ioff) = (std::ptr::null_mut(), 0u32, 0u32);
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj, *mut u32, *mut u32)>(ctx, 80)(ctx, &mut ib, &mut ifmt, &mut ioff);
    crate::diag::trace(&format!("batch IB fmt {ifmt} off {ioff} {:?}", read(ib, ioff, 24)));
    if !ib.is_null() { release(ib); }
    let mut srv = [std::ptr::null_mut::<Obj>(); 2];
    slot::<unsafe extern "system" fn(*mut Obj, u32, u32, *mut *mut Obj)>(ctx, 73)(ctx, 0, 2, srv.as_mut_ptr());
    for (i, v) in srv.iter().enumerate().filter(|(_, v)| !v.is_null()) {
        let mut res = std::ptr::null_mut();
        slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(*v, 7)(*v, &mut res);
        let tex = if res.is_null() { res } else { qi(res, &IID_TEXTURE2D) };
        if !tex.is_null() {
            let mut d = [0u32; 11];
            slot::<unsafe extern "system" fn(*mut Obj, *mut [u32; 11])>(tex, 10)(tex, &mut d);
            if d[4] == 87 || d[4] == 28 {
                let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if n < 8 { crate::dcomp::dump(d3d, ctx, tex, d[0], d[1], d[4], &dir.join(format!("src-{n}-slot{i}-{}x{}.bmp", d[0], d[1]))); }
            } else {
                let sd: [u32; 11] = [d[0], d[1], 1, 1, d[4], 1, 0, 3, 0, 0x20000, 0];
                let mut st = std::ptr::null_mut();
                let mut nz = usize::MAX;
                if slot::<unsafe extern "system" fn(*mut Obj, *const [u32; 11], *const c_void, *mut *mut Obj) -> Hr>(d3d, 5)(d3d, &sd, std::ptr::null(), &mut st) >= 0 {
                    slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *mut Obj)>(ctx, 47)(ctx, st, tex);
                    let mut m: (*const u8, u32, u32) = (std::ptr::null(), 0, 0);
                    if slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, u32, u32, u32, *mut (*const u8, u32, u32)) -> Hr>(ctx, 14)(ctx, st, 0, 1, 0, &mut m) >= 0 {
                        nz = std::slice::from_raw_parts(m.0, m.1 as usize * d[1] as usize).iter().filter(|&&b| b != 0).count();
                        let row = |y: usize| std::slice::from_raw_parts(m.0.add(y * m.1 as usize + 118), 20).to_vec();
                        crate::diag::trace(&format!("A8 rows 0-4 x118..138: {:?} {:?} {:?} {:?} {:?}", row(0), row(1), row(2), row(3), row(4)));
                        slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, u32)>(ctx, 15)(ctx, st, 0);
                    }
                    release(st);
                }
                crate::diag::trace(&format!("batch source slot {i}: {}x{} format {} nonzero {nz}", d[0], d[1], d[4]));
            }
            release(tex);
        }
        if !res.is_null() { release(res); }
        release(*v);
    }
    release(ctx);
    release(d3d);
}

unsafe extern "system" fn ctx_draw_batch(o: *mut Obj, batch: *mut Obj) -> Hr {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 3 { crate::diag::trace(&format!("d2d draw-list batch {batch:?} thread {:x}", GetCurrentThreadId())); }
    let dc = outer(o);
    slot::<unsafe extern "system" fn(*mut Obj, *mut u64, *mut u64) -> Hr>(dc, 42)(dc, std::ptr::null_mut(), std::ptr::null_mut());
    if batch.is_null() { return E_INVALIDARG; }
    let _lock = D2dLock::new();
    bind_target(dc);
    let q = if std::env::var_os("AMSHIM_PROBE").is_some() { stats_begin(dc) } else { None };
    let hr = slot::<unsafe extern "system" fn(*mut Obj) -> Hr>(batch, 3)(batch);
    if let Some(q) = q { stats_end(q); }
    if hr < 0 { crate::diag::trace(&format!("d2d draw-list batch Render failed {hr:#x}")); }
    if let (Some(dir), true) = (std::env::var_os("AMSHIM_DUMP"), std::env::var_os("AMSHIM_PROBE").is_some()) { dump_sources(dc, std::path::Path::new(&dir)); }
    hr
}
unsafe fn stats_begin(dc: *mut Obj) -> Option<(*mut Obj, *mut Obj)> {
    let mut img = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(dc, 75)(dc, &mut img);
    if img.is_null() { return None; }
    let b1 = qi(img, &Guid(0xa898a84c, 0x3873, 0x4588, [0xb0, 0x8b, 0xeb, 0xbf, 0x97, 0x8d, 0xf0, 0x41]));
    release(img);
    if b1.is_null() { return None; }
    let mut surf = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(b1, 13)(b1, &mut surf);
    release(b1);
    if surf.is_null() { return None; }
    let mut d3d = std::ptr::null_mut();
    let iid_dev = Guid(0xdb6f6ddb, 0xac77, 0x4e88, [0x82, 0x53, 0x81, 0x9d, 0xf9, 0xbb, 0xf1, 0x40]);
    slot::<unsafe extern "system" fn(*mut Obj, *const Guid, *mut *mut Obj) -> Hr>(surf, 7)(surf, &iid_dev, &mut d3d);
    release(surf);
    if d3d.is_null() { return None; }
    let mut ctx = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(d3d, 40)(d3d, &mut ctx);
    let desc = [4u32, 0];
    let mut q = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *const [u32; 2], *mut *mut Obj) -> Hr>(d3d, 24)(d3d, &desc, &mut q);
    release(d3d);
    if q.is_null() { release(ctx); return None; }
    slot::<unsafe extern "system" fn(*mut Obj, *mut Obj)>(ctx, 27)(ctx, q);
    ORIG_DRAW_INDEXED.get_or_init(|| *(*ctx).vtbl.add(12) as usize);
    patch_vtbl(ctx, 12, draw_indexed_probe as *const ());
    Some((ctx, q))
}
static ORIG_DRAW_INDEXED: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
unsafe extern "system" fn draw_indexed_probe(ctx: *mut Obj, n: u32, start: u32, base: i32) {
    static K: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if K.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 4 {
        let mut cbs = [std::ptr::null_mut::<Obj>(); 14];
        slot::<unsafe extern "system" fn(*mut Obj, u32, u32, *mut *mut Obj)>(ctx, 77)(ctx, 0, 14, cbs.as_mut_ptr());
        let mut vcbs = [std::ptr::null_mut::<Obj>(); 14];
        slot::<unsafe extern "system" fn(*mut Obj, u32, u32, *mut *mut Obj)>(ctx, 72)(ctx, 0, 14, vcbs.as_mut_ptr());
        let (mut ps, mut nci) = (std::ptr::null_mut::<Obj>(), 0u32);
        slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj, *mut *mut Obj, *mut u32)>(ctx, 74)(ctx, &mut ps, std::ptr::null_mut(), &mut nci);
        let mut samp = [std::ptr::null_mut::<Obj>(); 2];
        slot::<unsafe extern "system" fn(*mut Obj, u32, u32, *mut *mut Obj)>(ctx, 75)(ctx, 0, 2, samp.as_mut_ptr());
        let mut rtv = std::ptr::null_mut();
        slot::<unsafe extern "system" fn(*mut Obj, u32, *mut *mut Obj, *mut *mut Obj)>(ctx, 89)(ctx, 1, &mut rtv, std::ptr::null_mut());
        let mut rres = std::ptr::null_mut();
        let mut rd = [0u32; 5];
        if !rtv.is_null() {
            slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(rtv, 7)(rtv, &mut rres);
            slot::<unsafe extern "system" fn(*mut Obj, *mut [u32; 5])>(rtv, 8)(rtv, &mut rd);
            release(rtv);
        }
        crate::diag::trace(&format!("draw {n}: thread {:x} RTV res {rres:?} fmt {} dim {}", GetCurrentThreadId(), rd[0], rd[1]));
        let mut all = [std::ptr::null_mut::<Obj>(); 8];
        let mut dsv = std::ptr::null_mut();
        slot::<unsafe extern "system" fn(*mut Obj, u32, *mut *mut Obj, *mut *mut Obj)>(ctx, 89)(ctx, 8, all.as_mut_ptr(), &mut dsv);
        let ress: Vec<String> = all.iter().map(|v| if v.is_null() { "-".into() } else {
            let mut r = std::ptr::null_mut(); slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(*v, 7)(*v, &mut r);
            let s = format!("{r:?}"); if !r.is_null() { release(r); } release(*v); s }).collect();
        crate::diag::trace(&format!("draw {n}: RTVs {} dsv {dsv:?}", ress.join(" ")));
        if !dsv.is_null() { release(dsv); }
        if !rres.is_null() { release(rres); }
        crate::diag::trace(&format!("draw {n}: PS {ps:?} cbs {:?} VS cbs {:?} samplers {:?}", cbs.iter().map(|c| !c.is_null()).collect::<Vec<_>>(), vcbs.iter().map(|c| !c.is_null()).collect::<Vec<_>>(), samp));
        for sm in samp.iter().filter(|c| !c.is_null()) {
            let mut sd = [0u32; 13];
            slot::<unsafe extern "system" fn(*mut Obj, *mut [u32; 13])>(*sm, 7)(*sm, &mut sd);
            crate::diag::trace(&format!("draw {n}: sampler filter {:#x} addr {} {} {} bias {} aniso {} cmp {} border {:?} lod {}..{}", sd[0], sd[1], sd[2], sd[3], f32::from_bits(sd[4]), sd[5], sd[6], &sd[7..11].iter().map(|b| f32::from_bits(*b)).collect::<Vec<_>>(), f32::from_bits(sd[11]), f32::from_bits(sd[12])));
        }
        for c in cbs.iter().chain(vcbs.iter()).chain(samp.iter()).filter(|c| !c.is_null()) { release(*c); }
        if !ps.is_null() { release(ps); }
        let mut srv = [std::ptr::null_mut::<Obj>(); 2];
        slot::<unsafe extern "system" fn(*mut Obj, u32, u32, *mut *mut Obj)>(ctx, 73)(ctx, 0, 2, srv.as_mut_ptr());
        for (i, v) in srv.iter().enumerate() {
            if v.is_null() { crate::diag::trace(&format!("draw {n}: srv {i} null")); continue; }
            let mut vd = [0u32; 6];
            slot::<unsafe extern "system" fn(*mut Obj, *mut [u32; 6])>(*v, 8)(*v, &mut vd);
            let mut res = std::ptr::null_mut();
            slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(*v, 7)(*v, &mut res);
            let tex = qi(res, &Guid(0x6f15aaf2, 0xd208, 0x4e89, [0x9a, 0xb4, 0x48, 0x95, 0x35, 0xd3, 0x4f, 0x9c]));
            let mut d = [0u32; 11];
            if !tex.is_null() { slot::<unsafe extern "system" fn(*mut Obj, *mut [u32; 11])>(tex, 10)(tex, &mut d); }
            crate::diag::trace(&format!("draw {n}: srv {i} view fmt {} dim {} mips {}+{} tex {:?} {}x{} fmt {} texmips {} usage {} bind {:#x} misc {:#x}", vd[0], vd[1], vd[2], vd[3] as i32, tex, d[0], d[1], d[4], d[2], d[7], d[8], d[10]));
            if !tex.is_null() {
                let (mut td, mut cd, mut vd2) = (std::ptr::null_mut::<Obj>(), std::ptr::null_mut::<Obj>(), std::ptr::null_mut::<Obj>());
                slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(tex, 3)(tex, &mut td);
                slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(ctx, 3)(ctx, &mut cd);
                slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(*v, 3)(*v, &mut vd2);
                crate::diag::trace(&format!("draw {n}: srv {i} devices: texture {td:?} view {vd2:?} context {cd:?}"));
                for x in [td, cd, vd2] { if !x.is_null() { release(x); } }
            }
            if i == 1 && d[4] == 65 { count_texture(tex, 118); }
            if !tex.is_null() { release(tex); }
            release(res); release(*v);
        }
    }
    std::mem::transmute::<usize, unsafe extern "system" fn(*mut Obj, u32, u32, i32)>(*ORIG_DRAW_INDEXED.get().unwrap())(ctx, n, start, base)
}

unsafe fn stats_end((ctx, q): (*mut Obj, *mut Obj)) {
    patch_vtbl(ctx, 12, *ORIG_DRAW_INDEXED.get().unwrap() as *const ());
    slot::<unsafe extern "system" fn(*mut Obj, *mut Obj)>(ctx, 28)(ctx, q);
    let mut st = [0u64; 11];
    for _ in 0..200 {
        if slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *mut c_void, u32, u32) -> Hr>(ctx, 29)(ctx, q, st.as_mut_ptr() as _, 88, 0) == 0 { break; }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    crate::diag::trace(&format!("batch stats: IA verts {} prims {} VS {} clip in {} out {} PS {}", st[0], st[1], st[2], st[5], st[6], st[7]));
    release(q); release(ctx);
}

unsafe extern "system" fn ctx_apply_state(o: *mut Obj, target: *mut Obj, b: *mut Obj) -> Hr {
    if !b.is_null() { crate::diag::trace(&format!("d2d ApplyState: second argument {b:?} ignored")); }
    let dc = outer(o);
    slot::<unsafe extern "system" fn(*mut Obj, *mut Obj)>(dc, 74)(dc, target);
    S_OK
}
unsafe fn count_texture(t: *mut Obj, x: usize) {
    let mut d = [0u32; 11];
    slot::<unsafe extern "system" fn(*mut Obj, *mut [u32; 11])>(t, 10)(t, &mut d);
    let mut d3d = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(t, 3)(t, &mut d3d);
    let mut ctx = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(d3d, 40)(d3d, &mut ctx);
    let sd: [u32; 11] = [d[0], d[1], 1, 1, d[4], 1, 0, 3, 0, 0x20000, 0];
    let mut st = std::ptr::null_mut();
    if slot::<unsafe extern "system" fn(*mut Obj, *const [u32; 11], *const c_void, *mut *mut Obj) -> Hr>(d3d, 5)(d3d, &sd, std::ptr::null(), &mut st) >= 0 {
        slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *mut Obj)>(ctx, 47)(ctx, st, t);
        let mut m: (*const u8, u32, u32) = (std::ptr::null(), 0, 0);
        if slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, u32, u32, u32, *mut (*const u8, u32, u32)) -> Hr>(ctx, 14)(ctx, st, 0, 1, 0, &mut m) >= 0 {
            let px = std::slice::from_raw_parts(m.0, m.1 as usize * d[1] as usize);
            crate::diag::trace(&format!("atlas {:?} {}x{} fmt {} nonzero {}", t, d[0], d[1], d[4], px.iter().filter(|&&b| b != 0).count()));
            if x != usize::MAX {
                if let Some(dir) = std::env::var_os("AMSHIM_DUMP") {
                    let (w, h) = (d[0] as usize, d[1] as usize);
                    let mut out = Vec::with_capacity(w * h * 4);
                    for y in 0..h { for v in &px[y * m.1 as usize..][..w] { out.extend_from_slice(&[*v, *v, *v, 255]); } }
                    let _ = std::fs::write(std::path::Path::new(&dir).join("atlas-a8.raw"), &out);
                }
            }
            slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, u32)>(ctx, 15)(ctx, st, 0);
        }
        release(st);
    }
    release(ctx); release(d3d);
}

static UPDATE_CLIPS: Mutex<Vec<usize>> = Mutex::new(Vec::new());
unsafe extern "system" fn ctx_update_rect(o: *mut Obj, _bmp: *mut Obj, r: *const [i32; 4]) -> Hr {
    let dc = outer(o);
    let mut clips = UPDATE_CLIPS.lock().unwrap();
    if let Some(i) = clips.iter().position(|&c| c == dc as usize) {
        slot::<unsafe extern "system" fn(*mut Obj)>(dc, 46)(dc);
        clips.swap_remove(i);
    }
    let Some(r) = r.as_ref() else { return S_OK };
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 8 { crate::diag::trace(&format!("d2d atlas update {r:?}")); }
    let mut saved = [0f32; 6];
    slot::<unsafe extern "system" fn(*mut Obj, *mut [f32; 6])>(dc, 31)(dc, &mut saved);
    slot::<unsafe extern "system" fn(*mut Obj, *const [f32; 6])>(dc, 30)(dc, &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let (mut dx, mut dy) = (96f32, 96f32);
    slot::<unsafe extern "system" fn(*mut Obj, *mut f32, *mut f32)>(dc, 52)(dc, &mut dx, &mut dy);
    let rect = [r[0] as f32 * 96.0 / dx, r[1] as f32 * 96.0 / dy, r[2] as f32 * 96.0 / dx, r[3] as f32 * 96.0 / dy];
    slot::<unsafe extern "system" fn(*mut Obj, *const [f32; 4], u32)>(dc, 45)(dc, &rect, 1);
    slot::<unsafe extern "system" fn(*mut Obj, *const [f32; 6])>(dc, 30)(dc, &saved);
    clips.push(dc as usize);
    S_OK
}
unsafe extern "system" fn ctx_bitmap_from_surface(o: *mut Obj, src: *mut Obj, props: *const c_void, out: *mut *mut Obj) -> Hr {
    const IID_BITMAP1: Guid = Guid(0xa898a84c, 0x3873, 0x4588, [0xb0, 0x8b, 0xeb, 0xbf, 0x97, 0x8d, 0xf0, 0x41]);
    if src.is_null() || out.is_null() { return E_INVALIDARG; }
    *out = std::ptr::null_mut();
    let bmp = qi(src, &IID_BITMAP1);
    if bmp.is_null() { crate::diag::trace("d2d private slot 12: source is not an ID2D1Bitmap1"); return E_INVALIDARG; }
    let mut surf = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(bmp, 13)(bmp, &mut surf);
    if surf.is_null() { *out = bmp; return S_OK; }
    release(bmp);
    let dc = outer(o);
    let hr = slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *const c_void, *mut *mut Obj) -> Hr>(dc, 62)(dc, surf, props, out);
    release(surf);
    hr
}
static CONTEXT_PRIV_VTBL: Vtbl<20> = Vtbl({
    let mut v = priv_vtbl!(103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119);
    v[7] = ctx_apply_state as *const ();
    v[10] = ctx_set_clip as *const ();
    v[9] = ctx_update_rect as *const ();
    v[12] = ctx_bitmap_from_surface as *const ();
    v[15] = ctx_draw_batch as *const ();
    v
});

#[link(name = "kernel32")]
extern "system" { fn GetCurrentThreadId() -> u32; }
unsafe fn add_private_ifaces(dev: *mut Obj) {
    add_interface(dev, &[IID_ID2D1DEVICE], IID_DEVICE_PRIVATE, &DEVICE_PRIV_VTBL.0);
    let mut dc = std::ptr::null_mut();
    if slot::<unsafe extern "system" fn(*mut Obj, u32, *mut *mut Obj) -> Hr>(dev, 4)(dev, 0, &mut dc) >= 0 && !dc.is_null() {
        add_interface(dc, &[IID_ID2D1DEVICECONTEXT], IID_CONTEXT_PRIVATE, &CONTEXT_PRIV_VTBL.0);
        patch_vtbl(dc, 86, push_layer as *const ());
        patch_vtbl(dc, 40, push_layer as *const ());
        patch_vtbl(dc, 41, pop_layer as *const ());
        ORIG_DRAW_IMAGE.get_or_init(|| *(*dc).vtbl.add(83) as usize);
        patch_vtbl(dc, 83, draw_image as *const ());
        ORIG_CREATE_EFFECT.get_or_init(|| *(*dc).vtbl.add(63) as usize);
        patch_vtbl(dc, 63, create_effect as *const ());
        release(dc);
    }
}

static EFFECTS: Mutex<Vec<(usize, usize, Guid)>> = Mutex::new(Vec::new());
static ORIG_DRAW_IMAGE: OnceLock<usize> = OnceLock::new();
static ORIG_CREATE_EFFECT: OnceLock<usize> = OnceLock::new();
const CLSID_AFFINE: Guid = Guid(0x6aa97485, 0x6354, 0x4cfc, [0x90, 0x8c, 0xe4, 0xa7, 0x4f, 0x62, 0xc9, 0x6c]);
const CLSID_SHADOW: Guid = Guid(0xc67ea361, 0x1863, 0x4e69, [0x89, 0xdb, 0x69, 0x5d, 0x3e, 0x9a, 0x5b, 0x6b]);
const IID_ID2D1BITMAP1: Guid = Guid(0xa898a84c, 0x3873, 0x4588, [0xb0, 0x8b, 0xeb, 0xbf, 0x97, 0x8d, 0xf0, 0x41]);
#[repr(C)]
struct BitmapProps1 { fmt: u32, alpha: u32, dpi_x: f32, dpi_y: f32, options: u32, ctx: *mut c_void }

unsafe extern "system" fn create_effect(ctx: *mut Obj, clsid: *const Guid, out: *mut *mut Obj) -> Hr {
    let orig: unsafe extern "system" fn(*mut Obj, *const Guid, *mut *mut Obj) -> Hr = std::mem::transmute(*ORIG_CREATE_EFFECT.get().unwrap());
    let hr = orig(ctx, clsid, out);
    if hr >= 0 && !(*out).is_null() {
        let mut img = std::ptr::null_mut();
        slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(*out, 18)(*out, &mut img);
        if !img.is_null() {
            release(img);
            let mut e = EFFECTS.lock().unwrap();
            e.retain(|x| x.0 != img as usize);
            e.push((img as usize, *out as usize, *clsid));
        }
    }
    hr
}

unsafe fn read_bitmap(ctx: *mut Obj, b: *mut Obj) -> Option<(Vec<u8>, usize, usize)> {
    let mut ps = [0u32; 2];
    slot::<unsafe extern "system" fn(*mut Obj, *mut [u32; 2]) -> *mut [u32; 2]>(b, 5)(b, &mut ps);
    let mut pf = [0u32; 2];
    slot::<unsafe extern "system" fn(*mut Obj, *mut [u32; 2]) -> *mut [u32; 2]>(b, 6)(b, &mut pf);
    if pf[0] != 87 || ps[0] == 0 || ps[1] == 0 || ps[0] > 4096 || ps[1] > 4096 { return None; }
    let props = BitmapProps1 { fmt: 87, alpha: 1, dpi_x: 96.0, dpi_y: 96.0, options: 2 | 4, ctx: std::ptr::null_mut() };
    let mut cpu = std::ptr::null_mut();
    let size = ps[0] as u64 | (ps[1] as u64) << 32;
    if slot::<unsafe extern "system" fn(*mut Obj, u64, *const c_void, u32, *const BitmapProps1, *mut *mut Obj) -> Hr>(ctx, 57)(ctx, size, std::ptr::null(), 0, &props, &mut cpu) < 0 || cpu.is_null() { return None; }
    let mut out = None;
    if slot::<unsafe extern "system" fn(*mut Obj, *const [u32; 2], *mut Obj, *const [u32; 4]) -> Hr>(cpu, 8)(cpu, std::ptr::null(), b, std::ptr::null()) >= 0 {
        #[repr(C)] struct Mapped { pitch: u32, bits: *const u8 }
        let mut m = Mapped { pitch: 0, bits: std::ptr::null() };
        if slot::<unsafe extern "system" fn(*mut Obj, u32, *mut Mapped) -> Hr>(cpu, 14)(cpu, 1, &mut m) >= 0 && !m.bits.is_null() {
            let (w, h) = (ps[0] as usize, ps[1] as usize);
            let mut v = Vec::with_capacity(w * h * 4);
            for y in 0..h { v.extend_from_slice(std::slice::from_raw_parts(m.bits.add(y * m.pitch as usize), w * 4)); }
            slot::<unsafe extern "system" fn(*mut Obj) -> Hr>(cpu, 15)(cpu);
            out = Some((v, w, h));
        }
    }
    release(cpu);
    out
}

unsafe fn render_image(ctx: *mut Obj, image: *mut Obj, depth: u32) -> Option<(Vec<u8>, usize, usize, f32, f32)> {
    let b = qi(image, &IID_ID2D1BITMAP1);
    if !b.is_null() { let r = read_bitmap(ctx, b); release(b); return r.map(|(v, w, h)| (v, w, h, 0.0, 0.0)); }
    let Some((_, fx, clsid)) = EFFECTS.lock().unwrap().iter().rev().find(|e| e.0 == image as usize).copied() else { return None };
    if depth > 4 { return None; }
    let fx = fx as *mut Obj;
    let get = |i: u32, out: &mut [f32]| slot::<unsafe extern "system" fn(*mut Obj, u32, u32, *mut f32, u32) -> Hr>(fx, 11)(fx, i, 0, out.as_mut_ptr(), out.len() as u32 * 4) >= 0;
    let mut input = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, u32, *mut *mut Obj)>(fx, 16)(fx, 0, &mut input);
    if input.is_null() { return None; }
    if clsid == CLSID_SHADOW && depth == 0 {
        if let Some(b) = source_bitmap(input, 0) {
            let mut t = std::ptr::null_mut();
            slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj)>(ctx, 75)(ctx, &mut t);
            if !t.is_null() { crate::d3d::note_shadow_source(b, t); release(t); }
            release(b);
        }
    }
    let src = render_image(ctx, input, depth + 1);
    release(input);
    let (v, w, h, x, y) = src?;
    if clsid == CLSID_AFFINE {
        let mut m = [0f32; 6];
        if !get(2, &mut m) || m[..4] != [1.0, 0.0, 0.0, 1.0] { crate::diag::trace(&format!("d2d DrawImage: unsupported affine {m:?}")); return None; }
        return Some((v, w, h, x + m[4], y + m[5]));
    }
    if clsid == CLSID_SHADOW {
        let (mut sigma, mut color) = ([3.0f32], [0.0f32, 0.0, 0.0, 1.0]);
        get(0, &mut sigma);
        get(1, &mut color);
        let (out, w2, h2, pad) = crate::geom::shadow(&v, w, h, sigma[0], color);
        return Some((out, w2, h2, x - pad as f32, y - pad as f32));
    }
    crate::diag::trace(&format!("d2d DrawImage: unsupported effect {:08x}", clsid.0));
    None
}

unsafe fn source_bitmap(image: *mut Obj, depth: u32) -> Option<*mut Obj> {
    let b = qi(image, &IID_ID2D1BITMAP1);
    if !b.is_null() { return Some(b); }
    let fx = EFFECTS.lock().unwrap().iter().rev().find(|e| e.0 == image as usize)?.1 as *mut Obj;
    if depth > 4 { return None; }
    let mut input = std::ptr::null_mut();
    slot::<unsafe extern "system" fn(*mut Obj, u32, *mut *mut Obj)>(fx, 16)(fx, 0, &mut input);
    if input.is_null() { return None; }
    let r = source_bitmap(input, depth + 1);
    release(input);
    r
}

unsafe extern "system" fn draw_image(ctx: *mut Obj, image: *mut Obj, offset: *const [f32; 2], rect: *const [f32; 4], interp: u32, mode: u32) {
    let orig: unsafe extern "system" fn(*mut Obj, *mut Obj, *const [f32; 2], *const [f32; 4], u32, u32) = std::mem::transmute(*ORIG_DRAW_IMAGE.get().unwrap());
    let effect = !image.is_null() && EFFECTS.lock().unwrap().iter().any(|e| e.0 == image as usize);
    if effect && EFFECTS.lock().unwrap().iter().any(|e| e.0 == image as usize && e.2 == crate::d2dmesh::CLSID_MESH) {
        if let Some(b) = source_bitmap(image, 0) {
            crate::d2dmesh::draw(ctx, b, offset.as_ref().copied().unwrap_or([0.0; 2]));
            release(b);
        }
        return;
    }
    if effect {
        if let Some((px, w, h, x, y)) = render_image(ctx, image, 0) {
            let props = BitmapProps1 { fmt: 87, alpha: 1, dpi_x: 96.0, dpi_y: 96.0, options: 0, ctx: std::ptr::null_mut() };
            let mut bmp = std::ptr::null_mut();
            let size = w as u64 | (h as u64) << 32;
            if slot::<unsafe extern "system" fn(*mut Obj, u64, *const u8, u32, *const BitmapProps1, *mut *mut Obj) -> Hr>(ctx, 57)(ctx, size, px.as_ptr(), w as u32 * 4, &props, &mut bmp) >= 0 && !bmp.is_null() {
                let off = offset.as_ref().copied().unwrap_or([0.0; 2]);
                let (r, o) = match rect.as_ref() {
                    Some(r) => ([r[0] - x, r[1] - y, r[2] - x, r[3] - y], off),
                    None => ([0.0, 0.0, w as f32, h as f32], [off[0] + x, off[1] + y]),
                };
                orig(ctx, bmp, &o, &r, interp, mode);
                release(bmp);
                return;
            }
        }
    }
    orig(ctx, image, offset, rect, interp, mode)
}

#[repr(C)]
struct LayerParams { content: [f32; 4], mask: *mut Obj, mask_aa: u32, mask_transform: [f32; 6], opacity: f32, brush: *mut Obj, options: u32 }
unsafe extern "system" fn push_layer(ctx: *mut Obj, p: *const LayerParams, _layer: *mut Obj) {
    let (clip, aa) = if p.is_null() { (crate::geom::layer_clip([-f32::MAX, -f32::MAX, f32::MAX, f32::MAX], None, 1.0), 0) } else {
        let p = &*p;
        let mut b = [0f32; 4];
        let mask = (!p.mask.is_null() && slot::<unsafe extern "system" fn(*mut Obj, *const [f32; 6], *mut [f32; 4]) -> Hr>(p.mask, 4)(p.mask, &p.mask_transform, &mut b) >= 0).then_some(b);
        (crate::geom::layer_clip(p.content, mask, p.opacity), p.mask_aa)
    };
    static SEEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if SEEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 8 {
        let p = p.as_ref();
        crate::diag::trace(&format!("d2d PushLayer as clip {clip:?} (mask {}, opacity {:?}, brush {})", p.map_or(false, |p| !p.mask.is_null()), p.map(|p| p.opacity), p.map_or(false, |p| !p.brush.is_null())));
    }
    slot::<unsafe extern "system" fn(*mut Obj, *const [f32; 4], u32)>(ctx, 45)(ctx, &clip, aa);
}
unsafe extern "system" fn pop_layer(ctx: *mut Obj) { slot::<unsafe extern "system" fn(*mut Obj)>(ctx, 46)(ctx) }

unsafe extern "system" fn p_combine(o: *mut Obj, mode: u32, a: *mut Obj, ma: *const [f32; 6], b: *mut Obj, mb: *const [f32; 6], tol: f32, out: *mut *mut Obj) -> Hr {
    let f = (*(o as *mut Priv)).fac;
    if out.is_null() || a.is_null() || b.is_null() { return E_INVALIDARG; }
    *out = std::ptr::null_mut();
    let mut ta = std::ptr::null_mut();
    if !ma.is_null() {
        let hr = slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *const [f32; 6], *mut *mut Obj) -> Hr>(f, 9)(f, a, ma, &mut ta);
        if hr < 0 { return hr; }
    }
    let src = if ta.is_null() { a } else { ta };
    let mut path = std::ptr::null_mut();
    let mut hr = slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(f, 10)(f, &mut path);
    if hr >= 0 {
        let mut sink = std::ptr::null_mut();
        hr = slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(path, 17)(path, &mut sink);
        if hr >= 0 {
            hr = slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, u32, *const [f32; 6], f32, *mut Obj) -> Hr>(src, 11)(src, b, mode, mb, tol, sink);
            let close = slot::<unsafe extern "system" fn(*mut Obj) -> Hr>(sink, 9)(sink);
            if hr >= 0 { hr = close; }
            release(sink);
        }
        if hr >= 0 { *out = path; } else { release(path); crate::diag::trace(&format!("d2d private Combine mode {mode} failed {hr:#x}")); }
    }
    if !ta.is_null() { release(ta); }
    hr
}

unsafe extern "system" fn p_gradient(_: *mut Obj, stops: *const [f32; 5], n: u32, _gamma: u32, _pre: u32, _post: u32,
        _precision: u32, _extend: u32, _interp: u32, format: u32, out: *mut u8, size: u32) -> Hr {
    if out.is_null() || (n > 0 && stops.is_null()) { return E_INVALIDARG; }
    if format != 87 && format != 28 { crate::diag::trace(&format!("d2d private GradientStrip: format {format} not supported")); return E_NOTIMPL; }
    let st: Vec<(f32, [f32; 4])> = (0..n as usize).map(|i| { let s = *stops.add(i); (s[0], [s[1], s[2], s[3], s[4]]) }).collect();
    let buf = std::slice::from_raw_parts_mut(out, size as usize);
    crate::geom::gradient_strip(&st, buf);
    if format == 28 { buf.chunks_exact_mut(4).for_each(|p| p.swap(0, 2)); }
    S_OK
}

static PRIV_VTBL: Vtbl<24> = Vtbl([
    p_qi as *const (), p_addref as *const (), p_release as *const (),
    p_region as *const (), p_combine as *const (), p_gradient as *const (), p_ok as *const (),
    p_notimpl as *const (), p_notimpl as *const (), p_notimpl as *const (), p_notimpl as *const (),
    p_notimpl as *const (), p_notimpl as *const (), p_notimpl as *const (), p_notimpl as *const (),
    p_create_device as *const (),
    p_notimpl as *const (), p_notimpl as *const (), p_notimpl as *const (), p_notimpl as *const (),
    p_notimpl as *const (), p_notimpl as *const (), p_notimpl as *const (), p_notimpl as *const (),
]);

unsafe extern "system" fn factory_qi(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    if *iid == IID_PRIVATE {
        let f = qi(o, &IID_ID2D1FACTORY1);
        if f.is_null() { *out = std::ptr::null_mut(); return E_NOINTERFACE; }
        let p = Box::new(Priv { vtbl: PRIV_VTBL.0.as_ptr(), refs: 1.into(), fac: f });
        *out = Box::into_raw(p) as *mut Obj;
        return S_OK;
    }
    let orig: QiFn = std::mem::transmute(*ORIG_QI.get().unwrap());
    orig(o, iid, out)
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(m: *mut c_void, name: *const u8) -> *mut c_void;
}

static SHARED_FACTORY: OnceLock<usize> = OnceLock::new();
static MULTITHREAD: OnceLock<usize> = OnceLock::new();

#[no_mangle]
pub unsafe extern "system" fn D2D1CreateFactory(_ty: u32, iid: *const Guid, opts: *const c_void, out: *mut *mut Obj) -> Hr {
    if out.is_null() || iid.is_null() { return E_INVALIDARG; }
    *out = std::ptr::null_mut();
    let f = *SHARED_FACTORY.get_or_init(|| {
        let name: Vec<u16> = "d2d1.dll\0".encode_utf16().collect();
        let real = GetProcAddress(LoadLibraryW(name.as_ptr()), b"D2D1CreateFactory\0".as_ptr());
        if real.is_null() { return 0; }
        let real: unsafe extern "system" fn(u32, *const Guid, *const c_void, *mut *mut Obj) -> Hr = std::mem::transmute(real);
        const IID_ID2D1FACTORY: Guid = Guid(0x06152247, 0x6f50, 0x465a, [0x92, 0x45, 0x11, 0x8b, 0xfd, 0x3b, 0x60, 0x07]);
        let mut o = std::ptr::null_mut();
        if real(1, &IID_ID2D1FACTORY, opts, &mut o) < 0 || o.is_null() { return 0; }
        ORIG_QI.get_or_init(|| { let q = *(*o).vtbl as usize; patch_vtbl(o, 0, factory_qi as *const ()); q });
        const IID_MULTITHREAD: Guid = Guid(0x31e6e7bc, 0xe0ff, 0x4d46, [0x8c, 0x64, 0xa0, 0xa8, 0xc4, 0x1c, 0x15, 0xd3]);
        let mt = qi(o, &IID_MULTITHREAD);
        if !mt.is_null() { let _ = MULTITHREAD.set(mt as usize); }
        o as usize
    });
    if f == 0 { return E_NOTIMPL; }
    slot::<unsafe extern "system" fn(*mut Obj, *const Guid, *mut *mut Obj) -> Hr>(f as *mut Obj, 0)(f as *mut Obj, iid, out)
}

pub struct Layer { pub tex: *mut Obj, pub fmt: u32, pub opaque: bool, pub m: [f32; 6], pub clip: Option<[f32; 4]>, pub opacity: f32 }

pub unsafe fn compose(d3d: *mut Obj, target: *mut Obj, fmt: u32, layers: &[Layer], bg: [f32; 4]) -> bool {
    static DC: Mutex<usize> = Mutex::new(0);
    const IID_DXGI_DEVICE: Guid = Guid(0x54ec77fa, 0x1377, 0x44e6, [0x8c, 0x32, 0x88, 0xfd, 0x5f, 0x44, 0xc8, 0x4c]);
    const IID_SURFACE: Guid = Guid(0xcafcb56c, 0x6ac3, 0x4889, [0xbf, 0x47, 0x9e, 0x23, 0xbb, 0xd2, 0x60, 0xec]);
    let mut slot_dc = DC.lock().unwrap();
    if *slot_dc == 0 {
        let Some(&f) = SHARED_FACTORY.get() else { return false };
        let f = f as *mut Obj;
        let dx = qi(d3d, &IID_DXGI_DEVICE);
        if dx.is_null() { return false; }
        let mut dev = std::ptr::null_mut();
        let hr = slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *mut *mut Obj) -> Hr>(f, 17)(f, dx, &mut dev);
        release(dx);
        if hr < 0 || dev.is_null() { return false; }
        let mut dc = std::ptr::null_mut();
        slot::<unsafe extern "system" fn(*mut Obj, u32, *mut *mut Obj) -> Hr>(dev, 4)(dev, 0, &mut dc);
        release(dev);
        if dc.is_null() { return false; }
        *slot_dc = dc as usize;
    }
    let dc = *slot_dc as *mut Obj;
    #[repr(C)]
    struct Props { fmt: u32, alpha: u32, dpi_x: f32, dpi_y: f32, options: u32, ctx: *mut c_void }
    let bitmap = |tex: *mut Obj, fmt: u32, alpha: u32, options: u32| -> *mut Obj {
        let surf = qi(tex, &IID_SURFACE);
        if surf.is_null() { return surf; }
        let p = Props { fmt, alpha, dpi_x: 96.0, dpi_y: 96.0, options, ctx: std::ptr::null_mut() };
        let mut b = std::ptr::null_mut();
        slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *const Props, *mut *mut Obj) -> Hr>(dc, 62)(dc, surf, &p, &mut b);
        release(surf);
        b
    };
    let tb = bitmap(target, fmt, 1, 1 | 2);
    if tb.is_null() { return false; }
    slot::<unsafe extern "system" fn(*mut Obj, *mut Obj)>(dc, 74)(dc, tb);
    slot::<unsafe extern "system" fn(*mut Obj)>(dc, 48)(dc);
    let transform = slot::<unsafe extern "system" fn(*mut Obj, *const [f32; 6])>(dc, 30);
    const IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    transform(dc, &IDENTITY);
    slot::<unsafe extern "system" fn(*mut Obj, *const [f32; 4])>(dc, 47)(dc, &bg);
    for l in layers {
        let b = bitmap(l.tex, l.fmt, if l.opaque { 3 } else { 1 }, 0);
        if b.is_null() { continue; }
        let mut size = [0f32; 2];
        slot::<unsafe extern "system" fn(*mut Obj, *mut [f32; 2]) -> *mut [f32; 2]>(b, 4)(b, &mut size);
        // 1: aliased clip edge, nearest pixel (0) unless the layer is scaled
        if let Some(c) = &l.clip { slot::<unsafe extern "system" fn(*mut Obj, *const [f32; 4], u32)>(dc, 45)(dc, c, 1); }
        transform(dc, &l.m);
        let filter = (l.m[..4] != IDENTITY[..4]) as u32;
        slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *const [f32; 4], f32, u32, *const [f32; 4])>(dc, 26)(dc, b, &[0.0, 0.0, size[0], size[1]], l.opacity, filter, std::ptr::null());
        transform(dc, &IDENTITY);
        if l.clip.is_some() { slot::<unsafe extern "system" fn(*mut Obj)>(dc, 46)(dc); }
        release(b);
    }
    let hr = slot::<unsafe extern "system" fn(*mut Obj, *mut u64, *mut u64) -> Hr>(dc, 49)(dc, std::ptr::null_mut(), std::ptr::null_mut());
    slot::<unsafe extern "system" fn(*mut Obj, *mut Obj)>(dc, 74)(dc, std::ptr::null_mut());
    release(tb);
    hr >= 0
}

pub struct D2dLock(*mut Obj);
impl D2dLock {
    pub fn new() -> Self {
        let mt = crate::d3d::multithread();
        if !mt.is_null() { unsafe { slot::<unsafe extern "system" fn(*mut Obj)>(mt, 3)(mt) } }
        D2dLock(mt)
    }
}
impl Drop for D2dLock {
    fn drop(&mut self) { if !self.0.is_null() { unsafe { slot::<unsafe extern "system" fn(*mut Obj)>(self.0, 4)(self.0) } } }
}

const IID_RECT_GEOMETRY: Guid = Guid(0x2cd906a2, 0x12e2, 0x11dc, [0x9f, 0xed, 0x00, 0x11, 0x43, 0xa0, 0x55, 0xf9]);
static ORIG_COMBINE: std::sync::Mutex<Vec<(usize, usize)>> = std::sync::Mutex::new(Vec::new());
unsafe fn hook_combine(g: *mut Obj) {
    let mut h = ORIG_COMBINE.lock().unwrap();
    if h.iter().any(|e| e.0 == (*g).vtbl as usize) { return; }
    h.push(((*g).vtbl as usize, *(*g).vtbl.add(11) as usize));
    patch_vtbl(g, 11, rect_combine as *const ());
}
unsafe extern "system" fn outline(g: *mut Obj, m: *const [f32; 6], tol: f32, sink: *mut Obj) -> Hr {
    slot::<unsafe extern "system" fn(*mut Obj, u32, *const [f32; 6], f32, *mut Obj) -> Hr>(g, 9)(g, 0, m, tol, sink)
}

unsafe fn emit(sink: *mut Obj, p: &[[f32; 2]]) {
    slot::<unsafe extern "system" fn(*mut Obj, u64, u32)>(sink, 5)(sink, pt(p[0][0], p[0][1]), 0);
    slot::<unsafe extern "system" fn(*mut Obj, *const [f32; 2], u32)>(sink, 6)(sink, p[1..].as_ptr(), p.len() as u32 - 1);
    slot::<unsafe extern "system" fn(*mut Obj, u32)>(sink, 8)(sink, 1);
}
static ORIG_WIDENED: OnceLock<usize> = OnceLock::new();

unsafe fn rect_of(g: *mut Obj) -> Option<crate::geom::Rect> {
    let r = qi(g, &IID_RECT_GEOMETRY);
    if r.is_null() { return None; }
    let mut out = [0f32; 4];
    slot::<unsafe extern "system" fn(*mut Obj, *mut [f32; 4])>(r, 17)(r, &mut out);
    release(r);
    Some(out)
}
fn pt(x: f32, y: f32) -> u64 { (x.to_bits() as u64) | ((y.to_bits() as u64) << 32) }

unsafe fn rects_of(g: *mut Obj) -> Option<Vec<crate::geom::Rect>> {
    const IID_GEOMETRY_GROUP: Guid = Guid(0x2cd906a6, 0x12e2, 0x11dc, [0x9f, 0xed, 0x00, 0x11, 0x43, 0xa0, 0x55, 0xf9]);
    if let Some(r) = rect_of(g) { return Some(vec![r]); }
    let grp = qi(g, &IID_GEOMETRY_GROUP);
    if grp.is_null() { return None; }
    let n = slot::<unsafe extern "system" fn(*mut Obj) -> u32>(grp, 18)(grp) as usize;
    let mut src = vec![std::ptr::null_mut::<Obj>(); n];
    slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj, u32)>(grp, 19)(grp, src.as_mut_ptr(), n as u32);
    release(grp);
    let rects: Vec<_> = src.iter().map(|&g| rect_of(g)).collect();
    src.into_iter().filter(|g| !g.is_null()).for_each(|g| release(g));
    rects.into_iter().collect()
}

#[repr(C)]
struct Collect { vt: *const *const (), figs: Vec<Vec<[f32; 2]>> }
unsafe fn col<'a>(o: *mut Obj) -> &'a mut Collect { &mut *(o as *mut Collect) }
unsafe extern "system" fn c_qi(o: *mut Obj, _: *const Guid, out: *mut *mut Obj) -> Hr { *out = o; S_OK }
unsafe extern "system" fn c_ref(_: *mut Obj) -> u32 { 1 }
unsafe extern "system" fn c_nop(_: *mut Obj, _: u32) {}
unsafe extern "system" fn c_begin(o: *mut Obj, p: u64, _: u32) { col(o).figs.push(vec![[f32::from_bits(p as u32), f32::from_bits((p >> 32) as u32)]]); }
unsafe extern "system" fn c_lines(o: *mut Obj, p: *const [f32; 2], n: u32) {
    if let Some(f) = col(o).figs.last_mut() { f.extend_from_slice(std::slice::from_raw_parts(p, n as usize)); }
}
unsafe extern "system" fn c_beziers(o: *mut Obj, b: *const [[f32; 2]; 3], n: u32) {
    if let Some(f) = col(o).figs.last_mut() { for i in 0..n as usize { f.push((*b.add(i))[2]); } }
}
unsafe extern "system" fn c_close(_: *mut Obj) -> Hr { S_OK }
static COLLECT_VTBL: Vtbl<10> = Vtbl([
    c_qi as *const (), c_ref as *const (), c_ref as *const (), c_nop as *const (), c_nop as *const (),
    c_begin as *const (), c_lines as *const (), c_beziers as *const (), c_nop as *const (), c_close as *const (),
]);

unsafe fn polygons_of(g: *mut Obj, m: *const [f32; 6], tol: f32) -> Option<Vec<Vec<[f32; 2]>>> {
    let mut c = Collect { vt: COLLECT_VTBL.0.as_ptr(), figs: Vec::new() };
    let tol = if tol > 0.0 { tol } else { 0.25 };
    let hr = slot::<unsafe extern "system" fn(*mut Obj, u32, *const [f32; 6], f32, *mut Collect) -> Hr>(g, 9)(g, 1, m, tol, &mut c);
    (hr >= 0).then_some(c.figs)
}

unsafe extern "system" fn rect_combine(g: *mut Obj, input: *mut Obj, mode: u32, m: *const [f32; 6], tol: f32, sink: *mut Obj) -> Hr {
    const INTERSECT: u32 = 1;
    if let (INTERSECT, false, Some(a), Some(bs)) = (mode, sink.is_null(), rect_of(g), rects_of(input)) {
        let bs: Option<Vec<_>> = bs.into_iter().map(|b| crate::geom::transform_rect(b, m.as_ref())).collect();
        if let Some(bs) = bs {
            for r in bs.into_iter().filter_map(|b| crate::geom::intersect(a, b)) {
                emit(sink, &[[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]]);
            }
            return S_OK;
        }
    }
    if let (INTERSECT, false, Some(a), Some(polys)) = (mode, sink.is_null(), rect_of(g), polygons_of(input, m, tol)) {
        for p in polys.iter().map(|p| crate::geom::clip_polygon(p, a)).filter(|p| p.len() >= 3) { emit(sink, &p); }
        return S_OK;
    }
    if let (INTERSECT, false, Some(bs)) = (mode, sink.is_null(), rects_of(input)) {
        let bs: Option<Vec<_>> = bs.into_iter().map(|b| crate::geom::transform_rect(b, m.as_ref())).collect();
        if let (Some(bs), Some(polys)) = (bs, polygons_of(g, std::ptr::null(), tol)) {
            for b in bs { for p in polys.iter().map(|p| crate::geom::clip_polygon(p, b)).filter(|p| p.len() >= 3) { emit(sink, &p); } }
            return S_OK;
        }
    }
    if let (INTERSECT, false, Some(pa), Some(pb)) = (mode, sink.is_null(), polygons_of(g, std::ptr::null(), tol), polygons_of(input, m, tol)) {
        let (subject, window) = match (pa.as_slice(), pb.as_slice()) {
            (_, [w]) if crate::geom::is_convex(w) => (&pa, w),
            ([w], _) if crate::geom::is_convex(w) => (&pb, w),
            _ => (&pa, &Vec::new()),
        };
        if !window.is_empty() {
            for p in subject.iter().map(|p| crate::geom::clip_convex(p, window)).filter(|p| p.len() >= 3) { emit(sink, &p); }
            return S_OK;
        }
    }
    const EXCLUDE: u32 = 3;
    if let (EXCLUDE, false, Some(pa), Some(pb)) = (mode, sink.is_null(), polygons_of(g, std::ptr::null(), tol), polygons_of(input, m, tol)) {
        if let Some(r) = crate::geom::exclude(&pa, &pb) {
            for p in &r { emit(sink, p); }
            return S_OK;
        }
    }
    const XOR: u32 = 2;
    if let (EXCLUDE | XOR, false, Some(pa), Some(pb)) = (mode, sink.is_null(), polygons_of(g, std::ptr::null(), tol), polygons_of(input, m, tol)) {
        slot::<unsafe extern "system" fn(*mut Obj, u32)>(sink, 3)(sink, 0);
        for p in crate::geom::even_odd_fallback(&pa, &pb, mode == XOR) { emit(sink, &p); }
        return S_OK;
    }
    let kind = [(0x2cd906a3u32, "rounded"), (0x2cd906a4, "ellipse"), (0x2cd906a5, "path"), (0x2cd906bb, "transformed")]
        .iter().find(|(d1, _)| { let o = qi(input, &Guid(*d1, 0x12e2, 0x11dc, [0x9f, 0xed, 0x00, 0x11, 0x43, 0xa0, 0x55, 0xf9])); let ok = !o.is_null(); if ok { release(o); } ok })
        .map_or("?", |k| k.1);
    crate::diag::trace(&format!("d2d CombineWithGeometry fallback: mode {mode} self {:?} input {kind} {:?}", rect_of(g), rects_of(input)));
    let orig = ORIG_COMBINE.lock().unwrap().iter().find(|e| e.0 == (*g).vtbl as usize).map_or(0, |e| e.1);
    if orig == 0 { return E_NOTIMPL; }
    let orig: unsafe extern "system" fn(*mut Obj, *mut Obj, u32, *const [f32; 6], f32, *mut Obj) -> Hr = std::mem::transmute(orig);
    orig(g, input, mode, m, tol, sink)
}

unsafe extern "system" fn inflated_bounds(g: *mut Obj, width: f32, _style: *mut Obj, m: *const [f32; 6], _tol: f32, out: *mut [f32; 4]) -> Hr {
    let hr = slot::<unsafe extern "system" fn(*mut Obj, *const [f32; 6], *mut [f32; 4]) -> Hr>(g, 4)(g, m, out);
    if hr < 0 { return hr; }
    let h = width.abs() / 2.0;
    let b = &mut *out;
    if b[0] <= b[2] { *b = [b[0] - h, b[1] - h, b[2] + h, b[3] + h]; }
    S_OK
}

unsafe extern "system" fn rect_widened(g: *mut Obj, width: f32, style: *mut Obj, m: *const [f32; 6], tol: f32, out: *mut [f32; 4]) -> Hr {
    if !style.is_null() {
        let orig: unsafe extern "system" fn(*mut Obj, f32, *mut Obj, *const [f32; 6], f32, *mut [f32; 4]) -> Hr = std::mem::transmute(*ORIG_WIDENED.get().unwrap());
        return orig(g, width, style, m, tol, out);
    }
    let hr = slot::<unsafe extern "system" fn(*mut Obj, *const [f32; 6], *mut [f32; 4]) -> Hr>(g, 4)(g, m, out);
    if hr >= 0 { let h = width / 2.0; let b = &mut *out; b[0] -= h; b[1] -= h; b[2] += h; b[3] += h; }
    hr
}

unsafe fn ellipse_of(g: *mut Obj) -> [f32; 4] {
    let mut e = [0f32; 4];
    slot::<unsafe extern "system" fn(*mut Obj, *mut [f32; 4])>(g, 17)(g, &mut e);
    e
}
unsafe extern "system" fn ellipse_bounds(g: *mut Obj, m: *const [f32; 6], out: *mut [f32; 4]) -> Hr {
    if out.is_null() { return E_INVALIDARG; }
    *out = crate::geom::ellipse_bounds(ellipse_of(g), m.as_ref());
    S_OK
}
#[repr(C)]
struct Point2F { x: f32, y: f32 }
unsafe extern "system" fn ellipse_contains(g: *mut Obj, p: Point2F, m: *const [f32; 6], _tol: f32, out: *mut i32) -> Hr {
    if out.is_null() { return E_INVALIDARG; }
    *out = crate::geom::ellipse_contains(ellipse_of(g), m.as_ref(), [p.x, p.y]) as i32;
    S_OK
}

#[no_mangle]
pub unsafe extern "system" fn amshim_init_d2d() {
    crate::diag::late_init();
    crate::d3d::hook_dxgi();
    crate::d3d::hook_create_device();
    let iid = IID_ID2D1FACTORY1;
    let mut f = std::ptr::null_mut();
    if D2D1CreateFactory(0, &iid, std::ptr::null(), &mut f) >= 0 && !f.is_null() {
        crate::d2dmesh::hook_factory(f);
        let mut g = std::ptr::null_mut();
        let r = RectF { l: 0.0, t: 0.0, r: 1.0, b: 1.0 };
        if slot::<unsafe extern "system" fn(*mut Obj, *const RectF, *mut *mut Obj) -> Hr>(f, 5)(f, &r, &mut g) >= 0 && !g.is_null() {
            ORIG_WIDENED.get_or_init(|| *(*g).vtbl.add(5) as usize);
            patch_vtbl(g, 5, rect_widened as *const ());
            patch_vtbl(g, 12, outline as *const ());
            hook_combine(g);
            release(g);
        }
        let mut path = std::ptr::null_mut();
        if slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(f, 10)(f, &mut path) >= 0 && !path.is_null() {
            hook_combine(path);
            patch_vtbl(path, 5, inflated_bounds as *const ());
            patch_vtbl(path, 12, outline as *const ());
            release(path);
        }
        let mut rr = std::ptr::null_mut();
        let round = [0.0f32, 0.0, 1.0, 1.0, 0.25, 0.25];
        if slot::<unsafe extern "system" fn(*mut Obj, *const [f32; 6], *mut *mut Obj) -> Hr>(f, 6)(f, &round, &mut rr) >= 0 && !rr.is_null() {
            patch_vtbl(rr, 12, outline as *const ());
            release(rr);
        }
        let mut el = std::ptr::null_mut();
        let ellipse = [0.5f32, 0.5, 0.5, 0.5];
        if slot::<unsafe extern "system" fn(*mut Obj, *const [f32; 4], *mut *mut Obj) -> Hr>(f, 7)(f, &ellipse, &mut el) >= 0 && !el.is_null() {
            patch_vtbl(el, 4, ellipse_bounds as *const ());
            patch_vtbl(el, 5, inflated_bounds as *const ());
            patch_vtbl(el, 7, ellipse_contains as *const ());
            patch_vtbl(el, 12, outline as *const ());
            release(el);
        }
        release(f);
    }
}
