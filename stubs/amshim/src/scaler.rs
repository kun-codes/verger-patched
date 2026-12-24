//! Pictures that Wine shrinks. Its IWICBitmapScaler only copies pixels, whatever quality it is asked for, and leaves out those that are too
//! many: a cover of 563 pixels drawn 520 wide gets jagged edges. The three calls of the scaler that matter are taken over here, for the
//! usual formats with 8 bits per colour; everything else goes to Wine as before.
use crate::com::*;
use crate::resample::{resize, Alpha};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Arc, Mutex, OnceLock};

type Init = unsafe extern "system" fn(*mut Obj, *mut Obj, u32, u32, u32) -> Hr;
type Copy_ = unsafe extern "system" fn(*mut Obj, *const [i32; 4], u32, u32, *mut u8) -> Hr;
type Count = unsafe extern "system" fn(*mut Obj) -> u32;
static REAL: OnceLock<(Init, Copy_, Count)> = OnceLock::new();

#[derive(Clone)]
struct Job { source: usize, from: (usize, usize), to: (usize, usize), bytes: usize, alpha: Alpha, done: Option<Arc<Vec<u8>>> }
static JOBS: Mutex<Option<HashMap<usize, Job>>> = Mutex::new(None);
fn jobs<R>(f: impl FnOnce(&mut HashMap<usize, Job>) -> R) -> R { f(JOBS.lock().unwrap().get_or_insert_with(HashMap::new)) }

const MOST: usize = 64 << 20;   // pixels of the source; 8000 x 8000

fn format(g: &Guid) -> Option<(usize, Alpha)> {
    const WIC: [u8; 7] = [0xb1, 0x85, 0x3d, 0x77, 0x76, 0x8d, 0xc9];
    if (g.0, g.1, g.2) == (0x6fddc324, 0x4e03, 0x4bfe) && g.3[..7] == WIC {
        return match g.3[7] { 0x08 => Some((1, Alpha::None)), 0x0c | 0x0d => Some((3, Alpha::None)), 0x0e => Some((4, Alpha::None)), 0x0f => Some((4, Alpha::Straight)), 0x10 => Some((4, Alpha::Multiplied)), _ => None };
    }
    if *g == Guid(0xf5c7ad2d, 0x6a8d, 0x43dd, [0xa7, 0xa8, 0xa2, 0x99, 0x35, 0x26, 0x1a, 0xe9]) { return Some((4, Alpha::Straight)); }     // 32bppRGBA
    (*g == Guid(0x3cc4a650, 0xa527, 0x4d37, [0xa9, 0x16, 0x31, 0x42, 0xc7, 0xeb, 0xed, 0xba])).then_some((4, Alpha::Multiplied))   // 32bppPRGBA
}

unsafe extern "system" fn initialize(this: *mut Obj, source: *mut Obj, w: u32, h: u32, mode: u32) -> Hr {
    let hr = REAL.get().unwrap().0(this, source, w, h, mode);
    if hr == S_OK { jobs(|j| j.remove(&(this as usize))); }   // one left by a scaler that several threads let go at once
    if hr != S_OK || mode == 0 || source.is_null() || w == 0 || h == 0 { return hr; }
    let (mut sw, mut sh, mut g) = (0u32, 0u32, IID_IUNKNOWN);
    if slot::<unsafe extern "system" fn(*mut Obj, *mut u32, *mut u32) -> Hr>(source, 3)(source, &mut sw, &mut sh) != S_OK { return hr; }
    if slot::<unsafe extern "system" fn(*mut Obj, *mut Guid) -> Hr>(source, 4)(source, &mut g) != S_OK { return hr; }
    let (from, to) = ((sw as usize, sh as usize), (w as usize, h as usize));
    if from == to || sw == 0 || sh == 0 || from.0.saturating_mul(from.1) > MOST || to.0.saturating_mul(to.1) > MOST { return hr; }
    if let Some((bytes, alpha)) = format(&g) { jobs(|j| j.insert(this as usize, Job { source: source as usize, from, to, bytes, alpha, done: None })); }
    hr
}

