use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(n: *const u16) -> *mut c_void;
    fn GetProcAddress(m: *mut c_void, n: *const u8) -> *mut c_void;
    fn GetModuleFileNameW(m: *mut c_void, buf: *mut u16, n: u32) -> u32;
    fn LoadLibraryExW(p: *const u16, f: *mut c_void, flags: u32) -> *mut c_void;
    fn GetUserDefaultLocaleName(buf: *mut u16, n: i32) -> i32;
    fn VirtualQuery(a: *const c_void, info: *mut [usize; 6], n: usize) -> usize;
}

type FindEx = unsafe extern "system" fn(*mut c_void, *const u16, *const u16, u16) -> *mut c_void;
type Load = unsafe extern "system" fn(*mut c_void, *mut c_void) -> *mut c_void;

// Wine loads a menu while it holds its window lock, and LoadMenuW comes through here. Asking for a module handle takes the loader lock,
// and a thread that ends holds that one while it waits for the window lock: the app hung for good. So the addresses are looked up once,
// when the DLL is loaded. (Only a resource that its module lacks still leads to the loader: satellite() looks for a MUI file, once per module.)
static FIND: AtomicUsize = AtomicUsize::new(0);
static LOAD: AtomicUsize = AtomicUsize::new(0);

pub fn init() {
    let kb: Vec<u16> = "kernelbase.dll\0".encode_utf16().collect();
    unsafe {
        let m = GetModuleHandleW(kb.as_ptr());
        FIND.store(GetProcAddress(m, b"FindResourceExW\0".as_ptr()) as usize, Ordering::Release);
        LOAD.store(GetProcAddress(m, b"LoadResource\0".as_ptr()) as usize, Ordering::Release);
    }
}

unsafe fn real<F: Copy>(f: &AtomicUsize) -> F {
    if f.load(Ordering::Acquire) == 0 { init(); }
    std::mem::transmute_copy(&f.load(Ordering::Acquire))
}

static SATELLITES: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());

unsafe fn satellite(m: *mut c_void) -> *mut c_void {
    if let Some(&(_, s)) = SATELLITES.lock().unwrap().iter().find(|e| e.0 == m as usize) { return s as *mut c_void; }
    let find: FindEx = real(&FIND);
    let mui: Vec<u16> = "MUI\0".encode_utf16().collect();
    let mut s = std::ptr::null_mut();
    if !find(m, mui.as_ptr(), 1 as *const u16, 0).is_null() {
        let mut buf = [0u16; 520];
        let n = GetModuleFileNameW(m, buf.as_mut_ptr(), 520) as usize;
        let mut lb = [0u16; 85];
        let ln = GetUserDefaultLocaleName(lb.as_mut_ptr(), 85).max(1) as usize - 1;
        let module = String::from_utf16_lossy(&buf[..n]);
        for p in crate::uri::mui_candidates(&module, &String::from_utf16_lossy(&lb[..ln])) {
            let w: Vec<u16> = p.encode_utf16().chain([0]).collect();
            s = LoadLibraryExW(w.as_ptr(), std::ptr::null_mut(), 0x2 | 0x20);
            if !s.is_null() { crate::diag::trace(&format!("MUI satellite {p}")); break; }
        }
    }
    SATELLITES.lock().unwrap().push((m as usize, s as usize));
    s
}

#[export_name = "FindResourceExW"]
pub unsafe extern "system" fn find_resource_ex(m: *mut c_void, ty: *const u16, name: *const u16, lang: u16) -> *mut c_void {
    let find: FindEx = real(&FIND);
    let r = find(m, ty, name, lang);
    if !r.is_null() || m.is_null() { return r; }
    let s = satellite(m);
    if s.is_null() { return r; }
    let r = find(s, ty, name, lang);
    if r.is_null() && lang != 0 { find(s, ty, name, 0) } else { r }
}

#[export_name = "FindResourceW"]
pub unsafe extern "system" fn find_resource(m: *mut c_void, name: *const u16, ty: *const u16) -> *mut c_void { find_resource_ex(m, ty, name, 0) }

#[export_name = "LoadResource"]
pub unsafe extern "system" fn load_resource(m: *mut c_void, h: *mut c_void) -> *mut c_void {
    let load: Load = real(&LOAD);
    if !h.is_null() {
        let mut info = [0usize; 6];
        if VirtualQuery(h, &mut info, std::mem::size_of_val(&info)) != 0 {
            let owner = SATELLITES.lock().unwrap().iter().map(|e| e.1).find(|&s| s != 0 && s & !3 == info[1]);
            if let Some(s) = owner { return load(s as *mut c_void, h); }
        }
    }
    load(m, h)
}
