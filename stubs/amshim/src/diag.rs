use std::ffi::c_void;
use std::fmt::Write;

#[link(name = "kernel32")]
extern "system" {
    fn AddVectoredExceptionHandler(first: u32, h: unsafe extern "system" fn(*mut Ptrs) -> i32) -> *mut c_void;
    fn RtlCaptureStackBackTrace(skip: u32, n: u32, out: *mut *mut c_void, hash: *mut u32) -> u16;
    fn GetModuleHandleExW(flags: u32, addr: *const c_void, out: *mut *mut c_void) -> i32;
    fn GetModuleFileNameW(m: *mut c_void, buf: *mut u16, n: u32) -> u32;
    fn OutputDebugStringA(s: *const u8);
    fn GetTickCount64() -> u64;
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn VirtualProtect(a: *mut c_void, n: usize, prot: u32, old: *mut u32) -> i32;
    fn GetProcAddress(m: *mut c_void, name: *const u8) -> *mut c_void;
}

#[repr(C)]
pub struct Ptrs { rec: *const Rec, ctx: *mut c_void }
#[repr(C)]
struct Rec { code: u32, flags: u32, next: *const Rec, addr: *const c_void, n: u32, info: [usize; 15] }

fn slots_below(base: usize, rsp: usize) -> usize { (base.saturating_sub(rsp) / 8).min(400) }

pub fn caller(skip: u32) -> String {
    let mut f = [std::ptr::null_mut(); 1];
    unsafe { RtlCaptureStackBackTrace(skip + 1, 1, f.as_mut_ptr(), std::ptr::null_mut()) };
    let (m, rva) = module_of(f[0]);
    format!("{m}+{rva:#x}")
}

pub fn module_name(a: *const ()) -> String { let (m, rva) = module_of(a as *const c_void); format!("{m}+{rva:#x}") }

fn module_of(a: *const c_void) -> (String, usize) {
    unsafe {
        let mut m = std::ptr::null_mut();
        // for an address in the first 64 KiB, where nothing is loaded, Wine answers with the program itself
        if (a as usize) < 0x10000 || GetModuleHandleExW(4 | 2, a, &mut m) == 0 { return ("?".into(), a as usize); }
        let mut b = [0u16; 260];
        let n = GetModuleFileNameW(m, b.as_mut_ptr(), 260) as usize;
        let full = String::from_utf16_lossy(&b[..n]);
        (full.rsplit('\\').next().unwrap_or("").to_string(), a as usize - m as usize)
    }
}

// Access violation, illegal instruction, division by zero, heap corruption, stack buffer overrun, fail fast: what ends a process.
fn fatal(code: u32) -> bool { matches!(code, 0xc0000005 | 0xc000001d | 0xc0000094 | 0xc0000374 | 0xc0000409 | 0xc0000602) }

// Without AMSHIM_TRACE a fault at one address is written once, and six different ones at most in ten minutes: a fault that
// the app catches again and again must not fill the log, nor use up the records before the fault that ends the process.
fn record_allowed(now: u64, addr: usize) -> bool {
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
    const NONE: AtomicUsize = AtomicUsize::new(0);
    static SEEN: [AtomicUsize; 6] = [NONE; 6];
    static SINCE: AtomicU64 = AtomicU64::new(0);
    static N: AtomicUsize = AtomicUsize::new(0);
    if now.saturating_sub(SINCE.load(Relaxed)) >= 600_000 { SINCE.store(now, Relaxed); N.store(0, Relaxed); }
    if SEEN[..N.load(Relaxed).min(6)].iter().any(|s| s.load(Relaxed) == addr) { return false; }
    let i = N.fetch_add(1, Relaxed);
    if i >= 6 { return false; }
    SEEN[i].store(addr, Relaxed);
    true
}