unsafe fn scaled(this: *mut Obj) -> Option<(Job, Arc<Vec<u8>>)> {
    let job = jobs(|j| j.get(&(this as usize)).cloned())?;
    if let Some(d) = job.done.clone() { return Some((job, d)); }
    // Wine's scaler holds the source as long as it lives itself.
    let source = job.source as *mut Obj;
    let stride = (job.from.0 * job.bytes).next_multiple_of(4);
    let mut px = vec![0u8; stride * job.from.1];
    if slot::<Copy_>(source, 7)(source, std::ptr::null(), stride as u32, u32::try_from(px.len()).ok()?, px.as_mut_ptr()) != S_OK { return None; }
    let d = Arc::new(match job.bytes {
        1 => resize::<1>(&px, stride, job.from, job.to, job.alpha),
        3 => resize::<3>(&px, stride, job.from, job.to, job.alpha),
        _ => resize::<4>(&px, stride, job.from, job.to, job.alpha),
    });
    jobs(|j| if let Some(e) = j.get_mut(&(this as usize)) { e.done = Some(d.clone()); });
    Some((job, d))
}

unsafe extern "system" fn copy_pixels(this: *mut Obj, rc: *const [i32; 4], stride: u32, size: u32, to: *mut u8) -> Hr {
    let real = || REAL.get().unwrap().1(this, rc, stride, size, to);
    let Some((job, px)) = scaled(this) else { return real() };
    let (w, h) = (job.to.0 as i64, job.to.1 as i64);
    let [x, y, cw, ch] = if rc.is_null() { [0, 0, w, h] } else { (*rc).map(i64::from) };
    let row = cw * job.bytes as i64;
    // What is wrong here is left to Wine, which knows the right error.
    if to.is_null() || x < 0 || y < 0 || cw <= 0 || ch <= 0 || x + cw > w || y + ch > h || row > stride as i64 || stride as i64 * (ch - 1) + row > size as i64 { return real(); }
    for i in 0..ch {
        std::ptr::copy_nonoverlapping(px.as_ptr().add((((y + i) * w + x) * job.bytes as i64) as usize), to.add((i * stride as i64) as usize), row as usize);
    }
    S_OK
}

unsafe extern "system" fn let_go(this: *mut Obj) -> u32 {
    // The last owner: forget the picture first, for the address may be used again as soon as Wine has freed it.
    if slot::<Count>(this, 1)(this) == 2 { jobs(|j| j.remove(&(this as usize))); }
    let real = REAL.get().unwrap().2;
    real(this);
    real(this)
}

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(m: *mut c_void, name: *const u8) -> *mut c_void;
}

/// Once, before the first picture is drawn.
pub unsafe fn hook() {
    if REAL.get().is_some() { return; }
    let name: Vec<u16> = "windowscodecs.dll\0".encode_utf16().collect();
    let make = GetProcAddress(LoadLibraryW(name.as_ptr()), b"WICCreateImagingFactory_Proxy\0".as_ptr());
    let (mut f, mut s) = (std::ptr::null_mut::<Obj>(), std::ptr::null_mut::<Obj>());
    if !make.is_null() { std::mem::transmute::<*mut c_void, unsafe extern "system" fn(u32, *mut *mut Obj) -> Hr>(make)(0x237, &mut f); }
    if !f.is_null() {
        slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(f, 11)(f, &mut s);
        if !s.is_null() {
            if REAL.set((slot(s, 8), slot(s, 7), slot(s, 2))).is_ok() {
                patch_vtbl(s, 2, let_go as *const ());
                patch_vtbl(s, 7, copy_pixels as *const ());
                patch_vtbl(s, 8, initialize as *const ());
            }
            release(s);
        }
        release(f);
    }
    if REAL.get().is_none() { crate::diag::trace("pictures: no scaler found in windowscodecs, Wine's stays"); }
}
