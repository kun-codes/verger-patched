use crate::com::*;
use crate::http::{c_addref, c_qi, c_release, d, fvt, hs, make, nyi, ours, static_factory, vt, Factory};
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

const fn g(a: u32, b: u16, c: u16, d: [u8; 8]) -> Guid { Guid(a, b, c, d) }
const IID_CLOSABLE: Guid = g(0x30d5a829, 0x7fa4, 0x4026, [0x83, 0xbb, 0xd7, 0x5b, 0xae, 0x4e, 0xa9, 0x9e]);
const IID_CHANNEL: Guid = g(0xe9a50343, 0x11d7, 0x4f01, [0xb5, 0xca, 0xcf, 0x49, 0x52, 0x78, 0xc0, 0xa8]);
const IID_CHANNEL2: Guid = g(0x9f4c3cf3, 0x0bac, 0x45a5, [0x9e, 0x33, 0xba, 0xf3, 0xf3, 0xa2, 0x46, 0xa5]);
const IID_TARGET: Guid = g(0x65f16c35, 0xe388, 0x4e26, [0xb1, 0x7a, 0xf5, 0x1c, 0xd3, 0xa8, 0x39, 0x16]);
const IID_CHANNEL_FACTORY: Guid = g(0x4edc5b9c, 0xaf80, 0x4a9b, [0xb0, 0xdc, 0x39, 0x8f, 0x9a, 0xe5, 0x20, 0x7b]);
const IID_CHANNEL_FACTORY2: Guid = g(0x4c6ef5dd, 0x3b27, 0x4dc9, [0x99, 0xf0, 0x29, 0x9c, 0x6e, 0x46, 0x03, 0xa1]);
const IID_FIELDS: Guid = g(0xd7f6b7af, 0x762d, 0x4579, [0x83, 0xbd, 0x52, 0xc2, 0x3b, 0xc3, 0x33, 0xbc]);
const IID_OPTIONS: Guid = g(0xc3e847ff, 0x0ebb, 0x4a53, [0x8c, 0x54, 0xde, 0xc2, 0x49, 0x26, 0xcb, 0x2c]);
const IID_OPTIONS_FACTORY: Guid = g(0xa93151da, 0x7faf, 0x4191, [0x87, 0x55, 0x5e, 0x86, 0xdc, 0x65, 0xd8, 0x96]);
const IID_SESSION: Guid = g(0x6221f306, 0x9380, 0x4ad7, [0xba, 0xf5, 0x41, 0xea, 0x93, 0x10, 0xd7, 0x68]);
const IID_SESSION_FACTORY: Guid = g(0x4e937ee5, 0x58fd, 0x45e0, [0x8c, 0x2f, 0xa1, 0x32, 0xef, 0xf9, 0x5c, 0x1e]);
const IID_FILE_SESSION: Guid = g(0x24c74216, 0xfed2, 0x404c, [0x89, 0x5f, 0x1f, 0x96, 0x99, 0xcb, 0x02, 0xf7]);
const IID_FILE_SESSION_FACTORY: Guid = g(0xeea08dce, 0x8447, 0x4daa, [0x91, 0x33, 0x12, 0xeb, 0x46, 0xf6, 0x97, 0xd4]);

const T_CHANNEL: u32 = 22;
const T_FIELDS: u32 = 23;
const T_OPTIONS: u32 = 24;
const T_SESSION: u32 = 25;

fn line(chan: &str, level: i32, event: &str, fields: &[String]) -> String {
    let lv = ["verbose", "info", "warning", "error", "critical"].get(level as usize).copied().unwrap_or("?");
    let mut s = format!("log {chan} {lv}: {event}");
    for f in fields { s.push(' '); s.push_str(f); }
    s
}

unsafe extern "system" fn ok(_: *mut Obj) -> Hr { S_OK }
unsafe extern "system" fn add_event(_: *mut Obj, _h: *mut Obj, token: *mut i64) -> Hr { *token = 1; S_OK }