// A fault inside the handler (a broken heap, for example) must not come back into it for ever.
thread_local! { static IN_HANDLER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
struct Busy;
impl Drop for Busy { fn drop(&mut self) { IN_HANDLER.with(|b| b.set(false)); } }

// With AMSHIM_TRACE every exception of the kinds below is written. Without it only the fatal ones, with the module and
// offset of the fault and the return addresses on the stack: a crash on a user's desktop then leaves its place in
// logs/last-run.log (16 and 18 December: the audio process crashed three times and nothing said where).
unsafe extern "system" fn handler(p: *mut Ptrs) -> i32 {
    let r = &*(*p).rec;
    if !fatal(r.code) && !matches!(r.code, 0xe06d7363 | 0x80000100 | 0xc06d007e | 0xc06d007f | 0xe0434e49 | 0xe0464645) { return 0; }
    if IN_HANDLER.with(|b| b.replace(true)) { return 0; }
    let _busy = Busy;
    if !tracing() && !(fatal(r.code) && record_allowed(GetTickCount64(), r.addr as usize)) { return 0; }
    let mut s = String::new();
    let mut stack: Vec<String> = Vec::new();
    let _ = write!(s, "AMSHIM exception {:08x} at {:?} ({})", r.code, r.addr, module_name(r.addr as *const ()));
    if r.code == 0xe06d7363 && r.n >= 4 && r.info[2] != 0 {
        let base = r.info[3] as *const u8;
        let ti = r.info[2] as *const i32;
        let cta = base.add(*ti.add(3) as usize) as *const i32;
        let ct = base.add(*cta.add(1) as usize) as *const i32;
        let td = base.add(*ct.add(1) as usize).add(16);
        let name = std::ffi::CStr::from_ptr(td as *const std::ffi::c_char).to_string_lossy();
        let obj = r.info[1] as *const u32;
        let w: Vec<String> = (0..8).map(|i| format!("{:08x}", *obj.add(i))).collect();
        let _ = write!(s, " type {name} obj [{}]", w.join(" "));
    }
    if (r.code & 0xfffffffe) == 0xc06d007e && r.n >= 1 {
        let dli = r.info[0] as *const usize;
        let dll = std::ffi::CStr::from_ptr(*dli.add(3) as *const std::ffi::c_char).to_string_lossy();
        let what = if *dli.add(4) as u32 != 0 {
            std::ffi::CStr::from_ptr(*dli.add(5) as *const std::ffi::c_char).to_string_lossy().into_owned()
        } else { format!("#{}", *dli.add(5) as u32) };
        let _ = write!(s, " delay-load {dll}!{what}");
    }
    if r.code == 0xe0434e49 || r.code == 0xe0464645 {
        let _ = write!(s, " params {:x?}", &r.info[..(r.n as usize).min(15)]);
    }
    if r.code == 0xc0000005 && r.n >= 2 {
        let _ = write!(s, " {} of {:#x}", match r.info[0] { 0 => "read", 1 => "write", 8 => "execute", _ => "access" }, r.info[1]);
    }
    if fatal(r.code) && !(*p).ctx.is_null() {
        let c = (*p).ctx as *const u8;
        let rsp = *(c.add(0x98) as *const *const usize);
        let rbx = *(c.add(0x90) as *const usize);
        let _ = write!(s, " rcx {:#x} rbx {rbx:#x}", *(c.add(0x80) as *const usize));
        if module_name(r.addr as *const ()).ends_with("CoreMedia.dll+0xf2f34d") { let _ = write!(s, " when_any {:x?}", peek(rbx + 0xb8, 1).first().map(|&d| peek(d.wrapping_sub(8), 5))); }
        s.push_str("; stack:");
        let (base, limit): (usize, usize);
        std::arch::asm!("mov {}, gs:[8]", "mov {}, gs:[0x10]", out(reg) base, out(reg) limit);
        let n = if (rsp as usize) >= limit && (rsp as usize) < base { slots_below(base, rsp as usize) } else { 0 };
        for i in 0..n { let (m, rva) = module_of(*rsp.add(i) as *const c_void); if m != "?" { stack.push(format!("AMSHIM   stack[{i}] {m}+{rva:#x}\n\0")); } }
    }
    s.push_str("\n\0");
    OutputDebugStringA(s.as_ptr());
    for l in &stack { OutputDebugStringA(l.as_ptr()); }
    let mut frames = [std::ptr::null_mut(); 40];
    let n = RtlCaptureStackBackTrace(0, 40, frames.as_mut_ptr(), std::ptr::null_mut());
    for f in &frames[..n as usize] {
        let (m, rva) = module_of(*f);
        OutputDebugStringA(format!("AMSHIM   {m}+{rva:#x}\n\0").as_ptr());
    }
    0
}

unsafe fn peek(a: usize, n: usize) -> Vec<usize> {
    #[link(name = "kernel32")] extern "system" { fn ReadProcessMemory(p: isize, a: usize, b: *mut usize, n: usize, r: *mut usize) -> i32; }
    let mut v = vec![0usize; n];
    let mut got = 0;
    ReadProcessMemory(-1, a, v.as_mut_ptr(), n * 8, &mut got);
    v.truncate(got / 8);
    v
}

pub fn tracing() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("AMSHIM_TRACE").is_some())
}

pub fn init() {
    unsafe { AddVectoredExceptionHandler(1, handler) };
    if std::env::var_os("AMSHIM_WATCHDOG").is_some() { std::thread::spawn(watchdog); }
}

