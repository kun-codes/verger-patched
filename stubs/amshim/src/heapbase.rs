//! Crashes while drawing, and memory of the window's side destroyed at random. marshal.dll makes pages of memory that the window and the
//! compositor share, dcompi.dll makes a heap in such a page (RtlCreateHeap with an address), and destroys the heap when it is empty; the
//! page is still read by the compositor and freed by marshal.dll later. Wine's RtlDestroyHeap frees the page as well, which Windows leaves
//! to its owner. The compositor then reads from nothing, or a new page gets the same address and is freed in place of the old one.
//! Wine frees by the address of the heap, which works only for the first address of an allocation: so give each page 64 KB of unused
//! addresses in front (a heap must begin at a multiple of that).
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

type Alloc = unsafe extern "system" fn(*mut c_void, usize, u32, u32) -> *mut c_void;
type Free = unsafe extern "system" fn(*mut c_void, usize, u32) -> i32;
static REAL: OnceLock<(Alloc, Free)> = OnceLock::new();
static PAGES: Mutex<Vec<usize>> = Mutex::new(Vec::new());
const FRONT: usize = 0x10000;
const COMMIT: u32 = 0x1000;
const RESERVE: u32 = 0x2000;
const RELEASE: u32 = 0x8000;

unsafe extern "system" fn alloc(at: *mut c_void, n: usize, how: u32, protect: u32) -> *mut c_void {
    let (real, free) = *REAL.get().unwrap();
    if !at.is_null() || how & !RESERVE != COMMIT { return real(at, n, how, protect); }
    let all = real(at, n + FRONT, RESERVE, protect);
    if all.is_null() { return all; }
    let page = real(all.byte_add(FRONT), n, COMMIT, protect);
    if page.is_null() { free(all, 0, RELEASE); } else { PAGES.lock().unwrap().push(page as usize); }
    page
}
unsafe extern "system" fn free(p: *mut c_void, n: usize, how: u32) -> i32 {
    let ours = how == RELEASE && { let mut l = PAGES.lock().unwrap(); l.iter().position(|&x| x == p as usize).map(|i| l.swap_remove(i)).is_some() };
    REAL.get().unwrap().1(if ours { p.byte_sub(FRONT) } else { p }, n, how)
}

/// Called each time a composition device is made (in the start that was traced the first one came before the first heap); works once, when
/// marshal.dll is there. Both places or none.
pub unsafe fn hook() {
    if REAL.get().is_some() { return; }
    #[link(name = "kernel32")]
    extern "system" { fn GetModuleHandleA(n: *const u8) -> *mut u8; }
    let m = GetModuleHandleA(b"marshal.dll\0".as_ptr());
    if m.is_null() { crate::diag::trace("marshal.dll is not there yet, its pages stay as they are for now"); return; }
    let at = |f| crate::artwork::import(m, "api-ms-win-core-memory-l1-1-0.dll", f);
    let (Some(a), Some(f)) = (at("VirtualAlloc"), at("VirtualFree")) else { crate::diag::trace("marshal.dll looks different, its pages stay as they are"); return; };
    if REAL.set((std::mem::transmute::<usize, Alloc>(*a), std::mem::transmute::<usize, Free>(*f))).is_err() { return; }
    crate::diag::patch(f as *mut u8, &(free as usize).to_le_bytes());
    crate::diag::patch(a as *mut u8, &(alloc as usize).to_le_bytes());
    crate::diag::trace("pages of marshal.dll are kept apart from now on");
}