/// The app's audio process logs the format of the stream it decodes. The line goes to stubs/mpris.py, which shows it.
fn playing_format(event: &str) {
    static OUT: OnceLock<Option<std::net::UdpSocket>> = OnceLock::new();
    if !event.contains("mediaFormatinfo") { return; }
    let out = OUT.get_or_init(|| {
        let port: u16 = std::env::var("AMSHIM_MPRIS").ok()?.parse().ok()?;
        let s = std::net::UdpSocket::bind("127.0.0.1:0").ok()?;
        s.connect(("127.0.0.1", port)).ok()?;
        Some(s)
    });
    if let Some(s) = out { let _ = s.send(format!("format\n{event}").as_bytes()); }
}

struct Channel { name: String }
static CHANNEL_IIDS: [(Guid, usize); 4] = [(IID_CHANNEL, 0), (IID_CLOSABLE, 1), (IID_CHANNEL2, 2), (IID_TARGET, 3)];
unsafe fn new_channel(name: *mut c_void) -> *mut Obj {
    make(T_CHANNEL, &[CHANNEL_VT.0.as_ptr(), CLOSE_VT.0.as_ptr(), CHANNEL2_VT.0.as_ptr(), TARGET_VT.0.as_ptr()], &CHANNEL_IIDS, Channel { name: hstring_to_string(name) })
}
fn emit<const K: usize>(o: *mut Obj, level: i32, event: &str, fields: *mut Obj) {
    playing_format(event);
    unsafe {
        let f = ours::<Fields>(fields, T_FIELDS).map(|f| f.0.lock().unwrap().clone()).unwrap_or_default();
        crate::diag::trace(&line(&d::<Channel, K>(o).name, level, event, &f));
        if event.starts_with("Assertion failure") { for k in 2..16 { crate::diag::trace(&format!("log   at {}", crate::diag::caller(k))); } }
    }
}
unsafe extern "system" fn ch_name(o: *mut Obj, out: *mut *mut c_void) -> Hr { *out = hs(&d::<Channel, 0>(o).name); S_OK }
unsafe extern "system" fn ch_enabled(_: *mut Obj, out: *mut u8) -> Hr { *out = 1; S_OK }
unsafe extern "system" fn ch_level(_: *mut Obj, out: *mut i32) -> Hr { *out = 0; S_OK }
unsafe extern "system" fn ch_msg(o: *mut Obj, m: *mut c_void) -> Hr { emit::<0>(o, 0, &hstring_to_string(m), std::ptr::null_mut()); S_OK }
unsafe extern "system" fn ch_msg_level(o: *mut Obj, m: *mut c_void, level: i32) -> Hr { emit::<0>(o, level, &hstring_to_string(m), std::ptr::null_mut()); S_OK }
unsafe extern "system" fn ch_pair(o: *mut Obj, m: *mut c_void, v: i32) -> Hr { emit::<0>(o, 0, &format!("{}={v}", hstring_to_string(m)), std::ptr::null_mut()); S_OK }
unsafe extern "system" fn ch_pair_level(o: *mut Obj, m: *mut c_void, v: i32, level: i32) -> Hr { emit::<0>(o, level, &format!("{}={v}", hstring_to_string(m)), std::ptr::null_mut()); S_OK }
static CHANNEL_VT: Vtbl<15> = vt!(15, Channel, 0; ch_name, ch_enabled, ch_level, ch_msg, ch_msg_level, ch_pair, ch_pair_level, add_event, ok);
static CLOSE_VT: Vtbl<7> = vt!(7, Channel, 1; ok);
unsafe extern "system" fn ch_id(_: *mut Obj, out: *mut Guid) -> Hr { *out = Guid(0, 0, 0, [0; 8]); S_OK }
static CHANNEL2_VT: Vtbl<7> = vt!(7, Channel, 2; ch_id);
unsafe extern "system" fn t_enabled(_: *mut Obj, out: *mut u8) -> Hr { *out = 1; S_OK }
unsafe extern "system" fn t_enabled_level(_: *mut Obj, _l: i32, out: *mut u8) -> Hr { *out = 1; S_OK }
unsafe extern "system" fn t_enabled_kw(_: *mut Obj, _l: i32, _kw: i64, out: *mut u8) -> Hr { *out = 1; S_OK }
unsafe extern "system" fn t_event(o: *mut Obj, name: *mut c_void) -> Hr { emit::<3>(o, 0, &hstring_to_string(name), std::ptr::null_mut()); S_OK }
unsafe extern "system" fn t_event_fields(o: *mut Obj, name: *mut c_void, f: *mut Obj) -> Hr { emit::<3>(o, 0, &hstring_to_string(name), f); S_OK }
unsafe extern "system" fn t_event_level(o: *mut Obj, name: *mut c_void, f: *mut Obj, level: i32) -> Hr { emit::<3>(o, level, &hstring_to_string(name), f); S_OK }
static TARGET_VT: Vtbl<17> = vt!(17, Channel, 3; t_enabled, t_enabled_level, t_enabled_kw, t_event, t_event_fields, t_event_level, t_event_level,
    nyi::<2213>, nyi::<2214>, nyi::<2215>, nyi::<2216>);