pub static HEARTBEAT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[link(name = "kernel32")]
extern "system" {
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> *mut c_void;
    fn Thread32First(s: *mut c_void, e: *mut [u32; 7]) -> i32;
    fn Thread32Next(s: *mut c_void, e: *mut [u32; 7]) -> i32;
    fn GetCurrentProcessId() -> u32;
    fn GetCurrentThreadId() -> u32;
    fn OpenThread(access: u32, inherit: i32, tid: u32) -> *mut c_void;
    fn SuspendThread(h: *mut c_void) -> u32;
    fn ResumeThread(h: *mut c_void) -> u32;
    fn GetThreadContext(h: *mut c_void, ctx: *mut u8) -> i32;
    fn CloseHandle(h: *mut c_void) -> i32;
}
#[link(name = "ntdll")]
extern "system" { fn NtQueryInformationThread(h: *mut c_void, class: u32, out: *mut c_void, len: u32, ret: *mut u32) -> i32; }

fn watchdog() {
    use std::sync::atomic::Ordering;
    let (mut last, mut still) = (0, 0);
    loop {
        std::thread::sleep(std::time::Duration::from_secs(5));
        let now = HEARTBEAT.load(Ordering::Relaxed);
        if now == 0 || now != last { last = now; still = 0; continue; }
        still += 1;
        if still == 4 { unsafe { dump_threads() }; return; }
    }
}

#[repr(C, align(16))]
struct Ctx([u8; 1232]);

unsafe fn dump_threads() {
    let snap = CreateToolhelp32Snapshot(4, 0);
    let (me, pid) = (GetCurrentThreadId(), GetCurrentProcessId());
    let mut tids = vec![];
    let mut e = [0u32; 7];
    e[0] = 28;
    let mut ok = Thread32First(snap, &mut e);
    while ok != 0 { if e[3] == pid && e[2] != me { tids.push(e[2]); } ok = Thread32Next(snap, &mut e); }
    CloseHandle(snap);
    OutputDebugStringA(format!("AMSHIM watchdog: no frame for 20 s, {} threads\n\0", tids.len()).as_ptr());
    for tid in tids {
        let h = OpenThread(0x1f03ff, 0, tid);
        if h.is_null() { continue; }
        let mut tbi = [0usize; 6];
        NtQueryInformationThread(h, 0, tbi.as_mut_ptr() as *mut c_void, 48, std::ptr::null_mut());
        let teb = tbi[1] as *const usize;
        let mut slots: Vec<usize> = Vec::with_capacity(401);
        let mut ctx = Ctx([0; 1232]);
        *(ctx.0.as_mut_ptr().add(0x30) as *mut u32) = 0x100003;
        if !teb.is_null() && SuspendThread(h) != u32::MAX {
            if GetThreadContext(h, ctx.0.as_mut_ptr()) != 0 {
                let rsp = *(ctx.0.as_ptr().add(0x98) as *const usize);
                slots.push(*(ctx.0.as_ptr().add(0xf8) as *const usize));
                let (base, limit) = (*teb.add(1), *teb.add(2));
                if rsp >= limit && rsp < base { for i in 0..slots_below(base, rsp) { slots.push(*(rsp as *const usize).add(i)); } }
            }
            ResumeThread(h);
        }
        CloseHandle(h);
        let names: Vec<String> = slots.iter().filter(|&&a| a > 0x10000).filter_map(|&a| { let (m, rva) = module_of(a as *const c_void); (m != "?").then(|| format!("{m}+{rva:x}")) }).take(60).collect();
        for (k, c) in names.chunks(6).enumerate() { OutputDebugStringA(format!("AMSHIM watchdog {tid:04x}.{k}: {}\n\0", c.join(" ")).as_ptr()); }
    }
}

pub fn trace(s: &str) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ON.get_or_init(|| std::env::var_os("AMSHIM_TRACE").is_some()) {
        unsafe { OutputDebugStringA(format!("AMSHIM {s}\n\0").as_ptr()) };
    }
}

unsafe extern "system" fn failfast_logger(hr: i32, n: u32, stowed: *const *const u8) {
    trace(&format!("fail-fast {hr:#x}, {n} stowed error(s)"));
    for i in 0..n as usize {
        let e = *stowed.add(i);
        if e.is_null() || *(e.add(4) as *const u32) >> 8 != 0x534530 { continue; }
        let code = *(e.add(8) as *const i32);
        let form = *(e.add(12) as *const u32) & 3;
        trace(&format!("stowed #{i}: {code:#x}"));
        if form != 1 { continue; }
        let (words, stack) = (*(e.add(28) as *const u32), *(e.add(32) as *const *const *const c_void));
        for k in 0..words.min(40) as usize {
            let (m, rva) = module_of(*stack.add(k));
            trace(&format!("  {m}+{rva:#x}"));
        }
    }
    RaiseFailFastException(std::ptr::null(), std::ptr::null(), 0);
}

