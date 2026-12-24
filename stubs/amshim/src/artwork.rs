//! Sharper covers. The app asks for a cover in the size it has in the narrowest layout (250 units, 375 pixels at 150 %) and stretches it
//! to the column: 347 units, 520 pixels, on a window as wide as a large screen. Apple's picture server makes any size that the address
//! names, so covers are fetched, and kept, half as big again. Small ones (rows of a list, the player) are drawn as they come and stay as they are.
//! The app's pictures are loaded by Microsoft.UI.Xaml through urlmon, whose one call of wininet's HttpOpenRequestW is caught here.
use std::ffi::c_void;
use std::sync::OnceLock;

type Open = unsafe extern "system" fn(*mut c_void, *const u16, *const u16, *const u16, *const u16, *const *const u16, u32, usize) -> *mut c_void;
static REAL: OnceLock<usize> = OnceLock::new();
unsafe extern "system" fn open(c: *mut c_void, verb: *const u16, path: *const u16, ver: *const u16, referrer: *const u16, accept: *const *const u16, flags: u32, ctx: usize) -> *mut c_void {
    let real: Open = std::mem::transmute(*REAL.get().unwrap());
    let new = (!path.is_null()).then(|| std::slice::from_raw_parts(path, (0..).take_while(|&i| *path.add(i) != 0).count()))
        .and_then(|p| crate::geom::bigger_cover(&String::from_utf16(p).ok()?, crate::screen::dpi()));
    let new: Option<Vec<u16>> = new.map(|s| s.encode_utf16().chain([0]).collect());
    real(c, verb, new.as_ref().map_or(path, |n| n.as_ptr()), ver, referrer, accept, flags, ctx)
}

#[link(name = "kernel32")]
extern "system" { fn GetModuleHandleA(n: *const u8) -> *mut u8; }

/// Once, when Microsoft.UI.Xaml (and with it urlmon) is there.
pub unsafe fn hook() {
    let m = GetModuleHandleA(b"urlmon.dll\0".as_ptr());
    if m.is_null() || REAL.get().is_some() { return; }
    match import(m, "wininet.dll", "HttpOpenRequestW") {
        Some(slot) if REAL.set(*slot).is_ok() => crate::diag::patch(slot as *mut u8, &(open as usize).to_le_bytes()),
        _ => crate::diag::trace("covers: urlmon looks different, they stay as the app asks for them"),
    }
}

type SetWidth = unsafe extern "system" fn(*mut c_void, i32) -> i32;
static WIDTH: OnceLock<SetWidth> = OnceLock::new();
unsafe extern "system" fn set_width(o: *mut c_void, w: i32) -> i32 {
    WIDTH.get().unwrap()(o, u32::try_from(w).ok().and_then(|v| crate::geom::bigger(v, crate::screen::dpi())).map_or(w, |v| v as i32))
}

/// The app also has Microsoft.UI.Xaml keep a cover in that small size, however large the file is (BitmapImage.DecodePixelWidth). Called
/// once, before the first cover.
pub unsafe fn hook_width(xaml: *mut u8) {
    const ENTRY: usize = 0xae35b8 + 8 * 11;   // put_DecodePixelWidth in the table of IBitmapImage
    let entry = xaml.add(ENTRY) as *mut usize;
    if *entry != xaml as usize + 0x5d55a0 { crate::diag::trace("covers: unknown Microsoft.UI.Xaml.dll build, they are kept as small as the app wants"); return; }
    if WIDTH.set(std::mem::transmute::<usize, SetWidth>(*entry)).is_ok() { crate::diag::patch(entry as *mut u8, &(set_width as usize).to_le_bytes()); }
}

/// Where the loaded module `m` keeps the address of a function that it imports by name.
pub unsafe fn import(m: *mut u8, dll: &str, name: &str) -> Option<*mut usize> {
    let u32_at = |rva: usize| (m.add(rva) as *const u32).read_unaligned() as usize;
    let is = |rva: usize, s: &str| s.bytes().chain([0]).enumerate().all(|(i, c)| (*m.add(rva + i)).eq_ignore_ascii_case(&c));
    let mut d = u32_at(u32_at(0x3c) + 0x90);   // the import directory of a 64-bit module
    if d == 0 { return None; }
    while u32_at(d + 12) != 0 {
        if is(u32_at(d + 12), dll) {
            let (names, slots) = (u32_at(d), u32_at(d + 16));
            for i in 0.. {
                let n = (m.add(names + 8 * i) as *const u64).read_unaligned();
                if names == 0 || n == 0 { return None; }
                if n >> 63 == 0 && is(n as usize + 2, name) { return Some(m.add(slots + 8 * i) as *mut usize); }
            }
        }
        d += 20;
    }
    None
}