struct Fields(Mutex<Vec<String>>);
unsafe fn push(o: *mut Obj, name: *mut c_void, v: String) -> Hr { d::<Fields, 0>(o).0.lock().unwrap().push(format!("{}={v}", hstring_to_string(name))); S_OK }
unsafe extern "system" fn f_clear(o: *mut Obj) -> Hr { d::<Fields, 0>(o).0.lock().unwrap().clear(); S_OK }
unsafe extern "system" fn f_empty(o: *mut Obj, n: *mut c_void) -> Hr { d::<Fields, 0>(o).0.lock().unwrap().push(hstring_to_string(n)); S_OK }
unsafe extern "system" fn f_u8(o: *mut Obj, n: *mut c_void, v: u8) -> Hr { push(o, n, v.to_string()) }
unsafe extern "system" fn f_i16(o: *mut Obj, n: *mut c_void, v: i16) -> Hr { push(o, n, v.to_string()) }
unsafe extern "system" fn f_u16(o: *mut Obj, n: *mut c_void, v: u16) -> Hr { push(o, n, v.to_string()) }
unsafe extern "system" fn f_i32(o: *mut Obj, n: *mut c_void, v: i32) -> Hr { push(o, n, v.to_string()) }
unsafe extern "system" fn f_u32(o: *mut Obj, n: *mut c_void, v: u32) -> Hr { push(o, n, v.to_string()) }
unsafe extern "system" fn f_i64(o: *mut Obj, n: *mut c_void, v: i64) -> Hr { push(o, n, v.to_string()) }
unsafe extern "system" fn f_u64(o: *mut Obj, n: *mut c_void, v: u64) -> Hr { push(o, n, v.to_string()) }
unsafe extern "system" fn f_f64(o: *mut Obj, n: *mut c_void, v: f64) -> Hr { push(o, n, v.to_string()) }
unsafe extern "system" fn f_char(o: *mut Obj, n: *mut c_void, v: u16) -> Hr { push(o, n, String::from_utf16_lossy(&[v])) }
unsafe extern "system" fn f_bool(o: *mut Obj, n: *mut c_void, v: u8) -> Hr { push(o, n, (v != 0).to_string()) }
unsafe extern "system" fn f_str(o: *mut Obj, n: *mut c_void, v: *mut c_void) -> Hr { push(o, n, format!("{:?}", hstring_to_string(v))) }
unsafe extern "system" fn f_guid(o: *mut Obj, n: *mut c_void, v: *const Guid) -> Hr { let g = *v; push(o, n, format!("{:08x}-{:04x}-{:04x}-{:02x?}", g.0, g.1, g.2, g.3)) }
static FIELDS_IIDS: [(Guid, usize); 1] = [(IID_FIELDS, 0)];
static FIELDS_VT: Vtbl<121> = {
    let mut a = [ok as *const (); 121];
    let base = vt!(7, Fields, 0; f_clear).0;
    let mut i = 0;
    while i < 7 { a[i] = base[i]; i += 1; }
    let adds: [(usize, *const ()); 13] = [(10, f_empty as *const ()), (13, f_u8 as *const ()), (19, f_i16 as *const ()), (25, f_u16 as *const ()),
        (31, f_i32 as *const ()), (37, f_u32 as *const ()), (43, f_i64 as *const ()), (49, f_u64 as *const ()), (61, f_f64 as *const ()),
        (67, f_char as *const ()), (73, f_bool as *const ()), (79, f_str as *const ()), (85, f_guid as *const ())];
    let mut k = 0;
    while k < adds.len() { let (s, f) = adds[k]; a[s] = f; a[s + 1] = f; a[s + 2] = f; k += 1; }
    Vtbl(a)
};
unsafe fn new_fields() -> *mut Obj { make(T_FIELDS, &[FIELDS_VT.0.as_ptr()], &FIELDS_IIDS, Fields(Mutex::new(Vec::new()))) }