#[no_mangle]
pub unsafe extern "system" fn RaiseFailFastException(rec: *const c_void, ctx: *const c_void, flags: u32) {
    if std::env::var_os("AMSHIM_TRACE").is_some() {
        if !rec.is_null() { let mut p = Ptrs { rec: rec as *const Rec, ctx: std::ptr::null_mut() }; handler(&mut p); }
        else { trace("RaiseFailFastException (no record)"); handler_stack(); }
    }
    #[link(name = "ntdll")]
    extern "system" { fn LdrGetProcedureAddress(m: *mut c_void, name: *const AnsiString, ord: u32, out: *mut *mut c_void) -> i32; }
    #[repr(C)]
    struct AnsiString { len: u16, max: u16, buf: *const u8 }
    let name: Vec<u16> = "kernelbase.dll\0".encode_utf16().collect();
    let f = b"RaiseFailFastException";
    let mut real = std::ptr::null_mut();
    LdrGetProcedureAddress(LoadLibraryW(name.as_ptr()), &AnsiString { len: f.len() as u16, max: f.len() as u16, buf: f.as_ptr() }, 0, &mut real);
    if !real.is_null() { std::mem::transmute::<_, unsafe extern "system" fn(*const c_void, *const c_void, u32)>(real)(rec, ctx, flags); }
}
unsafe fn handler_stack() {
    let mut frames = [std::ptr::null_mut(); 40];
    let n = RtlCaptureStackBackTrace(0, 40, frames.as_mut_ptr(), std::ptr::null_mut());
    for f in &frames[..n as usize] { let (m, rva) = module_of(*f); trace(&format!("  {m}+{rva:#x}")); }
}

pub unsafe fn jump(f: *mut u8, to: *const ()) {
    let mut code = [0x48u8, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xe0];
    code[2..10].copy_from_slice(&(to as u64).to_le_bytes());
    patch(f, &code);
}
pub unsafe fn patch(f: *mut u8, code: &[u8]) {
    let mut old = 0;
    if VirtualProtect(f as _, code.len(), 0x40, &mut old) != 0 {
        std::ptr::copy_nonoverlapping(code.as_ptr(), f, code.len());
        VirtualProtect(f as _, code.len(), old, &mut old);
    }
}

unsafe fn hook_failfast() {
    let name: Vec<u16> = "combase.dll\0".encode_utf16().collect();
    let f = GetProcAddress(LoadLibraryW(name.as_ptr()), b"RoFailFastWithErrorContextInternal2\0".as_ptr()) as *mut u8;
    if !f.is_null() { jump(f, failfast_logger as *const ()); }
    let f = GetProcAddress(LoadLibraryW(name.as_ptr()), b"RoOriginateErrorW\0".as_ptr()) as *mut u8;
    if !f.is_null() { jump(f, originate_error as *const ()); }
}
unsafe extern "system" fn originate_error(hr: i32, len: u32, msg: *const u16) -> i32 {
    let n = if msg.is_null() { 0 } else if len == 0 { (0..).take_while(|&i| *msg.add(i) != 0).count() } else { len as usize };
    let text = if msg.is_null() { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(msg, n)) };
    trace(&format!("RoOriginateError {hr:#x}: {text}"));
    1
}

unsafe extern "system" fn render_failure(hr: i32) {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if hr < 0 && N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 5 { trace(&format!("dwmcore frame failed {hr:#x}")); }
}

unsafe extern "system" fn check_hr(_flags: u32, _table: *const i32, _n: u32, hr: i32, line: u32, _ctx: *mut c_void) {
    let mut f = [std::ptr::null_mut(); 2];
    RtlCaptureStackBackTrace(1, 2, f.as_mut_ptr(), std::ptr::null_mut());
    static SEEN: std::sync::Mutex<Vec<(i32, usize)>> = std::sync::Mutex::new(Vec::new());
    { let mut seen = SEEN.lock().unwrap(); if seen.contains(&(hr, f[0] as usize)) || seen.len() > 400 { return; } seen.push((hr, f[0] as usize)); }
    let (m, rva) = module_of(f[0]);
    let (m2, rva2) = module_of(f[1]);
    trace(&format!("dwmcore hr {hr:#x} line {line} at {m}+{rva:#x} <- {m2}+{rva2:#x}"));
}

pub fn hook_dwmcore() {
    if std::env::var_os("AMSHIM_TRACE").is_none() { return; }
    let name: Vec<u16> = "dwmcorei.dll\0".encode_utf16().collect();
    unsafe {
        let m = LoadLibraryW(name.as_ptr()) as *mut u8;
        if !m.is_null() {
            jump(m.add(0x1b1fc), render_failure as *const ());
            jump(m.add(0x13f67c), check_hr as *const ());
        }
    }
}

pub fn late_init() {
    if std::env::var_os("AMSHIM_TRACE").is_some() { unsafe { hook_failfast() } }
}
