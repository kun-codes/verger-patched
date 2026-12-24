//! Crash while a cover is drawn. Microsoft.UI.Xaml lists the surfaces of its pictures in a table (SurfaceCache) that does not hold on to
//! them: a surface that dies takes its own entry out, on the thread that lets go last. The table has no lock, for "surfaces should only be
//! released from the UI thread". A decoding thread does it all the same when its picture has left the page before its turn came. Two
//! threads then move the entries at once, one that names a dead surface can stay, and the next look-up of that cover ends the program.
//! So a last reference on another thread is not given up there but handed to the thread of the window.
use std::sync::atomic::{AtomicU32, Ordering::*};

/// Gives up one reference unless it is the last one; then says so and leaves it to the caller.
fn all_but_last(count: &AtomicU32) -> Option<u32> {
    count.fetch_update(AcqRel, Acquire, |n| (n > 1).then(|| n - 1)).ok().map(|n| n - 1)
}

#[cfg(windows)]
pub use hooked::*;
#[cfg(windows)]
mod hooked {
    use super::*;
    use std::ffi::c_void;
    use std::sync::{Mutex, OnceLock};
    type Release = unsafe extern "system" fn(*mut c_void) -> u32;
    static REAL: OnceLock<Release> = OnceLock::new();
    static WINDOW: AtomicU32 = AtomicU32::new(0);
    const SEVERAL: u32 = u32::MAX;
    static LAST: Mutex<Vec<usize>> = Mutex::new(Vec::new());
    pub const WM_LAST: u32 = 0x8000 + 0x3a8;
    #[link(name = "kernel32")]
    extern "system" { fn GetCurrentThreadId() -> u32; }

    /// Called on the thread that makes a window. With windows on more than one thread nothing says whose a surface is: then all stays as it was.
    pub fn window_made() {
        let me = unsafe { GetCurrentThreadId() };
        if WINDOW.compare_exchange(0, me, Relaxed, Relaxed).is_err_and(|t| t != me) { WINDOW.store(SEVERAL, Relaxed); }
    }

    unsafe extern "system" fn release(t: *mut c_void) -> u32 {
        let window = WINDOW.load(Relaxed);
        if !matches!(window, 0 | SEVERAL) && GetCurrentThreadId() != window {
            if let Some(left) = all_but_last(&*(t as *const AtomicU32).add(2)) { return left; }
            LAST.lock().unwrap().push(t as usize);
            crate::pointer::wake(window, WM_LAST);
            crate::diag::trace("covers: last reference of a surface on another thread, handed to the window's");
            return 1;
        }
        REAL.get().unwrap()(t)
    }

    /// On the window's thread, between two messages: never while the library is at work on its table.
    pub unsafe fn let_go() {
        let all = std::mem::take(&mut *LAST.lock().unwrap());
        for t in all { REAL.get().unwrap()(t as *mut c_void); }
    }

    /// Once, before the first cover.
    pub unsafe fn hook(xaml: *mut u8) {
        const RELEASE: usize = 0x1f5d10;
        const ENTRY: usize = 0xa71cb8 + 8;   // Release in the table of HWRgbTexture
        const CODE: [u8; 15] = [0x40, 0x53, 0x48, 0x83, 0xec, 0x20, 0x83, 0xcb, 0xff, 0xf0, 0x0f, 0xc1, 0x59, 0x08, 0x83];   // its count is at +8
        let entry = xaml.add(ENTRY) as *mut usize;
        if *entry != xaml as usize + RELEASE || std::slice::from_raw_parts(xaml.add(RELEASE), 15) != CODE { crate::diag::trace("covers: unknown Microsoft.UI.Xaml.dll build, its surfaces are let go as before"); return; }
        if REAL.set(std::mem::transmute::<usize, Release>(*entry)).is_ok() { crate::diag::patch(entry as *mut u8, &(release as usize).to_le_bytes()); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_last_reference_stays() {
        let n = AtomicU32::new(3);
        assert_eq!((all_but_last(&n), all_but_last(&n), all_but_last(&n), n.load(Relaxed)), (Some(2), Some(1), None, 1));
    }
    #[test]
    fn of_many_threads_exactly_one_keeps_it() {
        for _ in 0..2000 {
            let n = AtomicU32::new(6);
            let kept: u32 = std::thread::scope(|s| (0..6).map(|_| s.spawn(|| all_but_last(&n).is_none() as u32)).collect::<Vec<_>>().into_iter().map(|t| t.join().unwrap()).sum());
            assert_eq!((kept, n.load(Relaxed)), (1, 1));
        }
    }
}