struct Options(Mutex<Guid>);
static OPTIONS_IIDS: [(Guid, usize); 1] = [(IID_OPTIONS, 0)];
unsafe extern "system" fn o_get(o: *mut Obj, out: *mut Guid) -> Hr { *out = *d::<Options, 0>(o).0.lock().unwrap(); S_OK }
unsafe extern "system" fn o_put(o: *mut Obj, v: *const Guid) -> Hr { *d::<Options, 0>(o).0.lock().unwrap() = *v; S_OK }
static OPTIONS_VT: Vtbl<8> = vt!(8, Options, 0; o_get, o_put);
unsafe fn new_options(g: Guid) -> *mut Obj { make(T_OPTIONS, &[OPTIONS_VT.0.as_ptr()], &OPTIONS_IIDS, Options(Mutex::new(g))) }

struct Session { name: String }
static SESSION_IIDS: [(Guid, usize); 2] = [(IID_SESSION, 0), (IID_CLOSABLE, 1)];
static FILE_SESSION_IIDS: [(Guid, usize); 2] = [(IID_FILE_SESSION, 0), (IID_CLOSABLE, 1)];
unsafe extern "system" fn s_name(o: *mut Obj, out: *mut *mut c_void) -> Hr { *out = hs(&d::<Session, 0>(o).name); S_OK }
static SESSION_VT: Vtbl<11> = vt!(11, Session, 0; s_name, nyi::<2207>, ok, ok, ok);
static FILE_SESSION_VT: Vtbl<13> = vt!(13, Session, 0; s_name, ok, ok, ok, nyi::<2210>, add_event, ok);
static SESSION_CLOSE_VT: Vtbl<7> = vt!(7, Session, 1; ok);
unsafe fn new_session(file: bool, name: *mut c_void) -> *mut Obj {
    let (vt, iids) = if file { (FILE_SESSION_VT.0.as_ptr(), &FILE_SESSION_IIDS) } else { (SESSION_VT.0.as_ptr(), &SESSION_IIDS) };
    make(T_SESSION, &[vt, SESSION_CLOSE_VT.0.as_ptr()], iids, Session { name: hstring_to_string(name) })
}

unsafe extern "system" fn act_none(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = std::ptr::null_mut(); E_NOTIMPL }
unsafe extern "system" fn act_fields(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = new_fields(); S_OK }
unsafe extern "system" fn act_options(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = new_options(Guid(0, 0, 0, [0; 8])); S_OK }
unsafe extern "system" fn options_create(_: *mut Obj, g: *const Guid, out: *mut *mut Obj) -> Hr { *out = new_options(*g); S_OK }
unsafe extern "system" fn channel_create(_: *mut Obj, name: *mut c_void, out: *mut *mut Obj) -> Hr { *out = new_channel(name); S_OK }
unsafe extern "system" fn channel_create_opt(_: *mut Obj, name: *mut c_void, _opt: *mut Obj, out: *mut *mut Obj) -> Hr { *out = new_channel(name); S_OK }
unsafe extern "system" fn channel_create_id(_: *mut Obj, name: *mut c_void, _opt: *mut Obj, _id: *const Guid, out: *mut *mut Obj) -> Hr { *out = new_channel(name); S_OK }
unsafe extern "system" fn session_create(_: *mut Obj, name: *mut c_void, out: *mut *mut Obj) -> Hr { *out = new_session(false, name); S_OK }
unsafe extern "system" fn file_session_create(_: *mut Obj, name: *mut c_void, out: *mut *mut Obj) -> Hr { *out = new_session(true, name); S_OK }
static NONE_F0: Vtbl<7> = fvt!(7, 0; act_none);
static FIELDS_F0: Vtbl<7> = fvt!(7, 0; act_fields);
static OPTIONS_F0: Vtbl<7> = fvt!(7, 0; act_options);
static OPTIONS_F1: Vtbl<7> = fvt!(7, 1; options_create);
static CHANNEL_F1: Vtbl<7> = fvt!(7, 1; channel_create);
static CHANNEL_F2: Vtbl<8> = fvt!(8, 2; channel_create_opt, channel_create_id);
static SESSION_F1: Vtbl<7> = fvt!(7, 1; session_create);
static FILE_SESSION_F1: Vtbl<7> = fvt!(7, 1; file_session_create);

pub unsafe fn factory(class: &str) -> *mut Obj {
    static ACT: [(Guid, usize); 1] = [(IID_IACTIVATIONFACTORY, 0)];
    static CH: [(Guid, usize); 3] = [(IID_IACTIVATIONFACTORY, 0), (IID_CHANNEL_FACTORY, 1), (IID_CHANNEL_FACTORY2, 2)];
    static OP: [(Guid, usize); 2] = [(IID_IACTIVATIONFACTORY, 0), (IID_OPTIONS_FACTORY, 1)];
    static SE: [(Guid, usize); 2] = [(IID_IACTIVATIONFACTORY, 0), (IID_SESSION_FACTORY, 1)];
    static FS: [(Guid, usize); 2] = [(IID_IACTIVATIONFACTORY, 0), (IID_FILE_SESSION_FACTORY, 1)];
    static C: [OnceLock<usize>; 5] = [OnceLock::new(), OnceLock::new(), OnceLock::new(), OnceLock::new(), OnceLock::new()];
    match class {
        "Windows.Foundation.Diagnostics.LoggingChannel" => static_factory(&C[0], &[NONE_F0.0.as_ptr(), CHANNEL_F1.0.as_ptr(), CHANNEL_F2.0.as_ptr()], &CH),
        "Windows.Foundation.Diagnostics.LoggingFields" => static_factory(&C[1], &[FIELDS_F0.0.as_ptr()], &ACT),
        "Windows.Foundation.Diagnostics.LoggingChannelOptions" => static_factory(&C[2], &[OPTIONS_F0.0.as_ptr(), OPTIONS_F1.0.as_ptr()], &OP),
        "Windows.Foundation.Diagnostics.LoggingSession" => static_factory(&C[3], &[NONE_F0.0.as_ptr(), SESSION_F1.0.as_ptr()], &SE),
        "Windows.Foundation.Diagnostics.FileLoggingSession" => static_factory(&C[4], &[NONE_F0.0.as_ptr(), FILE_SESSION_F1.0.as_ptr()], &FS),
        _ => std::ptr::null_mut(),
    }
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn line_format() {
        assert_eq!(super::line("AMP", 2, "Play", &["id=1".into(), "url=\"x\"".into()]), "log AMP warning: Play id=1 url=\"x\"");
        assert_eq!(super::line("c", 9, "e", &[]), "log c ?: e");
    }
}
