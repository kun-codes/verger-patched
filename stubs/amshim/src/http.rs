use crate::com::*;
use crate::httpcore as hc;
use std::ffi::c_void;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

const fn g(a: u32, b: u16, c: u16, d: [u8; 8]) -> Guid { Guid(a, b, c, d) }
const IID_AGILE: Guid = g(0x94ea2b94, 0xe9cc, 0x49e0, [0xc0, 0xff, 0xee, 0x64, 0xca, 0x8f, 0x5b, 0x90]);
const IID_SELF: Guid = g(0xa3e5c1f0, 0x7d2b, 0x4c55, [0x9e, 0x61, 0x0b, 0x7f, 0x3d, 0x1a, 0x2c, 0x44]);
const IID_CLOSABLE: Guid = g(0x30d5a829, 0x7fa4, 0x4026, [0x83, 0xbb, 0xd7, 0x5b, 0xae, 0x4e, 0xa9, 0x9e]);
const IID_STRINGABLE: Guid = g(0x96369f54, 0x8eb6, 0x48f0, [0xab, 0xce, 0xc1, 0xb2, 0x11, 0xe6, 0x27, 0xc3]);
const IID_ASYNC_INFO: Guid = g(0x00000036, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
const IID_CLIENT: Guid = g(0x7fda1151, 0x3574, 0x4880, [0xa8, 0xba, 0xe6, 0xb1, 0xe0, 0x06, 0x1f, 0x3d]);
const IID_CLIENT2: Guid = g(0xcdd83348, 0xe8b7, 0x4cec, [0xb1, 0xb0, 0xdc, 0x45, 0x5f, 0xe7, 0x2c, 0x92]);
const IID_CLIENT_FACTORY: Guid = g(0xc30c4eca, 0xe3fa, 0x4f99, [0xaf, 0xb4, 0x63, 0xcc, 0x65, 0x00, 0x94, 0x62]);
const IID_FILTER: Guid = g(0xa4cb6dd5, 0x0902, 0x439e, [0xbf, 0xd7, 0xe1, 0x25, 0x52, 0xb1, 0x65, 0xce]);
const IID_BPF: Guid = g(0x71c89b09, 0xe131, 0x4b54, [0xa5, 0x3c, 0xeb, 0x43, 0xff, 0x37, 0xe9, 0xbb]);
const IID_BPF2: Guid = g(0x2ec30013, 0x9427, 0x4900, [0xa0, 0x17, 0xfa, 0x7d, 0xa3, 0xb5, 0xc9, 0xae]);
const IID_BPF3: Guid = g(0xd43f4d4c, 0xbd42, 0x43ae, [0x87, 0x17, 0xad, 0x2c, 0x8f, 0x4b, 0x29, 0x37]);
const IID_BPF4: Guid = g(0x9fe36ccf, 0x2983, 0x4893, [0x94, 0x1f, 0xeb, 0x51, 0x8c, 0xa8, 0xce, 0xf9]);
const IID_BPF_STATICS: Guid = g(0x6d4dee0c, 0xe908, 0x494e, [0xb5, 0xa3, 0x12, 0x63, 0xc9, 0xb8, 0x24, 0x2a]);
const IID_CACHE_CONTROL: Guid = g(0xc77e1cb4, 0x3cea, 0x4eb5, [0xac, 0x85, 0x04, 0xe1, 0x86, 0xe6, 0x3a, 0xb7]);
const IID_REQUEST: Guid = g(0xf5762b3c, 0x74d4, 0x4811, [0xb5, 0xdc, 0x9f, 0x8b, 0x4e, 0x2f, 0x9a, 0xbf]);
const IID_REQUEST_FACTORY: Guid = g(0x5bac994e, 0x3886, 0x412e, [0xae, 0xc3, 0x52, 0xec, 0x7f, 0x25, 0x61, 0x6f]);
const IID_RESPONSE: Guid = g(0xfee200fb, 0x8664, 0x44e0, [0x95, 0xd9, 0x42, 0x69, 0x61, 0x99, 0xbf, 0xfc]);
const IID_RESPONSE_FACTORY: Guid = g(0x52a8af99, 0xf095, 0x43da, [0xb6, 0x0f, 0x7c, 0xfc, 0x2b, 0xc7, 0xea, 0x2f]);
const IID_METHOD: Guid = g(0x728d4022, 0x700d, 0x4fe0, [0xaf, 0xa5, 0x40, 0x29, 0x9c, 0x58, 0xdb, 0xfd]);
const IID_METHOD_FACTORY: Guid = g(0x3c51d10d, 0x36d7, 0x40f8, [0xa8, 0x6d, 0xe7, 0x59, 0xca, 0xf2, 0xf8, 0x3f]);
const IID_METHOD_STATICS: Guid = g(0x64d171f0, 0xd99a, 0x4153, [0x8d, 0xc6, 0xd6, 0x8c, 0xc4, 0xcc, 0xe3, 0x17]);
const IID_CONTENT: Guid = g(0x6b14a441, 0xfba7, 0x4bd2, [0xaf, 0x0a, 0x83, 0x9d, 0xe7, 0xc2, 0x95, 0xda]);
const IID_BUFFER_CONTENT_FACTORY: Guid = g(0xbc20c193, 0xc41f, 0x4ff7, [0x91, 0x23, 0x64, 0x35, 0x73, 0x6e, 0xad, 0xc2]);
const IID_REQ_HEADERS: Guid = g(0xaf40329b, 0xb544, 0x469b, [0x86, 0xb9, 0xac, 0x3d, 0x46, 0x6f, 0xea, 0x36]);
const IID_RESP_HEADERS: Guid = g(0x7a990969, 0xfa3f, 0x41ed, [0xaa, 0xc6, 0xbf, 0x95, 0x79, 0x75, 0xc1, 0x6b]);
const IID_CONTENT_HEADERS: Guid = g(0x40612a44, 0x47ae, 0x4b7e, [0x91, 0x24, 0x69, 0x62, 0x8b, 0x64, 0xaa, 0x18]);
const IID_MEDIA: Guid = g(0x16b28533, 0xe728, 0x4fcb, [0xbd, 0xb0, 0x08, 0xa4, 0x31, 0xa1, 0x48, 0x44]);
const IID_MEDIA_FACTORY: Guid = g(0xbed747a8, 0xcd17, 0x42dd, [0x93, 0x67, 0xab, 0x9c, 0x5b, 0x56, 0xdd, 0x7d]);
const IID_MEDIA_STATICS: Guid = g(0xe04d83df, 0x1d41, 0x4d8c, [0xa2, 0xde, 0x6f, 0xd2, 0xed, 0x87, 0x39, 0x9b]);
const IID_CRED: Guid = g(0xc34cc3cb, 0x542e, 0x4177, [0xa6, 0xc7, 0xb6, 0x74, 0xce, 0x19, 0x3f, 0xbf]);
const IID_CRED_FACTORY: Guid = g(0xf21d9e91, 0x4d1c, 0x4182, [0xbf, 0xd1, 0x34, 0x47, 0x0a, 0x62, 0xf9, 0x50]);
const IID_CRED_STATICS: Guid = g(0xa69b2be6, 0xce8c, 0x4443, [0xa3, 0x5a, 0x1b, 0x72, 0x7b, 0x13, 0x10, 0x36]);
const IID_OP_RESPONSE: Guid = g(0x5d144364, 0x77d7, 0x5eca, [0x8b, 0x09, 0x93, 0x6a, 0x69, 0x44, 0x66, 0x52]);
const IID_OP_BUFFER: Guid = g(0xad960e7f, 0xd73b, 0x56e4, [0xa5, 0x8c, 0x6e, 0xc7, 0x67, 0x8c, 0xfd, 0x88]);
const IID_OP_STRING: Guid = g(0xc8bbcb29, 0x6b64, 0x5ce2, [0xa8, 0x31, 0x03, 0x8f, 0x6e, 0x02, 0x19, 0x9e]);
const IID_OP_INPUT: Guid = g(0x455aa601, 0xf13e, 0x5dee, [0xb9, 0xcb, 0x16, 0xb5, 0x31, 0x99, 0x63, 0x27]);
const IID_OP_BUFFER_U32: Guid = g(0xd26b2819, 0x897f, 0x5c7d, [0x84, 0xd6, 0x56, 0xd7, 0x96, 0x56, 0x14, 0x31]);
const IID_INPUT_STREAM: Guid = g(0x905a0fe2, 0xbc53, 0x11df, [0x8c, 0x49, 0x00, 0x1e, 0x4f, 0xc6, 0x86, 0xda]);
const IID_IBUFFER: Guid = g(0x905a0fe0, 0xbc53, 0x11df, [0x8c, 0x49, 0x00, 0x1e, 0x4f, 0xc6, 0x86, 0xda]);
const IID_BYTE_ACCESS: Guid = g(0x905a0fef, 0xbc53, 0x11df, [0x8c, 0x49, 0x00, 0x1e, 0x4f, 0xc6, 0x86, 0xda]);
const IID_OP_U64: Guid = g(0x8f1db6e3, 0x6556, 0x5516, [0x82, 0x5c, 0x10, 0x21, 0xee, 0x27, 0xcd, 0x0c]);
const IID_OP_REQUEST_RESULT: Guid = g(0x97388336, 0x2eac, 0x5d76, [0xb2, 0x28, 0xd3, 0x2e, 0xf9, 0xa3, 0x81, 0x75]);
const IID_RESPONSE_DONE: Guid = g(0xbeadb572, 0xf9a3, 0x5e93, [0xb6, 0xca, 0xe3, 0x11, 0xb6, 0x59, 0x33, 0xfc]);
const IID_REQUEST_RESULT: Guid = g(0x6acf4da8, 0xb5eb, 0x4a35, [0xa9, 0x02, 0x42, 0x17, 0xfb, 0xe8, 0x20, 0xc5]);
const IID_MAP_SS: Guid = g(0xf6d1f700, 0x49c2, 0x52ae, [0x81, 0x54, 0x82, 0x6f, 0x99, 0x08, 0x77, 0x3c]);
const IID_ITERABLE_KV: Guid = g(0xe9bdaaf0, 0xcbf6, 0x5c72, [0xbe, 0x90, 0x29, 0xcb, 0xf3, 0xa1, 0x31, 0x9b]);
const IID_ITERATOR_KV: Guid = g(0x05eb86f1, 0x7140, 0x5517, [0xb8, 0x8d, 0xcb, 0xae, 0xbe, 0x57, 0xe6, 0xb1]);
const IID_KV_SS: Guid = g(0x60310303, 0x49c5, 0x52e6, [0xab, 0xc6, 0xa9, 0xb3, 0x6e, 0xcc, 0xc7, 0x16]);
const IID_REF_U64: Guid = g(0x6755e376, 0x53bb, 0x568b, [0xa1, 0x1d, 0x17, 0x23, 0x98, 0x68, 0x30, 0x9e]);
const E_BOUNDS: Hr = 0x8000_000Bu32 as i32;

#[repr(C)]
pub(crate) struct Com<T> { faces: [*const *const (); 6], refs: AtomicU32, tag: u32, iids: &'static [(Guid, usize)], data: T }

pub(crate) unsafe fn com<T, const K: usize>(o: *mut Obj) -> *mut Com<T> { (o as *mut *const *const ()).sub(K) as *mut Com<T> }
pub(crate) unsafe fn d<T, const K: usize>(o: *mut Obj) -> &'static T { &(*com::<T, K>(o)).data }
pub(crate) unsafe fn face<T>(c: *mut Com<T>, k: usize) -> *mut Obj { &mut (*c).faces[k] as *mut _ as *mut Obj }
pub(crate) unsafe extern "system" fn c_qi<T, const K: usize>(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    let c = com::<T, K>(o);
    let i = *iid;
    let k = if i == IID_IUNKNOWN || i == IID_IINSPECTABLE || i == IID_AGILE || i == IID_SELF { Some(0) } else { (*c).iids.iter().find(|e| e.0 == i).map(|e| e.1) };
    if i == IID_WEAK_SOURCE { *out = new_weak(T_WEAKSRC, face(c, 0)); return S_OK; }
    match k {
        Some(k) => { (*c).refs.fetch_add(1, Ordering::Relaxed); *out = face(c, k); S_OK }
        None => {
            crate::diag::trace(&format!("http: object {} has no {:08x}-{:04x}-{:04x}-{:02x?}", (*c).tag, i.0, i.1, i.2, i.3));
            *out = std::ptr::null_mut();
            E_NOINTERFACE
        }
    }
}
pub(crate) unsafe extern "system" fn c_addref<T, const K: usize>(o: *mut Obj) -> u32 { (*com::<T, K>(o)).refs.fetch_add(1, Ordering::Relaxed) + 1 }
pub(crate) unsafe extern "system" fn c_release<T, const K: usize>(o: *mut Obj) -> u32 {
    let c = com::<T, K>(o);
    let n = (*c).refs.fetch_sub(1, Ordering::AcqRel) - 1;
    if n == 0 { drop(Box::from_raw(c)); }
    n
}
pub(crate) unsafe fn make<T>(tag: u32, vts: &[*const *const ()], iids: &'static [(Guid, usize)], data: T) -> *mut Obj {
    let mut faces = [std::ptr::null(); 6];
    faces[..vts.len()].copy_from_slice(vts);
    let c = Box::into_raw(Box::new(Com { faces, refs: AtomicU32::new(1), tag, iids, data }));
    face(c, 0)
}
pub(crate) unsafe fn ours<T>(o: *mut Obj, tag: u32) -> Option<&'static T> {
    if o.is_null() { return None; }
    let p = qi(o, &IID_SELF);
    if p.is_null() { return None; }
    let c = p as *mut Com<T>;
    let r = if (*c).tag == tag { Some(&(*c).data) } else { None };
    release(p);
    r
}
macro_rules! vt {
    ($n:literal, $t:ty, $k:literal; $($f:expr),* $(,)?) => {
        Vtbl::<$n>([c_qi::<$t, $k> as *const (), c_addref::<$t, $k> as *const (), c_release::<$t, $k> as *const (),
            getiids as *const (), getname as *const (), gettrust as *const (), $($f as *const ()),*])
    };
}
pub(crate) use vt;
pub(crate) unsafe extern "system" fn nyi<const ID: u32>(_: *mut Obj) -> Hr {
    crate::diag::trace(&format!("http: not implemented {ID} from {}", crate::diag::caller(2)));
    E_NOTIMPL
}
unsafe extern "system" fn ok(_: *mut Obj) -> Hr { S_OK }

const IID_WEAK_SOURCE: Guid = g(0x00000038, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
const IID_WEAK_REF: Guid = g(0x00000037, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
const T_WEAKSRC: u32 = 15; const T_WEAKREF: u32 = 16;
static WEAKSRC_IIDS: [(Guid, usize); 1] = [(IID_WEAK_SOURCE, 0)];
static WEAKREF_IIDS: [(Guid, usize); 1] = [(IID_WEAK_REF, 0)];
unsafe fn new_weak(tag: u32, target: *mut Obj) -> *mut Obj {
    let (vt, iids): (*const *const (), &'static [(Guid, usize)]) = if tag == T_WEAKSRC { (WEAKSRC_VT.0.as_ptr(), &WEAKSRC_IIDS) } else { (WEAKREF_VT.0.as_ptr(), &WEAKREF_IIDS) };
    make(tag, &[vt], iids, P::add(target))
}
unsafe extern "system" fn weak_get(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = new_weak(T_WEAKREF, d::<P, 0>(o).0); S_OK }
unsafe extern "system" fn weak_resolve(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    let t = d::<P, 0>(o).0;
    slot::<unsafe extern "system" fn(*mut Obj, *const Guid, *mut *mut Obj) -> Hr>(t, 0)(t, iid, out)
}
static WEAKSRC_VT: Vtbl<4> = Vtbl([c_qi::<P, 0> as *const (), c_addref::<P, 0> as *const (), c_release::<P, 0> as *const (), weak_get as *const ()]);
static WEAKREF_VT: Vtbl<4> = Vtbl([c_qi::<P, 0> as *const (), c_addref::<P, 0> as *const (), c_release::<P, 0> as *const (), weak_resolve as *const ()]);

pub(crate) struct P(pub(crate) *mut Obj);
unsafe impl Send for P {}
unsafe impl Sync for P {}
impl P {
    fn null() -> P { P(std::ptr::null_mut()) }
    pub(crate) unsafe fn add(o: *mut Obj) -> P { if !o.is_null() { slot::<unsafe extern "system" fn(*mut Obj) -> u32>(o, 1)(o); } P(o) }
    pub(crate) unsafe fn out(&self) -> *mut Obj { P::add(self.0).into_raw() }
    pub(crate) fn into_raw(self) -> *mut Obj { let p = self.0; std::mem::forget(self); p }
}
impl Drop for P { fn drop(&mut self) { if !self.0.is_null() { unsafe { release(self.0) } } } }

pub(crate) fn hs(s: &str) -> *mut c_void { std::mem::ManuallyDrop::new(HString::new(s)).0 }
unsafe fn obj_string(o: *mut Obj, slot_no: usize) -> String {
    let mut h = std::ptr::null_mut();
    if o.is_null() || slot::<unsafe extern "system" fn(*mut Obj, *mut *mut c_void) -> Hr>(o, slot_no)(o, &mut h) < 0 { return String::new(); }
    let s = hstring_to_string(h);
    WindowsDeleteString(h);
    s
}
unsafe fn to_string(o: *mut Obj) -> String {
    let s = qi(o, &IID_STRINGABLE);
    if s.is_null() { return String::new(); }
    let r = obj_string(s, 6);
    release(s);
    r
}

const T_CLIENT: u32 = 1; const T_FILTER: u32 = 2; const T_REQUEST: u32 = 3; const T_RESPONSE: u32 = 4; const T_METHOD: u32 = 5;
const T_CONTENT: u32 = 6; const T_HEADERS: u32 = 7; const T_VALUE: u32 = 8; const T_OP: u32 = 9; const T_ITER: u32 = 10;
const T_KV: u32 = 11; const T_CACHE: u32 = 12; const T_REF: u32 = 13; const T_FACTORY: u32 = 14;

struct Headers { kind: u8, list: Mutex<Vec<(String, String)>> }
static HDR_IIDS: [[(Guid, usize); 4]; 3] = [
    [(IID_REQ_HEADERS, 0), (IID_MAP_SS, 1), (IID_ITERABLE_KV, 2), (IID_STRINGABLE, 3)],
    [(IID_RESP_HEADERS, 0), (IID_MAP_SS, 1), (IID_ITERABLE_KV, 2), (IID_STRINGABLE, 3)],
    [(IID_CONTENT_HEADERS, 0), (IID_MAP_SS, 1), (IID_ITERABLE_KV, 2), (IID_STRINGABLE, 3)],
];
unsafe fn new_headers(kind: u8, list: Vec<(String, String)>) -> *mut Obj {
    let own: *const *const () = match kind { 0 => REQ_HDR_VT.0.as_ptr(), 1 => RESP_HDR_VT.0.as_ptr(), _ => CONTENT_HDR_VT.0.as_ptr() };
    make(T_HEADERS, &[own, MAP_VT.0.as_ptr(), ITERABLE_VT.0.as_ptr(), HDR_STR_VT.0.as_ptr()], &HDR_IIDS[kind as usize], Headers { kind, list: Mutex::new(list) })
}
fn headers_list(o: *mut Obj) -> Vec<(String, String)> { unsafe { ours::<Headers>(o, T_HEADERS).map_or(Vec::new(), |h| h.list.lock().unwrap().clone()) } }
unsafe extern "system" fn h_append(o: *mut Obj, n: *mut c_void, v: *mut c_void) -> Hr {
    hc::append(&mut d::<Headers, 0>(o).list.lock().unwrap(), &hstring_to_string(n), &hstring_to_string(v));
    S_OK
}
unsafe extern "system" fn h_try_append(o: *mut Obj, n: *mut c_void, v: *mut c_void, r: *mut u8) -> Hr { h_append(o, n, v); *r = 1; S_OK }
unsafe extern "system" fn h_put_authorization(o: *mut Obj, v: *mut Obj) -> Hr {
    let mut l = d::<Headers, 0>(o).list.lock().unwrap();
    if v.is_null() { hc::remove(&mut l, "Authorization"); } else { hc::set(&mut l, "Authorization", &to_string(v)); }
    S_OK
}
unsafe extern "system" fn h_get_content_length(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    *out = match hc::get(&d::<Headers, 0>(o).list.lock().unwrap(), "Content-Length").and_then(|v| v.parse::<u64>().ok()) {
        Some(n) => make(T_REF, &[REF_VT.0.as_ptr()], &REF_IIDS, n),
        None => std::ptr::null_mut(),
    };
    S_OK
}
const IID_CONTENT_RANGE: Guid = g(0x04d967d3, 0xa4f6, 0x495c, [0x95, 0x30, 0x85, 0x79, 0xfc, 0xba, 0x8a, 0xa9]);
const T_RANGE: u32 = 29;
struct Range { raw: String, unit: String, span: Option<(u64, u64)>, len: Option<u64> }
static RANGE_IIDS: [(Guid, usize); 2] = [(IID_CONTENT_RANGE, 0), (IID_STRINGABLE, 1)];
unsafe extern "system" fn h_get_content_range(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    let raw = hc::get(&d::<Headers, 0>(o).list.lock().unwrap(), "Content-Range").unwrap_or_default().to_string();
    *out = match hc::parse_content_range(&raw) {
        Some((unit, span, len)) => make(T_RANGE, &[RANGE_VT.0.as_ptr(), RANGE_STR_VT.0.as_ptr()], &RANGE_IIDS, Range { raw, unit, span, len }),
        None => std::ptr::null_mut(),
    };
    S_OK
}
unsafe fn ref_u64(v: Option<u64>) -> *mut Obj { v.map_or(std::ptr::null_mut(), |n| make(T_REF, &[REF_VT.0.as_ptr()], &REF_IIDS, n)) }
unsafe extern "system" fn r_first(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = ref_u64(d::<Range, 0>(o).span.map(|s| s.0)); S_OK }
unsafe extern "system" fn r_last(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = ref_u64(d::<Range, 0>(o).span.map(|s| s.1)); S_OK }
unsafe extern "system" fn r_len(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = ref_u64(d::<Range, 0>(o).len); S_OK }
unsafe extern "system" fn r_unit(o: *mut Obj, out: *mut *mut c_void) -> Hr { *out = hs(&d::<Range, 0>(o).unit); S_OK }
unsafe extern "system" fn r_tostring(o: *mut Obj, out: *mut *mut c_void) -> Hr { *out = hs(&d::<Range, 1>(o).raw); S_OK }
static RANGE_VT: Vtbl<11> = vt!(11, Range, 0; r_first, r_last, r_len, r_unit, nyi::<2901>);
static RANGE_STR_VT: Vtbl<7> = vt!(7, Range, 1; r_tostring);
unsafe extern "system" fn h_put_content_length(o: *mut Obj, v: *mut Obj) -> Hr {
    let mut l = d::<Headers, 0>(o).list.lock().unwrap();
    let mut n = 0u64;
    if v.is_null() || slot::<unsafe extern "system" fn(*mut Obj, *mut u64) -> Hr>(v, 6)(v, &mut n) < 0 { hc::remove(&mut l, "Content-Length"); }
    else { hc::set(&mut l, "Content-Length", &n.to_string()); }
    S_OK
}
unsafe extern "system" fn h_get_content_type(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    let v = hc::get(&d::<Headers, 0>(o).list.lock().unwrap(), "Content-Type").map(str::to_string);
    *out = v.map_or(std::ptr::null_mut(), |v| new_media(&v));
    S_OK
}
unsafe extern "system" fn h_put_content_type(o: *mut Obj, v: *mut Obj) -> Hr {
    let s = if v.is_null() { String::new() } else { to_string(v) };
    let mut l = d::<Headers, 0>(o).list.lock().unwrap();
    if s.is_empty() { hc::remove(&mut l, "Content-Type"); } else { hc::set(&mut l, "Content-Type", &s); }
    S_OK
}
const TYPED: [(&str, Guid, &str); 14] = [
    ("Accept", g(0x3c0c6b73, 0x1342, 0x4587, [0xa0, 0x56, 0x18, 0xd0, 0x2f, 0xf6, 0x71, 0x65]), ", "),
    ("Accept-Encoding", g(0x7c0d753e, 0xe899, 0x4378, [0xb5, 0xc8, 0x41, 0x2d, 0x82, 0x07, 0x11, 0xcc]), ", "),
    ("Accept-Language", g(0x885d5abd, 0x4b4f, 0x480a, [0x89, 0xce, 0x8a, 0xed, 0xce, 0xe6, 0xe3, 0xa0]), ", "),
    ("Cache-Control", g(0x9a586b89, 0xd5d0, 0x4fbe, [0xbd, 0x9d, 0xb5, 0xb3, 0x63, 0x68, 0x11, 0xb4]), ", "),
    ("Connection", g(0xe4f56c1d, 0x5142, 0x4e00, [0x8e, 0x0f, 0x01, 0x95, 0x09, 0x33, 0x76, 0x29]), ", "),
    ("Cookie", g(0xf3f44350, 0x581e, 0x4ecc, [0x9f, 0x59, 0xe5, 0x07, 0xd0, 0x4f, 0x06, 0xe6]), "; "),
    ("Expect", g(0xe78521b3, 0xa0e2, 0x4ac4, [0x9e, 0x66, 0x79, 0x70, 0x6c, 0xb9, 0xfd, 0x58]), ", "),
    ("Transfer-Encoding", g(0x202c8c34, 0x2c03, 0x49b8, [0x96, 0x65, 0x73, 0xe2, 0x7c, 0xb2, 0xfc, 0x79]), ", "),
    ("User-Agent", g(0x877df74a, 0xd69b, 0x44f8, [0xad, 0x4f, 0x45, 0x3a, 0xf9, 0xc4, 0x2e, 0xd0]), " "),
    ("Allow", g(0x43bc3ff4, 0x6119, 0x4adf, [0x93, 0x8c, 0x34, 0xbf, 0xff, 0xcf, 0x92, 0xed]), ", "),
    ("Proxy-Authenticate", g(0xca9e5f81, 0xaee0, 0x4353, [0xa1, 0x0b, 0xe6, 0x25, 0xba, 0xbd, 0x64, 0xc2]), ", "),
    ("WWW-Authenticate", g(0xca9e5f81, 0xaee0, 0x4353, [0xa1, 0x0b, 0xe6, 0x25, 0xba, 0xbd, 0x64, 0xc2]), ", "),
    ("Content-Encoding", g(0x7d221721, 0xa6db, 0x436e, [0x8e, 0x83, 0x91, 0x59, 0x61, 0x92, 0x81, 0x9c]), ", "),
    ("Content-Language", g(0x9ebd7ca3, 0x8219, 0x44f6, [0x99, 0x02, 0x8c, 0x56, 0xdf, 0xd3, 0x34, 0x0c]), ", "),
];
static TYPED_IIDS: [[(Guid, usize); 3]; 14] = [
    [(TYPED[0].1, 0), (IID_STRINGABLE, 1), (IID_STRINGABLE, 1)],
    [(TYPED[1].1, 0), (IID_STRINGABLE, 1), (IID_STRINGABLE, 1)],
    [(TYPED[2].1, 0), (IID_STRINGABLE, 1), (IID_STRINGABLE, 1)],
    [(TYPED[3].1, 0), (IID_STRINGABLE, 1), (IID_VECTOR_NAMEVALUE, 2)],
    [(TYPED[4].1, 0), (IID_STRINGABLE, 1), (IID_STRINGABLE, 1)],
    [(TYPED[5].1, 0), (IID_STRINGABLE, 1), (IID_STRINGABLE, 1)],
    [(TYPED[6].1, 0), (IID_STRINGABLE, 1), (IID_STRINGABLE, 1)],
    [(TYPED[7].1, 0), (IID_STRINGABLE, 1), (IID_STRINGABLE, 1)],
    [(TYPED[8].1, 0), (IID_STRINGABLE, 1), (IID_STRINGABLE, 1)],
    [(TYPED[9].1, 0), (IID_STRINGABLE, 1), (IID_STRINGABLE, 1)],
    [(TYPED[10].1, 0), (IID_STRINGABLE, 1), (IID_STRINGABLE, 1)],
    [(TYPED[11].1, 0), (IID_STRINGABLE, 1), (IID_STRINGABLE, 1)],
    [(TYPED[12].1, 0), (IID_STRINGABLE, 1), (IID_STRINGABLE, 1)],
    [(TYPED[13].1, 0), (IID_STRINGABLE, 1), (IID_STRINGABLE, 1)],
];
struct Typed { headers: P, idx: usize }
const IID_VECTOR_NAMEVALUE: Guid = g(0x2cf800d4, 0x35d0, 0x545c, [0xab, 0x82, 0xf6, 0x79, 0x3b, 0xe7, 0x4c, 0xba]);
const T_TYPED: u32 = 17;
unsafe extern "system" fn h_typed<const K: usize, const N: usize>(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    let headers = P::add(face(com::<Headers, K>(o), 0));
    let vt = if TYPED[N].0 == "Cache-Control" { TYPED_CACHE_VT.0.as_ptr() } else { TYPED_VT.0.as_ptr() };
    *out = make(T_TYPED, &[vt, TYPED_STR_VT.0.as_ptr(), TYPED_VEC_VT.0.as_ptr()], &TYPED_IIDS[N], Typed { headers, idx: N });
    S_OK
}
unsafe extern "system" fn ty_parse_add(o: *mut Obj, v: *mut c_void) -> Hr {
    let t = d::<Typed, 0>(o);
    let (name, _, sep) = TYPED[t.idx];
    let Some(h) = ours::<Headers>(t.headers.0, T_HEADERS) else { return E_FAIL };
    let v = hstring_to_string(v);
    let mut l = h.list.lock().unwrap();
    match l.iter_mut().find(|e| e.0.eq_ignore_ascii_case(name)) {
        Some(e) => { e.1.push_str(sep); e.1.push_str(&v); }
        None => l.push((name.to_string(), v)),
    }
    S_OK
}
unsafe extern "system" fn ty_try_parse_add(o: *mut Obj, v: *mut c_void, r: *mut u8) -> Hr { *r = (ty_parse_add(o, v) >= 0) as u8; S_OK }
unsafe extern "system" fn ty_str(o: *mut Obj, out: *mut *mut c_void) -> Hr {
    let t = d::<Typed, 1>(o);
    let v = ours::<Headers>(t.headers.0, T_HEADERS).and_then(|h| hc::get(&h.list.lock().unwrap(), TYPED[t.idx].0).map(str::to_string));
    *out = hs(&v.unwrap_or_default());
    S_OK
}
static TYPED_VT: Vtbl<8> = vt!(8, Typed, 0; ty_parse_add, ty_try_parse_add);
const IID_REF_TIMESPAN: Guid = g(0x604d0c4c, 0x91de, 0x5c2a, [0x93, 0x5f, 0x36, 0x2f, 0x13, 0xea, 0xf8, 0x00]);
static REF_TS_IIDS: [(Guid, usize); 1] = [(IID_REF_TIMESPAN, 0)];
const DIRECTIVES: [&str; 4] = ["max-age", "max-stale", "min-fresh", "s-maxage"];
unsafe extern "system" fn cc_dur_get<const I: usize>(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    let secs = ty_parts(d::<Typed, 0>(o)).iter().filter_map(|p| p.split_once('=')).find(|(n, _)| n.trim().eq_ignore_ascii_case(DIRECTIVES[I]))
        .and_then(|(_, v)| v.trim().trim_matches('"').parse::<u64>().ok());
    *out = secs.map_or(std::ptr::null_mut(), |s| make(T_REF, &[REF_VT.0.as_ptr()], &REF_TS_IIDS, s * 10_000_000));
    S_OK
}
unsafe extern "system" fn cc_dur_put<const I: usize>(o: *mut Obj, v: *mut Obj) -> Hr {
    let t = d::<Typed, 0>(o);
    let Some(h) = ours::<Headers>(t.headers.0, T_HEADERS) else { return E_FAIL };
    let mut parts: Vec<String> = ty_parts(t).into_iter().filter(|p| !p.split('=').next().unwrap_or("").trim().eq_ignore_ascii_case(DIRECTIVES[I])).collect();
    let mut ticks = 0i64;
    if !v.is_null() && slot::<unsafe extern "system" fn(*mut Obj, *mut i64) -> Hr>(v, 6)(v, &mut ticks) >= 0 { parts.push(format!("{}={}", DIRECTIVES[I], ticks / 10_000_000)); }
    let mut l = h.list.lock().unwrap();
    if parts.is_empty() { hc::remove(&mut l, TYPED[t.idx].0); } else { hc::set(&mut l, TYPED[t.idx].0, &parts.join(", ")); }
    S_OK
}
static TYPED_CACHE_VT: Vtbl<16> = vt!(16, Typed, 0; cc_dur_get::<0>, cc_dur_put::<0>, cc_dur_get::<1>, cc_dur_put::<1>, cc_dur_get::<2>, cc_dur_put::<2>, cc_dur_get::<3>, cc_dur_put::<3>, ty_parse_add, ty_try_parse_add);
static TYPED_STR_VT: Vtbl<7> = vt!(7, Typed, 1; ty_str);
unsafe fn ty_parts(t: &Typed) -> Vec<String> {
    ours::<Headers>(t.headers.0, T_HEADERS).and_then(|h| hc::get(&h.list.lock().unwrap(), TYPED[t.idx].0).map(|v| v.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect())).unwrap_or_default()
}
const IID_NAME_VALUE: Guid = g(0xd8ba7463, 0x5b9a, 0x4d1b, [0x93, 0xf9, 0xaa, 0x5b, 0x44, 0xec, 0xfd, 0xdf]);
const T_NAMEVALUE: u32 = 20;
static NV_IIDS: [(Guid, usize); 2] = [(IID_NAME_VALUE, 0), (IID_STRINGABLE, 1)];
struct NameValue { name: String, value: Mutex<String> }
unsafe extern "system" fn nv_name(o: *mut Obj, out: *mut *mut c_void) -> Hr { *out = hs(&d::<NameValue, 0>(o).name); S_OK }
unsafe extern "system" fn nv_get(o: *mut Obj, out: *mut *mut c_void) -> Hr { *out = hs(&d::<NameValue, 0>(o).value.lock().unwrap()); S_OK }
unsafe extern "system" fn nv_put(o: *mut Obj, v: *mut c_void) -> Hr { *d::<NameValue, 0>(o).value.lock().unwrap() = hstring_to_string(v); S_OK }
unsafe extern "system" fn nv_str(o: *mut Obj, out: *mut *mut c_void) -> Hr {
    let nv = d::<NameValue, 1>(o);
    let v = nv.value.lock().unwrap();
    *out = hs(&if v.is_empty() { nv.name.clone() } else { format!("{}={}", nv.name, v) });
    S_OK
}
static NV_VT: Vtbl<9> = vt!(9, NameValue, 0; nv_name, nv_get, nv_put);
static NV_STR_VT: Vtbl<7> = vt!(7, NameValue, 1; nv_str);
unsafe extern "system" fn tv_get_at(o: *mut Obj, i: u32, out: *mut *mut Obj) -> Hr {
    let parts = ty_parts(d::<Typed, 2>(o));
    let Some(p) = parts.get(i as usize) else { *out = std::ptr::null_mut(); return E_BOUNDS };
    let (n, v) = p.split_once('=').unwrap_or((p, ""));
    *out = make(T_NAMEVALUE, &[NV_VT.0.as_ptr(), NV_STR_VT.0.as_ptr()], &NV_IIDS, NameValue { name: n.trim().to_string(), value: Mutex::new(v.trim().trim_matches('"').to_string()) });
    S_OK
}
unsafe extern "system" fn tv_size(o: *mut Obj, n: *mut u32) -> Hr { *n = ty_parts(d::<Typed, 2>(o)).len() as u32; S_OK }
unsafe extern "system" fn tv_clear(o: *mut Obj) -> Hr {
    let t = d::<Typed, 2>(o);
    if let Some(h) = ours::<Headers>(t.headers.0, T_HEADERS) { hc::remove(&mut h.list.lock().unwrap(), TYPED[t.idx].0); }
    S_OK
}
unsafe extern "system" fn tv_append(o: *mut Obj, item: *mut Obj) -> Hr {
    let v = to_string(item);
    if v.is_empty() { crate::diag::trace("http: Cache-Control Append of an unprintable value"); return S_OK; }
    let h = HString::new(&v);
    ty_parse_add(face(com::<Typed, 2>(o), 0), h.0)
}
static TYPED_VEC_VT: Vtbl<18> = vt!(18, Typed, 2; tv_get_at, tv_size, nyi::<1808>, nyi::<1809>, nyi::<1810>, nyi::<1811>, nyi::<1812>, tv_append, nyi::<1814>, tv_clear, nyi::<1816>, nyi::<1817>);

static REQ_HDR_VT: Vtbl<35> = vt!(35, Headers, 0;
    h_typed::<0, 0>, h_typed::<0, 1>, h_typed::<0, 2>, nyi::<709>, h_put_authorization, h_typed::<0, 3>, h_typed::<0, 4>, h_typed::<0, 5>, nyi::<714>, nyi::<715>,
    h_typed::<0, 6>, nyi::<717>, nyi::<718>, nyi::<719>, nyi::<720>, nyi::<721>, nyi::<722>, nyi::<723>, nyi::<724>, nyi::<725>,
    nyi::<726>, nyi::<727>, nyi::<728>, nyi::<729>, nyi::<730>, h_typed::<0, 7>, h_typed::<0, 8>, h_append, h_try_append);
static RESP_HDR_VT: Vtbl<22> = vt!(22, Headers, 0;
    nyi::<756>, nyi::<757>, h_typed::<0, 9>, h_typed::<0, 3>, h_typed::<0, 4>, nyi::<761>, nyi::<762>, nyi::<763>, nyi::<764>, h_typed::<0, 10>,
    nyi::<766>, nyi::<767>, h_typed::<0, 7>, h_typed::<0, 11>, h_append, h_try_append);
static CONTENT_HDR_VT: Vtbl<26> = vt!(26, Headers, 0;
    nyi::<806>, nyi::<807>, h_typed::<0, 12>, h_typed::<0, 13>, h_get_content_length, h_put_content_length, nyi::<812>, nyi::<813>, nyi::<814>, nyi::<815>,
    h_get_content_range, nyi::<817>, h_get_content_type, h_put_content_type, nyi::<820>, nyi::<821>, nyi::<822>, nyi::<823>, h_append, h_try_append);
unsafe extern "system" fn m_lookup(o: *mut Obj, k: *mut c_void, v: *mut *mut c_void) -> Hr {
    match hc::get(&d::<Headers, 1>(o).list.lock().unwrap(), &hstring_to_string(k)) {
        Some(s) => { *v = hs(s); S_OK }
        None => { *v = std::ptr::null_mut(); E_BOUNDS }
    }
}
unsafe extern "system" fn m_size(o: *mut Obj, n: *mut u32) -> Hr { *n = d::<Headers, 1>(o).list.lock().unwrap().len() as u32; S_OK }
unsafe extern "system" fn m_haskey(o: *mut Obj, k: *mut c_void, r: *mut u8) -> Hr { *r = hc::get(&d::<Headers, 1>(o).list.lock().unwrap(), &hstring_to_string(k)).is_some() as u8; S_OK }
unsafe extern "system" fn m_insert(o: *mut Obj, k: *mut c_void, v: *mut c_void, replaced: *mut u8) -> Hr {
    *replaced = hc::set(&mut d::<Headers, 1>(o).list.lock().unwrap(), &hstring_to_string(k), &hstring_to_string(v)) as u8;
    S_OK
}
unsafe extern "system" fn m_remove(o: *mut Obj, k: *mut c_void) -> Hr {
    if hc::remove(&mut d::<Headers, 1>(o).list.lock().unwrap(), &hstring_to_string(k)) { S_OK } else { E_BOUNDS }
}
unsafe extern "system" fn m_clear(o: *mut Obj) -> Hr { d::<Headers, 1>(o).list.lock().unwrap().clear(); S_OK }
static MAP_VT: Vtbl<13> = vt!(13, Headers, 1; m_lookup, m_size, m_haskey, nyi::<909>, m_insert, m_remove, m_clear);
unsafe extern "system" fn it_first(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    let list = d::<Headers, 2>(o).list.lock().unwrap().clone();
    *out = make(T_ITER, &[ITER_VT.0.as_ptr()], &ITER_IIDS, Iter { list, pos: AtomicU32::new(0) });
    S_OK
}
static ITERABLE_VT: Vtbl<7> = vt!(7, Headers, 2; it_first);
unsafe extern "system" fn h_tostring(o: *mut Obj, out: *mut *mut c_void) -> Hr {
    let s: String = d::<Headers, 3>(o).list.lock().unwrap().iter().map(|(n, v)| format!("{n}: {v}\r\n")).collect();
    *out = hs(&s);
    S_OK
}
static HDR_STR_VT: Vtbl<7> = vt!(7, Headers, 3; h_tostring);

struct Iter { list: Vec<(String, String)>, pos: AtomicU32 }
static ITER_IIDS: [(Guid, usize); 1] = [(IID_ITERATOR_KV, 0)];
unsafe fn kv(k: &str, v: &str) -> *mut Obj { make(T_KV, &[KV_VT.0.as_ptr()], &KV_IIDS, (k.to_string(), v.to_string())) }
unsafe extern "system" fn i_current(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    let it = d::<Iter, 0>(o);
    match it.list.get(it.pos.load(Ordering::Relaxed) as usize) { Some((k, v)) => { *out = kv(k, v); S_OK } None => { *out = std::ptr::null_mut(); E_BOUNDS } }
}
unsafe extern "system" fn i_has(o: *mut Obj, r: *mut u8) -> Hr { let it = d::<Iter, 0>(o); *r = ((it.pos.load(Ordering::Relaxed) as usize) < it.list.len()) as u8; S_OK }
unsafe extern "system" fn i_next(o: *mut Obj, r: *mut u8) -> Hr {
    let it = d::<Iter, 0>(o);
    let p = (it.pos.load(Ordering::Relaxed) as usize + 1).min(it.list.len());
    it.pos.store(p as u32, Ordering::Relaxed);
    *r = (p < it.list.len()) as u8;
    S_OK
}
unsafe extern "system" fn i_many(o: *mut Obj, cap: u32, items: *mut *mut Obj, n: *mut u32) -> Hr {
    let it = d::<Iter, 0>(o);
    let start = it.pos.load(Ordering::Relaxed) as usize;
    let take: Vec<_> = it.list.iter().skip(start).take(cap as usize).collect();
    for (i, (k, v)) in take.iter().enumerate() { *items.add(i) = kv(k, v); }
    it.pos.store((start + take.len()) as u32, Ordering::Relaxed);
    *n = take.len() as u32;
    S_OK
}
static ITER_VT: Vtbl<10> = vt!(10, Iter, 0; i_current, i_has, i_next, i_many);
static KV_IIDS: [(Guid, usize); 1] = [(IID_KV_SS, 0)];
unsafe extern "system" fn kv_key(o: *mut Obj, out: *mut *mut c_void) -> Hr { *out = hs(&d::<(String, String), 0>(o).0); S_OK }
unsafe extern "system" fn kv_value(o: *mut Obj, out: *mut *mut c_void) -> Hr { *out = hs(&d::<(String, String), 0>(o).1); S_OK }
static KV_VT: Vtbl<8> = vt!(8, (String, String), 0; kv_key, kv_value);
static REF_IIDS: [(Guid, usize); 1] = [(IID_REF_U64, 0)];
unsafe extern "system" fn ref_value(o: *mut Obj, v: *mut u64) -> Hr { *v = *d::<u64, 0>(o); S_OK }
static REF_VT: Vtbl<7> = vt!(7, u64, 0; ref_value);

struct Value { cred: bool, a: Mutex<String>, b: Mutex<String> }
static MEDIA_IIDS: [(Guid, usize); 2] = [(IID_MEDIA, 0), (IID_STRINGABLE, 1)];
static CRED_IIDS: [(Guid, usize); 2] = [(IID_CRED, 0), (IID_STRINGABLE, 1)];
unsafe fn new_media(s: &str) -> *mut Obj {
    let (m, c) = hc::parse_media(s);
    make(T_VALUE, &[MEDIA_VT.0.as_ptr(), VALUE_STR_VT.0.as_ptr()], &MEDIA_IIDS, Value { cred: false, a: Mutex::new(m), b: Mutex::new(c) })
}
unsafe fn new_cred(scheme: String, token: String) -> *mut Obj {
    make(T_VALUE, &[CRED_VT.0.as_ptr(), VALUE_STR_VT.0.as_ptr()], &CRED_IIDS, Value { cred: true, a: Mutex::new(scheme), b: Mutex::new(token) })
}
unsafe extern "system" fn v_get_b(o: *mut Obj, out: *mut *mut c_void) -> Hr { *out = hs(&d::<Value, 0>(o).b.lock().unwrap()); S_OK }
unsafe extern "system" fn v_put_b(o: *mut Obj, v: *mut c_void) -> Hr { *d::<Value, 0>(o).b.lock().unwrap() = hstring_to_string(v); S_OK }
unsafe extern "system" fn v_get_a(o: *mut Obj, out: *mut *mut c_void) -> Hr { *out = hs(&d::<Value, 0>(o).a.lock().unwrap()); S_OK }
unsafe extern "system" fn v_put_a(o: *mut Obj, v: *mut c_void) -> Hr { *d::<Value, 0>(o).a.lock().unwrap() = hstring_to_string(v); S_OK }
static MEDIA_VT: Vtbl<11> = vt!(11, Value, 0; v_get_b, v_put_b, v_get_a, v_put_a, nyi::<1010>);
static CRED_VT: Vtbl<9> = vt!(9, Value, 0; nyi::<1106>, v_get_a, v_get_b);
unsafe extern "system" fn v_tostring(o: *mut Obj, out: *mut *mut c_void) -> Hr {
    let v = d::<Value, 1>(o);
    let (a, b) = (v.a.lock().unwrap().clone(), v.b.lock().unwrap().clone());
    *out = hs(&if v.cred { if b.is_empty() { a } else { format!("{a} {b}") } } else { hc::format_media(&a, &b) });
    S_OK
}
static VALUE_STR_VT: Vtbl<7> = vt!(7, Value, 1; v_tostring);

static METHOD_IIDS: [(Guid, usize); 2] = [(IID_METHOD, 0), (IID_STRINGABLE, 1)];
unsafe fn new_method(m: &str) -> *mut Obj { make(T_METHOD, &[METHOD_VT.0.as_ptr(), METHOD_STR_VT.0.as_ptr()], &METHOD_IIDS, m.to_string()) }
unsafe extern "system" fn method_get(o: *mut Obj, out: *mut *mut c_void) -> Hr { *out = hs(d::<String, 0>(o)); S_OK }
unsafe extern "system" fn method_str(o: *mut Obj, out: *mut *mut c_void) -> Hr { *out = hs(d::<String, 1>(o)); S_OK }
static METHOD_VT: Vtbl<7> = vt!(7, String, 0; method_get);
static METHOD_STR_VT: Vtbl<7> = vt!(7, String, 1; method_str);

struct Content { body: Arc<hc::Body>, headers: P }
static CONTENT_IIDS: [(Guid, usize); 3] = [(IID_CONTENT, 0), (IID_CLOSABLE, 1), (IID_STRINGABLE, 2)];
unsafe fn new_content(body: Vec<u8>, headers: Vec<(String, String)>) -> *mut Obj { new_content_body(Arc::new(hc::Body::full(body)), headers) }
unsafe fn new_content_body(body: Arc<hc::Body>, headers: Vec<(String, String)>) -> *mut Obj {
    make(T_CONTENT, &[CONTENT_VT.0.as_ptr(), CLOSABLE_VT.0.as_ptr(), STR_EMPTY_VT.0.as_ptr()], &CONTENT_IIDS, Content { body, headers: P(new_headers(2, headers)) })
}
unsafe fn body_op(iid: Guid, b: &Arc<hc::Body>, f: fn(Vec<u8>) -> Res) -> *mut Obj {
    let op = new_op(iid);
    if b.is_done() { complete(op, b.all().map(f)); return op; }
    let (opp, b) = (P::add(op), b.clone());
    std::thread::spawn(move || unsafe { let opp = opp; mta(); complete(opp.0, b.all().map(f)); });
    op
}
unsafe extern "system" fn content_headers(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = d::<Content, 0>(o).headers.out(); S_OK }
unsafe extern "system" fn content_buffer_all(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = body_op(IID_OP_U64, &d::<Content, 0>(o).body, |v| Res::U64(v.len() as u64)); S_OK }
unsafe extern "system" fn content_read_buffer(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    *out = body_op(IID_OP_BUFFER, &d::<Content, 0>(o).body, |v| Res::Obj(P(unsafe { crate::crypto::new_buffer(&v) })));
    S_OK
}
unsafe extern "system" fn content_read_string(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    *out = body_op(IID_OP_STRING, &d::<Content, 0>(o).body, |v| Res::Str(String::from_utf8_lossy(&v).into_owned()));
    S_OK
}
unsafe extern "system" fn content_length(o: *mut Obj, n: *mut u64, r: *mut u8) -> Hr {
    let c = d::<Content, 0>(o);
    let len = if c.body.is_done() { Some(c.body.len() as u64) } else { hc::get(&headers_list(c.headers.0), "Content-Length").and_then(|v| v.trim().parse().ok()) };
    *n = len.unwrap_or(0);
    *r = len.is_some() as u8;
    S_OK
}
const T_INSTREAM: u32 = 28;
struct InStream { body: Arc<hc::Body>, pos: Mutex<usize> }
static INSTREAM_IIDS: [(Guid, usize); 2] = [(IID_INPUT_STREAM, 0), (IID_CLOSABLE, 1)];
unsafe fn in_fill(o: *mut Obj, buffer: *mut Obj, p: *mut u8, max: usize) -> Result<Res, Hr> {
    let s = d::<InStream, 0>(o);
    let mut pos = s.pos.lock().unwrap();
    let chunk = s.body.read_at(*pos, max)?;
    std::ptr::copy_nonoverlapping(chunk.as_ptr(), p, chunk.len());
    *pos += chunk.len();
    let ib = P(qi(buffer, &IID_IBUFFER));
    slot::<unsafe extern "system" fn(*mut Obj, u32) -> Hr>(ib.0, 8)(ib.0, chunk.len() as u32);
    Ok(Res::Obj(P::add(buffer)))
}
unsafe extern "system" fn in_read(o: *mut Obj, buffer: *mut Obj, count: u32, _opt: u32, out: *mut *mut Obj) -> Hr {
    *out = std::ptr::null_mut();
    let (ib, ba) = (qi(buffer, &IID_IBUFFER), qi(buffer, &IID_BYTE_ACCESS));
    let (ib, ba) = (P(ib), P(ba));
    if ib.0.is_null() || ba.0.is_null() { return E_INVALIDARG; }
    let mut cap = 0u32;
    slot::<unsafe extern "system" fn(*mut Obj, *mut u32) -> Hr>(ib.0, 6)(ib.0, &mut cap);
    let mut p = std::ptr::null_mut();
    if slot::<unsafe extern "system" fn(*mut Obj, *mut *mut u8) -> Hr>(ba.0, 3)(ba.0, &mut p) < 0 || p.is_null() && cap > 0 { return E_INVALIDARG; }
    let max = count.min(cap) as usize;
    let s = d::<InStream, 0>(o);
    let ready = s.body.is_done() || s.body.len() > *s.pos.lock().unwrap();
    let op = new_op(IID_OP_BUFFER_U32);
    if ready { complete(op, in_fill(o, buffer, p, max)); } else {
        let (st, buf, opp, pp) = (P::add(o), P::add(buffer), P::add(op), p as usize);
        std::thread::spawn(move || unsafe { let (st, buf, opp) = (st, buf, opp); mta(); complete(opp.0, in_fill(st.0, buf.0, pp as *mut u8, max)); });
    }
    *out = op;
    S_OK
}
static INSTREAM_VT: Vtbl<7> = vt!(7, InStream, 0; in_read);
static INSTREAM_CLOSE_VT: Vtbl<7> = vt!(7, InStream, 1; ok);
unsafe extern "system" fn content_read_stream(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    let st = make(T_INSTREAM, &[INSTREAM_VT.0.as_ptr(), INSTREAM_CLOSE_VT.0.as_ptr()], &INSTREAM_IIDS, InStream { body: d::<Content, 0>(o).body.clone(), pos: Mutex::new(0) });
    *out = done_op(IID_OP_INPUT, Res::Obj(P(st)));
    S_OK
}
static CONTENT_VT: Vtbl<13> = vt!(13, Content, 0; content_headers, content_buffer_all, content_read_buffer, content_read_stream, content_read_string, content_length, nyi::<612>);
static CLOSABLE_VT: Vtbl<7> = vt!(7, Content, 1; ok);
static STR_EMPTY_VT: Vtbl<7> = vt!(7, Content, 2; str_empty);
unsafe extern "system" fn str_empty(_: *mut Obj, out: *mut *mut c_void) -> Hr { *out = std::ptr::null_mut(); S_OK }

struct Request { method: Mutex<P>, uri: Mutex<P>, content: Mutex<P>, headers: P, props: P }
const IID_MAP_SO: Guid = g(0x1b0d3570, 0x0877, 0x5ec2, [0x8a, 0x2c, 0x3b, 0x95, 0x39, 0x50, 0x6a, 0xca]);
const T_PROPS: u32 = 21;
static PROPS_IIDS: [(Guid, usize); 1] = [(IID_MAP_SO, 0)];
type Props = Mutex<Vec<(String, P)>>;
unsafe extern "system" fn pm_lookup(o: *mut Obj, k: *mut c_void, v: *mut *mut Obj) -> Hr {
    let k = hstring_to_string(k);
    match d::<Props, 0>(o).lock().unwrap().iter().find(|e| e.0 == k) { Some(e) => { *v = e.1.out(); S_OK } None => { *v = std::ptr::null_mut(); E_BOUNDS } }
}
unsafe extern "system" fn pm_size(o: *mut Obj, n: *mut u32) -> Hr { *n = d::<Props, 0>(o).lock().unwrap().len() as u32; S_OK }
unsafe extern "system" fn pm_haskey(o: *mut Obj, k: *mut c_void, r: *mut u8) -> Hr { let k = hstring_to_string(k); *r = d::<Props, 0>(o).lock().unwrap().iter().any(|e| e.0 == k) as u8; S_OK }
unsafe extern "system" fn pm_insert(o: *mut Obj, k: *mut c_void, v: *mut Obj, replaced: *mut u8) -> Hr {
    let k = hstring_to_string(k);
    let mut l = d::<Props, 0>(o).lock().unwrap();
    let old = l.iter().position(|e| e.0 == k).map(|i| l.remove(i));
    *replaced = old.is_some() as u8;
    l.push((k, P::add(v)));
    S_OK
}
unsafe extern "system" fn pm_remove(o: *mut Obj, k: *mut c_void) -> Hr {
    let k = hstring_to_string(k);
    let mut l = d::<Props, 0>(o).lock().unwrap();
    match l.iter().position(|e| e.0 == k) { Some(i) => { l.remove(i); S_OK } None => E_BOUNDS }
}
unsafe extern "system" fn pm_clear(o: *mut Obj) -> Hr { d::<Props, 0>(o).lock().unwrap().clear(); S_OK }
static PROPS_VT: Vtbl<13> = vt!(13, Props, 0; pm_lookup, pm_size, pm_haskey, nyi::<2109>, pm_insert, pm_remove, pm_clear);
unsafe extern "system" fn rq_props(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = d::<Request, 0>(o).props.out(); S_OK }
static REQUEST_IIDS: [(Guid, usize); 3] = [(IID_REQUEST, 0), (IID_CLOSABLE, 1), (IID_STRINGABLE, 2)];
unsafe fn new_request(method: *mut Obj, uri: *mut Obj) -> *mut Obj {
    make(T_REQUEST, &[REQUEST_VT.0.as_ptr(), REQ_CLOSE_VT.0.as_ptr(), REQ_STR_VT.0.as_ptr()], &REQUEST_IIDS,
        Request { method: Mutex::new(P::add(method)), uri: Mutex::new(P::add(uri)), content: Mutex::new(P::null()), headers: P(new_headers(0, Vec::new())),
            props: P(make(T_PROPS, &[PROPS_VT.0.as_ptr()], &PROPS_IIDS, Props::new(Vec::new()))) })
}
unsafe extern "system" fn rq_get_content(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = d::<Request, 0>(o).content.lock().unwrap().out(); S_OK }
unsafe extern "system" fn rq_put_content(o: *mut Obj, v: *mut Obj) -> Hr { *d::<Request, 0>(o).content.lock().unwrap() = P::add(v); S_OK }
unsafe extern "system" fn rq_headers(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = d::<Request, 0>(o).headers.out(); S_OK }
unsafe extern "system" fn rq_get_method(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = d::<Request, 0>(o).method.lock().unwrap().out(); S_OK }
unsafe extern "system" fn rq_put_method(o: *mut Obj, v: *mut Obj) -> Hr { *d::<Request, 0>(o).method.lock().unwrap() = P::add(v); S_OK }
unsafe extern "system" fn rq_get_uri(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = d::<Request, 0>(o).uri.lock().unwrap().out(); S_OK }
unsafe extern "system" fn rq_put_uri(o: *mut Obj, v: *mut Obj) -> Hr { *d::<Request, 0>(o).uri.lock().unwrap() = P::add(v); S_OK }
static REQUEST_VT: Vtbl<15> = vt!(15, Request, 0; rq_get_content, rq_put_content, rq_headers, rq_get_method, rq_put_method, rq_props, rq_get_uri, rq_put_uri, nyi::<314>);
static REQ_CLOSE_VT: Vtbl<7> = vt!(7, Request, 1; ok);
unsafe extern "system" fn rq_str(o: *mut Obj, out: *mut *mut c_void) -> Hr {
    let r = d::<Request, 2>(o);
    *out = hs(&format!("{} {}", obj_string(r.method.lock().unwrap().0, 6), obj_string(r.uri.lock().unwrap().0, 6)));
    S_OK
}
static REQ_STR_VT: Vtbl<7> = vt!(7, Request, 2; rq_str);

struct Response { status: AtomicI32, version: AtomicI32, reason: Mutex<String>, content: Mutex<P>, headers: P, request: Mutex<P> }
static RESPONSE_IIDS: [(Guid, usize); 3] = [(IID_RESPONSE, 0), (IID_CLOSABLE, 1), (IID_STRINGABLE, 2)];
unsafe fn new_response(status: i32, version: i32, reason: String, content: *mut Obj, headers: Vec<(String, String)>, request: *mut Obj) -> *mut Obj {
    make(T_RESPONSE, &[RESPONSE_VT.0.as_ptr(), RESP_CLOSE_VT.0.as_ptr(), RESP_STR_VT.0.as_ptr()], &RESPONSE_IIDS, Response {
        status: AtomicI32::new(status), version: AtomicI32::new(version), reason: Mutex::new(reason),
        content: Mutex::new(P(content)), headers: P(new_headers(1, headers)), request: Mutex::new(P::add(request)),
    })
}
unsafe extern "system" fn rs_get_content(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = d::<Response, 0>(o).content.lock().unwrap().out(); S_OK }
unsafe extern "system" fn rs_put_content(o: *mut Obj, v: *mut Obj) -> Hr { *d::<Response, 0>(o).content.lock().unwrap() = P::add(v); S_OK }
unsafe extern "system" fn rs_headers(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = d::<Response, 0>(o).headers.out(); S_OK }
unsafe extern "system" fn rs_success(o: *mut Obj, r: *mut u8) -> Hr { *r = (200..300).contains(&d::<Response, 0>(o).status.load(Ordering::Relaxed)) as u8; S_OK }
unsafe extern "system" fn rs_get_reason(o: *mut Obj, out: *mut *mut c_void) -> Hr { *out = hs(&d::<Response, 0>(o).reason.lock().unwrap()); S_OK }
unsafe extern "system" fn rs_put_reason(o: *mut Obj, v: *mut c_void) -> Hr { *d::<Response, 0>(o).reason.lock().unwrap() = hstring_to_string(v); S_OK }
unsafe extern "system" fn rs_get_request(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = d::<Response, 0>(o).request.lock().unwrap().out(); S_OK }
unsafe extern "system" fn rs_put_request(o: *mut Obj, v: *mut Obj) -> Hr { *d::<Response, 0>(o).request.lock().unwrap() = P::add(v); S_OK }
unsafe extern "system" fn rs_get_source(_: *mut Obj, v: *mut i32) -> Hr { *v = 2; S_OK }
unsafe extern "system" fn rs_put_any(_: *mut Obj, _v: i32) -> Hr { S_OK }
unsafe extern "system" fn rs_get_status(o: *mut Obj, v: *mut i32) -> Hr { *v = d::<Response, 0>(o).status.load(Ordering::Relaxed); S_OK }
unsafe extern "system" fn rs_put_status(o: *mut Obj, v: i32) -> Hr { d::<Response, 0>(o).status.store(v, Ordering::Relaxed); S_OK }
unsafe extern "system" fn rs_get_version(o: *mut Obj, v: *mut i32) -> Hr { *v = d::<Response, 0>(o).version.load(Ordering::Relaxed); S_OK }
unsafe extern "system" fn rs_put_version(o: *mut Obj, v: i32) -> Hr { d::<Response, 0>(o).version.store(v, Ordering::Relaxed); S_OK }
unsafe extern "system" fn rs_ensure(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    let s = d::<Response, 0>(o).status.load(Ordering::Relaxed);
    if !(200..300).contains(&s) { *out = std::ptr::null_mut(); return (0x8019_0000u32 | s as u32 & 0xffff) as i32; }
    c_addref::<Response, 0>(o);
    *out = o;
    S_OK
}
static RESPONSE_VT: Vtbl<21> = vt!(21, Response, 0; rs_get_content, rs_put_content, rs_headers, rs_success, rs_get_reason, rs_put_reason,
    rs_get_request, rs_put_request, rs_get_source, rs_put_any, rs_get_status, rs_put_status, rs_get_version, rs_put_version, rs_ensure);
static RESP_CLOSE_VT: Vtbl<7> = vt!(7, Response, 1; ok);
unsafe extern "system" fn rs_str(o: *mut Obj, out: *mut *mut c_void) -> Hr {
    let r = d::<Response, 2>(o);
    *out = hs(&format!("{} {}", r.status.load(Ordering::Relaxed), r.reason.lock().unwrap()));
    S_OK
}
static RESP_STR_VT: Vtbl<7> = vt!(7, Response, 2; rs_str);

enum Res { None, Obj(P), Str(String), U64(u64) }
struct OpSt { status: i32, hr: Hr, res: Res, done: P }
struct Op { id: u32, st: Mutex<OpSt> }
static OP_IIDS: [[(Guid, usize); 2]; 7] = [
    [(IID_OP_RESPONSE, 0), (IID_ASYNC_INFO, 1)], [(IID_OP_REQUEST_RESULT, 0), (IID_ASYNC_INFO, 1)], [(IID_OP_BUFFER, 0), (IID_ASYNC_INFO, 1)],
    [(IID_OP_STRING, 0), (IID_ASYNC_INFO, 1)], [(IID_OP_U64, 0), (IID_ASYNC_INFO, 1)],
    [(IID_OP_INPUT, 0), (IID_ASYNC_INFO, 1)], [(IID_OP_BUFFER_U32, 0), (IID_ASYNC_INFO, 1)],
];
unsafe fn new_op(iid: Guid) -> *mut Obj {
    static ID: AtomicU32 = AtomicU32::new(1);
    let iids = OP_IIDS.iter().find(|e| e[0].0 == iid).unwrap();
    make(T_OP, &[OP_VT.0.as_ptr(), INFO_VT.0.as_ptr()], iids, Op { id: ID.fetch_add(1, Ordering::Relaxed), st: Mutex::new(OpSt { status: 0, hr: S_OK, res: Res::None, done: P::null() }) })
}
unsafe fn done_op(iid: Guid, res: Res) -> *mut Obj { let o = new_op(iid); complete(o, Ok(res)); o }
unsafe fn complete(op: *mut Obj, r: Result<Res, Hr>) {
    let handler = {
        let mut st = d::<Op, 0>(op).st.lock().unwrap();
        if st.status != 0 { return; }
        match r { Ok(res) => { st.status = 1; st.res = res; } Err(hr) => { st.status = 3; st.hr = hr; } }
        std::mem::replace(&mut st.done, P::null())
    };
    if !handler.0.is_null() { invoke(handler.0, op); }
}
unsafe fn invoke(handler: *mut Obj, op: *mut Obj) {
    let status = d::<Op, 0>(op).st.lock().unwrap().status;
    slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, i32) -> Hr>(handler, 3)(handler, op, status);
}
unsafe extern "system" fn op_put_progress(_: *mut Obj, _h: *mut Obj) -> Hr { S_OK }
unsafe extern "system" fn op_get_null(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = std::ptr::null_mut(); S_OK }
unsafe extern "system" fn op_put_completed(o: *mut Obj, h: *mut Obj) -> Hr {
    if h.is_null() { return E_INVALIDARG; }
    {
        let mut st = d::<Op, 0>(o).st.lock().unwrap();
        if st.status == 0 { st.done = P::add(h); return S_OK; }
    }
    invoke(h, o);
    S_OK
}
unsafe extern "system" fn op_get_completed(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = d::<Op, 0>(o).st.lock().unwrap().done.out(); S_OK }
unsafe extern "system" fn op_results(o: *mut Obj, out: *mut c_void) -> Hr {
    let st = d::<Op, 0>(o).st.lock().unwrap();
    match st.status { 1 => {} 3 => return st.hr, 2 => return 0x8000_0013u32 as i32  , _ => return 0x8000_000Eu32 as i32 }
    match &st.res {
        Res::Obj(p) => *(out as *mut *mut Obj) = p.out(),
        Res::Str(s) => *(out as *mut *mut c_void) = hs(s),
        Res::U64(n) => *(out as *mut u64) = *n,
        Res::None => *(out as *mut usize) = 0,
    }
    S_OK
}
static OP_VT: Vtbl<11> = vt!(11, Op, 0; op_put_progress, op_get_null, op_put_completed, op_get_completed, op_results);
unsafe extern "system" fn info_id(o: *mut Obj, v: *mut u32) -> Hr { *v = d::<Op, 1>(o).id; S_OK }
unsafe extern "system" fn info_status(o: *mut Obj, v: *mut i32) -> Hr { *v = d::<Op, 1>(o).st.lock().unwrap().status; S_OK }
unsafe extern "system" fn info_error(o: *mut Obj, v: *mut Hr) -> Hr { let st = d::<Op, 1>(o).st.lock().unwrap(); *v = if st.status == 3 { st.hr } else { S_OK }; S_OK }
unsafe extern "system" fn info_cancel(o: *mut Obj) -> Hr {
    let handler = {
        let mut st = d::<Op, 1>(o).st.lock().unwrap();
        if st.status != 0 { return S_OK; }
        st.status = 2;
        crate::diag::trace(&format!("http: cancel op {}", d::<Op, 1>(o).id));
        std::mem::replace(&mut st.done, P::null())
    };
    if !handler.0.is_null() {
        let op = P::add(face(com::<Op, 1>(o), 0));
        std::thread::spawn(move || unsafe { mta(); invoke(handler.0, op.0); drop((handler, op)); });
    }
    S_OK
}
#[link(name = "ole32")] extern "system" { fn CoInitializeEx(r: *mut c_void, model: u32) -> Hr; }
unsafe fn mta() { CoInitializeEx(std::ptr::null_mut(), 0); }
static INFO_VT: Vtbl<11> = vt!(11, Op, 1; info_id, info_status, info_error, info_cancel, ok);

const F_REDIRECT: usize = 0; const F_UI: usize = 1; const F_DECOMPRESS: usize = 2; const F_MAXCONN: usize = 3;
const F_PROXY: usize = 4; const F_MAXVER: usize = 5; const F_COOKIES: usize = 6;
struct Filter { v: [AtomicI32; 7], cache: P }
static FILTER_IIDS: [(Guid, usize); 6] = [(IID_BPF, 0), (IID_FILTER, 1), (IID_CLOSABLE, 2), (IID_BPF2, 3), (IID_BPF3, 4), (IID_BPF4, 5)];
unsafe fn new_filter() -> *mut Obj {
    let cache = make(T_CACHE, &[CACHE_VT.0.as_ptr()], &CACHE_IIDS, [AtomicI32::new(0), AtomicI32::new(0)]);
    let v = [1, 1, 1, 6, 1, 3, 0].map(AtomicI32::new);
    make(T_FILTER, &[BPF_VT.0.as_ptr(), FILTER_VT.0.as_ptr(), FILTER_CLOSE_VT.0.as_ptr(), BPF2_VT.0.as_ptr(), BPF3_VT.0.as_ptr(), BPF4_VT.0.as_ptr()],
        &FILTER_IIDS, Filter { v, cache: P(cache) })
}
unsafe extern "system" fn fb_get<const K: usize, const I: usize>(o: *mut Obj, v: *mut u8) -> Hr { *v = d::<Filter, K>(o).v[I].load(Ordering::Relaxed) as u8; S_OK }
unsafe extern "system" fn fb_put<const K: usize, const I: usize>(o: *mut Obj, v: u8) -> Hr { d::<Filter, K>(o).v[I].store(v as i32, Ordering::Relaxed); S_OK }
unsafe extern "system" fn fi_get<const K: usize, const I: usize>(o: *mut Obj, v: *mut i32) -> Hr { *v = d::<Filter, K>(o).v[I].load(Ordering::Relaxed); S_OK }
unsafe extern "system" fn fi_put<const K: usize, const I: usize>(o: *mut Obj, v: i32) -> Hr { d::<Filter, K>(o).v[I].store(v, Ordering::Relaxed); S_OK }
unsafe extern "system" fn f_cache(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = d::<Filter, 0>(o).cache.out(); S_OK }
unsafe extern "system" fn f_put_obj(_: *mut Obj, _v: *mut Obj) -> Hr { S_OK }
unsafe extern "system" fn f_add_event(_: *mut Obj, _h: *mut Obj, t: *mut i64) -> Hr { *t = 1; S_OK }
unsafe extern "system" fn f_remove_event(_: *mut Obj, _t: i64) -> Hr { S_OK }
static BPF_VT: Vtbl<25> = vt!(25, Filter, 0;
    fb_get::<0, F_REDIRECT>, fb_put::<0, F_REDIRECT>, fb_get::<0, F_UI>, fb_put::<0, F_UI>, fb_get::<0, F_DECOMPRESS>, fb_put::<0, F_DECOMPRESS>,
    f_cache, f_cookie_manager, op_get_null, f_put_obj, nyi::<216>, fi_get::<0, F_MAXCONN>, fi_put::<0, F_MAXCONN>,
    op_get_null, f_put_obj, op_get_null, f_put_obj, fb_get::<0, F_PROXY>, fb_put::<0, F_PROXY>);
static BPF2_VT: Vtbl<8> = vt!(8, Filter, 3; fi_get::<3, F_MAXVER>, fi_put::<3, F_MAXVER>);
static BPF3_VT: Vtbl<8> = vt!(8, Filter, 4; fi_get::<4, F_COOKIES>, fi_put::<4, F_COOKIES>);
static BPF4_VT: Vtbl<9> = vt!(9, Filter, 5; f_add_event, f_remove_event, ok);
static FILTER_CLOSE_VT: Vtbl<7> = vt!(7, Filter, 2; ok);
static FILTER_VT: Vtbl<7> = vt!(7, Filter, 1; f_send);
static CACHE_IIDS: [(Guid, usize); 1] = [(IID_CACHE_CONTROL, 0)];
unsafe extern "system" fn cc_get<const I: usize>(o: *mut Obj, v: *mut i32) -> Hr { *v = d::<[AtomicI32; 2], 0>(o)[I].load(Ordering::Relaxed); S_OK }
unsafe extern "system" fn cc_put<const I: usize>(o: *mut Obj, v: i32) -> Hr { d::<[AtomicI32; 2], 0>(o)[I].store(v, Ordering::Relaxed); S_OK }
static CACHE_VT: Vtbl<10> = vt!(10, [AtomicI32; 2], 0; cc_get::<0>, cc_put::<0>, cc_get::<1>, cc_put::<1>);

#[derive(Clone)]
struct Outgoing { method: String, url: String, headers: Vec<(String, String)>, body: Vec<u8>, redirect: bool, decompress: bool, cookies: bool }
unsafe extern "system" fn f_send(o: *mut Obj, req: *mut Obj, out: *mut *mut Obj) -> Hr {
    *out = std::ptr::null_mut();
    let Some(r) = ours::<Request>(req, T_REQUEST) else { crate::diag::trace("http: SendRequestAsync with a foreign request"); return E_INVALIDARG };
    let f = d::<Filter, 1>(o);
    let mut headers = headers_list(r.headers.0);
    let content = r.content.lock().unwrap().0;
    let body = match ours::<Content>(content, T_CONTENT) {
        Some(c) => { headers.extend(headers_list(c.headers.0)); c.body.all().unwrap_or_default() }
        None if content.is_null() => Vec::new(),
        None => { crate::diag::trace("http: foreign request content"); return E_INVALIDARG }
    };
    let url = obj_string(r.uri.lock().unwrap().0, 6);
    if f.v[F_COOKIES].load(Ordering::Relaxed) != 1 && !headers.iter().any(|(n, _)| n.eq_ignore_ascii_case("Cookie")) {
        if let Some(c) = hc::parse_url(&url).and_then(|(_, host, _, path)| hc::cookie_header(&JAR.lock().unwrap(), &host, &path)) { headers.push(("Cookie".into(), c)); }
    }
    let s = Outgoing {
        method: obj_string(r.method.lock().unwrap().0, 6), url, headers, body,
        redirect: f.v[F_REDIRECT].load(Ordering::Relaxed) != 0, decompress: f.v[F_DECOMPRESS].load(Ordering::Relaxed) != 0,
        cookies: f.v[F_COOKIES].load(Ordering::Relaxed) != 1,
    };
    if s.body.is_empty() { crate::diag::trace(&format!("http: {} {}", s.method, s.url)); }
    else {
        let h = s.body.iter().fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3));
        crate::diag::trace(&format!("http: {} {} body {} bytes #{h:016x}", s.method, s.url, s.body.len()));
    }
    let op = new_op(IID_OP_RESPONSE);
    let (opp, reqp) = (P::add(op), P::add(req));
    std::thread::spawn(move || {
        let (opp, reqp) = (opp, reqp);
        mta();
        let r = transfer(&s, || unsafe { d::<Op, 0>(opp.0).st.lock().unwrap().status == 0 }).map(|t| {
            let (content_h, msg_h): (Vec<_>, Vec<_>) = t.headers.into_iter().partition(|(n, _)| hc::is_content_header(n));
            let version = match t.version.as_str() { "1.0" => 1, "2" | "2.0" => 3, _ => 2 };
            Res::Obj(P(new_response(t.status as i32, version, t.reason, new_content_body(t.body, content_h), msg_h, reqp.0)))
        });
        if let Err(hr) = r { crate::diag::trace(&format!("http: {} {} failed {hr:#x}", s.method, s.url)); }
        complete(opp.0, r);
    });
    *out = op;
    S_OK
}

const T_COOKIE: u32 = 26;
const T_COOKIE_MANAGER: u32 = 27;
const IID_COOKIE: Guid = g(0x1f5488e2, 0xcc2d, 0x4779, [0x86, 0xa7, 0x88, 0xf1, 0x06, 0x87, 0xd2, 0x49]);
const IID_COOKIE_FACTORY: Guid = g(0x6a0585a9, 0x931c, 0x4cd1, [0xa9, 0x6d, 0xc2, 0x17, 0x01, 0x78, 0x5c, 0x5f]);
const IID_COOKIE_MANAGER: Guid = g(0x7a431780, 0xcd4f, 0x4e57, [0xa8, 0x4a, 0x5b, 0x0a, 0x53, 0xd6, 0xbb, 0x96]);
static JAR: Mutex<Vec<hc::Cookie>> = Mutex::new(Vec::new());
struct Cookie { c: Mutex<hc::Cookie>, expires: Mutex<P>, flags: [AtomicI32; 2] }
static COOKIE_IIDS: [(Guid, usize); 2] = [(IID_COOKIE, 0), (IID_STRINGABLE, 1)];
unsafe fn ck(o: *mut Obj) -> std::sync::MutexGuard<'static, hc::Cookie> { d::<Cookie, 0>(o).c.lock().unwrap() }
unsafe extern "system" fn ck_name(o: *mut Obj, out: *mut *mut c_void) -> Hr { *out = hs(&ck(o).name); S_OK }
unsafe extern "system" fn ck_domain(o: *mut Obj, out: *mut *mut c_void) -> Hr { *out = hs(&ck(o).domain); S_OK }
unsafe extern "system" fn ck_path(o: *mut Obj, out: *mut *mut c_void) -> Hr { *out = hs(&ck(o).path); S_OK }
unsafe extern "system" fn ck_value(o: *mut Obj, out: *mut *mut c_void) -> Hr { *out = hs(&ck(o).value); S_OK }
unsafe extern "system" fn ck_put_value(o: *mut Obj, v: *mut c_void) -> Hr { ck(o).value = hstring_to_string(v); S_OK }
unsafe extern "system" fn ck_expires(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = d::<Cookie, 0>(o).expires.lock().unwrap().out(); S_OK }
unsafe extern "system" fn ck_put_expires(o: *mut Obj, v: *mut Obj) -> Hr { *d::<Cookie, 0>(o).expires.lock().unwrap() = P::add(v); S_OK }
unsafe extern "system" fn ck_flag<const I: usize>(o: *mut Obj, out: *mut u8) -> Hr { *out = d::<Cookie, 0>(o).flags[I].load(Ordering::Relaxed) as u8; S_OK }
unsafe extern "system" fn ck_put_flag<const I: usize>(o: *mut Obj, v: u8) -> Hr { d::<Cookie, 0>(o).flags[I].store(v as i32, Ordering::Relaxed); S_OK }
unsafe extern "system" fn ck_string(o: *mut Obj, out: *mut *mut c_void) -> Hr { let c = d::<Cookie, 1>(o).c.lock().unwrap(); *out = hs(&format!("{}={}", c.name, c.value)); S_OK }
static COOKIE_VT: Vtbl<17> = vt!(17, Cookie, 0; ck_name, ck_domain, ck_path, ck_expires, ck_put_expires, ck_flag::<0>, ck_put_flag::<0>, ck_flag::<1>, ck_put_flag::<1>, ck_value, ck_put_value);
static COOKIE_STR_VT: Vtbl<7> = vt!(7, Cookie, 1; ck_string);
unsafe extern "system" fn cookie_create(_: *mut Obj, name: *mut c_void, domain: *mut c_void, path: *mut c_void, out: *mut *mut Obj) -> Hr {
    let c = hc::Cookie { name: hstring_to_string(name), value: String::new(), domain: hstring_to_string(domain), path: hstring_to_string(path) };
    *out = make(T_COOKIE, &[COOKIE_VT.0.as_ptr(), COOKIE_STR_VT.0.as_ptr()], &COOKIE_IIDS, Cookie { c: Mutex::new(c), expires: Mutex::new(P(std::ptr::null_mut())), flags: [AtomicI32::new(0), AtomicI32::new(0)] });
    S_OK
}
static COOKIE_F1: Vtbl<7> = fvt!(7, 1; cookie_create);
struct CookieManager;
static COOKIE_MANAGER_IIDS: [(Guid, usize); 1] = [(IID_COOKIE_MANAGER, 0)];
unsafe extern "system" fn cm_set(_: *mut Obj, cookie: *mut Obj, out: *mut u8) -> Hr {
    let Some(c) = ours::<Cookie>(cookie, T_COOKIE) else { return E_INVALIDARG };
    let c = c.c.lock().unwrap().clone();
    let mut jar = JAR.lock().unwrap();
    let before = jar.len();
    jar.retain(|k| !(k.name == c.name && k.domain == c.domain && k.path == c.path));
    let replaced = jar.len() != before;
    crate::diag::trace(&format!("http: cookie {} for {}{}", c.name, c.domain, c.path));
    jar.push(c);
    if !out.is_null() { *out = replaced as u8; }
    S_OK
}
unsafe extern "system" fn cm_set_third(o: *mut Obj, cookie: *mut Obj, _third: u8, out: *mut u8) -> Hr { cm_set(o, cookie, out) }
unsafe extern "system" fn cm_delete(_: *mut Obj, cookie: *mut Obj) -> Hr {
    let Some(c) = ours::<Cookie>(cookie, T_COOKIE) else { return E_INVALIDARG };
    let c = c.c.lock().unwrap().clone();
    JAR.lock().unwrap().retain(|k| !(k.name == c.name && k.domain == c.domain && k.path == c.path));
    S_OK
}
static COOKIE_MANAGER_VT: Vtbl<10> = vt!(10, CookieManager, 0; cm_set, cm_set_third, cm_delete, nyi::<2709>);
unsafe extern "system" fn f_cookie_manager(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = make(T_COOKIE_MANAGER, &[COOKIE_MANAGER_VT.0.as_ptr()], &COOKIE_MANAGER_IIDS, CookieManager); S_OK }

struct Transfer { status: u16, version: String, reason: String, headers: Vec<(String, String)>, body: Arc<hc::Body> }
#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> *mut c_void;
    fn WinHttpConnect(s: *mut c_void, host: *const u16, port: u16, r: u32) -> *mut c_void;
    fn WinHttpOpenRequest(c: *mut c_void, verb: *const u16, path: *const u16, ver: *const u16, referrer: *const u16, accept: *const *const u16, flags: u32) -> *mut c_void;
    fn WinHttpSetOption(h: *mut c_void, opt: u32, buf: *const c_void, len: u32) -> i32;
    fn WinHttpSetTimeouts(h: *mut c_void, resolve: i32, connect: i32, send: i32, receive: i32) -> i32;
    fn WinHttpAddRequestHeaders(h: *mut c_void, hdr: *const u16, len: u32, flags: u32) -> i32;
    fn WinHttpSendRequest(h: *mut c_void, hdr: *const u16, hlen: u32, opt: *const c_void, olen: u32, total: u32, ctx: usize) -> i32;
    fn WinHttpReceiveResponse(h: *mut c_void, r: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(h: *mut c_void, level: u32, name: *const u16, buf: *mut c_void, len: *mut u32, idx: *mut u32) -> i32;
    fn WinHttpQueryDataAvailable(h: *mut c_void, n: *mut u32) -> i32;
    fn WinHttpReadData(h: *mut c_void, buf: *mut c_void, n: u32, read: *mut u32) -> i32;
    fn WinHttpCloseHandle(h: *mut c_void) -> i32;
}
extern "system" { fn GetLastError() -> u32; }
fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
struct H(*mut c_void);
unsafe impl Send for H {}
impl Drop for H { fn drop(&mut self) { if !self.0.is_null() { unsafe { WinHttpCloseHandle(self.0); } } } }
unsafe fn last_hr() -> Hr { (0x8007_0000u32 | GetLastError() & 0xffff) as i32 }

type Opened = (H, H, (String, u16, String, Vec<(String, String)>));
const CONNECT_MS: i32 = 4_000;
const HANDSHAKE_MS: u64 = 6_000;
const SEND_MS: i32 = 30_000;
const RECEIVE_MS: i32 = 30_000;
const STALL_MS: i32 = 10_000;

// Wine tries one address of the server for 20 s and gives up; the player is silent for as long. A GET without a body can be sent
// again without harm, so its tries are short, each looks the name up anew, and together they take no longer than the one try did.
unsafe fn open(s: &Outgoing, wanted: impl Fn() -> bool) -> Result<Opened, Hr> {
    let get = s.method == "GET" && s.body.is_empty();
    let start = std::time::Instant::now();
    let mut tries = 0;
    loop {
        let t = std::time::Instant::now();
        let handshake = if tries == 0 { HANDSHAKE_MS } else { 21_000u64.saturating_sub(start.elapsed().as_millis() as u64).max(HANDSHAKE_MS) };
        let r = open_once(s, get.then_some(handshake as u32));
        let Err(hr) = r else { return r };
        tries += 1;
        if !get || !wanted() || !hc::send_again(hr, tries, t.elapsed().as_millis() as u64, start.elapsed().as_millis() as u64) { return Err(hr); }
        crate::diag::trace(&format!("http: GET {} no answer ({hr:#x}), try {} after {:.1} s", s.url.split('?').next().unwrap_or(""), tries + 1, start.elapsed().as_secs_f32()));
    }
}
unsafe fn open_once(s: &Outgoing, handshake: Option<u32>) -> Result<Opened, Hr> {
    static SESSION: OnceLock<usize> = OnceLock::new();
    let session = *SESSION.get_or_init(|| WinHttpOpen(w("Mozilla/5.0").as_ptr(), 0, std::ptr::null(), std::ptr::null(), 0) as usize) as *mut c_void;
    if session.is_null() { return Err(last_hr()); }
    let (https, host, port, path) = hc::parse_url(&s.url).ok_or(E_INVALIDARG)?;
    let conn = H(WinHttpConnect(session, w(&host).as_ptr(), port, 0));
    if conn.0.is_null() { return Err(last_hr()); }
    let req = H(WinHttpOpenRequest(conn.0, w(&s.method).as_ptr(), w(&path).as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null(), if https { 0x0080_0000 } else { 0 }));
    if req.0.is_null() { return Err(last_hr()); }
    let disable: u32 = if s.redirect { 0 } else { 2 } | if s.cookies { 0 } else { 1 };
    if disable != 0 { WinHttpSetOption(req.0, 63, &disable as *const u32 as *const c_void, 4); }
    let hdrs: String = s.headers.iter()
        .filter(|(n, _)| !n.eq_ignore_ascii_case("Host") && !n.eq_ignore_ascii_case("Content-Length") && !(s.decompress && n.eq_ignore_ascii_case("Accept-Encoding")))
        .map(|(n, v)| format!("{n}: {v}\r\n")).collect();
    if !hdrs.is_empty() && WinHttpAddRequestHeaders(req.0, w(&hdrs).as_ptr(), u32::MAX, 0x2000_0000 | 0x8000_0000) == 0 { return Err(last_hr()); }
    // The limit for the response also holds for each answer of the TLS handshake, which is part of sending.
    let limit = |ms: u32| WinHttpSetOption(req.0, 7, &ms as *const u32 as *const c_void, 4);
    if let Some(ms) = handshake { WinHttpSetTimeouts(req.0, 0, CONNECT_MS, SEND_MS, RECEIVE_MS); limit(ms); }
    let n = s.body.len() as u32;
    if WinHttpSendRequest(req.0, std::ptr::null(), 0, s.body.as_ptr() as *const c_void, n, n, 0) == 0 { return Err(last_hr()); }
    if handshake.is_some() { limit(u32::MAX); } // Wine's default, 21 s
    if WinHttpReceiveResponse(req.0, std::ptr::null_mut()) == 0 { return Err(last_hr()); }
    let mut len = 0u32;
    WinHttpQueryHeaders(req.0, 22, std::ptr::null(), std::ptr::null_mut(), &mut len, std::ptr::null_mut());
    let mut raw = vec![0u16; len as usize / 2 + 1];
    if WinHttpQueryHeaders(req.0, 22, std::ptr::null(), raw.as_mut_ptr() as *mut c_void, &mut len, std::ptr::null_mut()) == 0 { return Err(last_hr()); }
    Ok((conn, req, hc::parse_raw_headers(&String::from_utf16_lossy(&raw[..len as usize / 2]))))
}
unsafe fn read_body(req: &H, b: &Arc<hc::Body>, label: &str) -> Hr {
    let mut buf = vec![0u8; 1 << 16];
    loop {
        if Arc::strong_count(b) == 1 { return ABORTED; }
        let mut avail = 0u32;
        if WinHttpQueryDataAvailable(req.0, &mut avail) == 0 { return last_hr(); }
        if avail == 0 { return 0; }
        let mut read = 0u32;
        if WinHttpReadData(req.0, buf.as_mut_ptr() as *mut c_void, avail.min(buf.len() as u32), &mut read) == 0 { return last_hr(); }
        if read == 0 { return 0; }
        b.push(&buf[..read as usize]);
        if b.len() >> 20 != (b.len() - read as usize) >> 20 { crate::diag::trace(&format!("http: {label} ... {} MB", b.len() >> 20)); }
    }
}
const ABORTED: Hr = 0x8000_4004u32 as i32;
const CONNECTION_LOST: Hr = 0x8007_2EFEu32 as i32;

/// The speed of the connection as downloads of 1 MB and more showed it, kept for the next start (see httpcore::lossless_first).
fn speed_file() -> Option<std::path::PathBuf> { Some(std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Packages").join("AppleInc.AppleMusicWin_nzyj5cx40ttqa").join("Settings").join("amshim-speed.txt")) }
fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn measured(bytes: usize, since: std::time::Instant) {
    let us = since.elapsed().as_micros().max(1) as u64;
    if bytes >= 1 << 20 { if let Some(f) = speed_file() { let _ = std::fs::write(f, format!("{} {}\n", bytes as u64 * 8_000_000 / us, now())); } }
}
fn reorder(list: Arc<hc::Body>) -> Arc<hc::Body> {
    let Some(speed) = speed_file().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| hc::parse_speed(&t, now())) else { return list };
    let Some(new) = list.all().ok().and_then(|b| hc::lossless_first(std::str::from_utf8(&b).ok()?, speed)) else { return list };
    crate::diag::trace(&format!("http: lossless streams first, the connection was measured at {speed} bit/s"));
    Arc::new(hc::Body::full(new.into_bytes()))
}

// A body that can go on from the same byte is not waited for as long as one that cannot.
unsafe fn stall_limit(req: &H, status: u16, headers: &[(String, String)]) {
    if hc::can_go_on(status, headers) { WinHttpSetTimeouts(req.0, 0, CONNECT_MS, SEND_MS, STALL_MS); }
}

unsafe fn transfer(s: &Outgoing, wanted: impl Fn() -> bool) -> Result<Transfer, Hr> {
    let start = std::time::Instant::now();
    let (conn, req, (version, status, reason, headers)) = open(s, wanted)?;
    let range = hc::get(&s.headers, "Range").unwrap_or_default();
    if status != 200 || s.method != "GET" || s.url.contains("streamingaudio") { crate::diag::trace(&format!("http: {} {} headers {status} range [{range}] len {:?}", s.method, s.url.split('?').next().unwrap_or(""), hc::get(&headers, "Content-Length"))); }
    let body = Arc::new(hc::Body::new());
    let (b, label) = (body.clone(), format!("{} {} -> {status}", s.method, s.url));
    let list = status == 200 && s.method == "GET" && s.url.split('?').next().is_some_and(|u| u.ends_with(".m3u8"));
    let again = if s.method == "GET" && s.body.is_empty() { Some((s.clone(), headers.clone())) } else { None };
    if again.is_some() { stall_limit(&req, status, &headers); }
    std::thread::spawn(move || unsafe {
        let mut link = (req, conn);
        let (mut tries, mut whole, mut had, mut all) = (0, true, 0, 0);
        let err = 'body: loop {
            let mut err = read_body(&link.0, &b, &label);
            if err == ABORTED { break err; }
            // A connection that breaks off goes on from the same byte. The player would otherwise drop to a lower quality, and its way back up can end the song.
            let Some((s, headers)) = &again else { break err };
            let Some((first, last, size)) = hc::missing_part(status, headers, b.len() as u64) else { break err };
            if err >= 0 { err = CONNECTION_LOST; }
            whole = false;
            // Four tries without progress end it. A line that keeps stopping but moves on gets there.
            if b.len() >= had + (64 << 10) { (tries, had) = (0, b.len()); }
            let mut s = s.clone();
            hc::set(&mut s.headers, "Range", &format!("bytes={first}-{last}"));
            loop {
                (tries, all) = (tries + 1, all + 1);
                if tries > 4 || Arc::strong_count(&b) == 1 { break 'body err; }
                crate::diag::trace(&format!("http: {label} broke off after {} bytes ({err:#x}), try {tries} from {first}", b.len()));
                std::thread::sleep(std::time::Duration::from_millis([if all > 1 { 250 } else { 0 }, 500, 1000, 2000][tries - 1]));
                let Ok((conn, req, (_, status, _, h))) = open(&s, || Arc::strong_count(&b) > 1) else { continue };
                if status == 206 && hc::get(&h, "Content-Encoding").is_none() && hc::get(&h, "Content-Range").and_then(hc::parse_content_range).is_some_and(|(_, r, n)| r == Some((first, last)) && n == Some(size)) { stall_limit(&req, status, &h); link = (req, conn); break; }
                crate::diag::trace(&format!("http: {label} cannot go on, the server answers {status}"));
                break 'body err;
            }
        };
        drop(link);
        if err >= 0 && whole { measured(b.len(), start); }
        b.finish(err);
        crate::diag::trace(&format!("http: {label} ({} bytes{})", b.len(), if err < 0 { format!(", failed {err:#x}") } else { String::new() }));
        if let (Some(d), Ok(all)) = (std::env::var_os("AMSHIM_HTTPDUMP"), b.all()) {
            static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let _ = std::fs::write(std::path::Path::new(&d).join(format!("{}-{n}.body", std::process::id())), &all);
        }
    });
    Ok(Transfer { status, version, reason, headers, body: if list { reorder(body) } else { body } })
}

struct Client { filter: P, headers: P }
static CLIENT_IIDS: [(Guid, usize); 3] = [(IID_CLIENT, 0), (IID_CLOSABLE, 1), (IID_CLIENT2, 2)];
unsafe fn new_client(filter: *mut Obj) -> *mut Obj {
    let f = if filter.is_null() { P(new_filter()) } else { P::add(filter) };
    let fi = qi(f.0, &IID_FILTER);
    if fi.is_null() { return std::ptr::null_mut(); }
    make(T_CLIENT, &[CLIENT_VT.0.as_ptr(), CLIENT_CLOSE_VT.0.as_ptr(), CLIENT2_VT.0.as_ptr()], &CLIENT_IIDS, Client { filter: P(fi), headers: P(new_headers(0, Vec::new())) })
}
unsafe fn client_send(o: *mut Obj, req: *mut Obj, out: *mut *mut Obj) -> Hr {
    let c = d::<Client, 0>(o);
    if let Some(h) = ours::<Request>(req, T_REQUEST).and_then(|r| ours::<Headers>(r.headers.0, T_HEADERS)) {
        let mut l = h.list.lock().unwrap();
        for (n, v) in headers_list(c.headers.0) { if hc::get(&l, &n).is_none() { l.push((n, v)); } }
    }
    slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *mut *mut Obj) -> Hr>(c.filter.0, 6)(c.filter.0, req, out)
}
unsafe fn client_simple(o: *mut Obj, method: &str, uri: *mut Obj, content: *mut Obj, out: *mut *mut Obj) -> Hr {
    let m = P(new_method(method));
    let req = P(new_request(m.0, uri));
    if !content.is_null() { rq_put_content(req.0, content); }
    client_send(o, req.0, out)
}
unsafe extern "system" fn cl_delete(o: *mut Obj, uri: *mut Obj, out: *mut *mut Obj) -> Hr { client_simple(o, "DELETE", uri, std::ptr::null_mut(), out) }
unsafe extern "system" fn cl_get(o: *mut Obj, uri: *mut Obj, out: *mut *mut Obj) -> Hr { client_simple(o, "GET", uri, std::ptr::null_mut(), out) }
unsafe extern "system" fn cl_get_opt(o: *mut Obj, uri: *mut Obj, _opt: i32, out: *mut *mut Obj) -> Hr { cl_get(o, uri, out) }
unsafe extern "system" fn cl_post(o: *mut Obj, uri: *mut Obj, content: *mut Obj, out: *mut *mut Obj) -> Hr { client_simple(o, "POST", uri, content, out) }
unsafe extern "system" fn cl_put(o: *mut Obj, uri: *mut Obj, content: *mut Obj, out: *mut *mut Obj) -> Hr { client_simple(o, "PUT", uri, content, out) }
unsafe extern "system" fn cl_send(o: *mut Obj, req: *mut Obj, out: *mut *mut Obj) -> Hr { client_send(o, req, out) }
unsafe extern "system" fn cl_send_opt(o: *mut Obj, req: *mut Obj, _opt: i32, out: *mut *mut Obj) -> Hr { client_send(o, req, out) }
unsafe extern "system" fn cl_headers(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = d::<Client, 0>(o).headers.out(); S_OK }
static CLIENT_VT: Vtbl<17> = vt!(17, Client, 0; cl_delete, cl_get, cl_get_opt, nyi::<109>, nyi::<110>, nyi::<111>, cl_post, cl_put, cl_send, cl_send_opt, cl_headers);
static CLIENT_CLOSE_VT: Vtbl<7> = vt!(7, Client, 1; ok);
const T_RESULT: u32 = 18; const T_DONE: u32 = 19;
struct ReqResult { err: Hr, req: P, resp: P }
static RESULT_IIDS: [(Guid, usize); 2] = [(IID_REQUEST_RESULT, 0), (IID_CLOSABLE, 1)];
unsafe extern "system" fn rr_error(o: *mut Obj, v: *mut Hr) -> Hr { *v = d::<ReqResult, 0>(o).err; S_OK }
unsafe extern "system" fn rr_request(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = d::<ReqResult, 0>(o).req.out(); S_OK }
unsafe extern "system" fn rr_response(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = d::<ReqResult, 0>(o).resp.out(); S_OK }
unsafe extern "system" fn rr_ok(o: *mut Obj, v: *mut u8) -> Hr { *v = (d::<ReqResult, 0>(o).err >= 0) as u8; S_OK }
static RESULT_VT: Vtbl<10> = vt!(10, ReqResult, 0; rr_error, rr_request, rr_response, rr_ok);
static RESULT_CLOSE_VT: Vtbl<7> = vt!(7, ReqResult, 1; ok);
struct Done { outer: P, req: P }
static DONE_IIDS: [(Guid, usize); 1] = [(IID_RESPONSE_DONE, 0)];
unsafe extern "system" fn done_invoke(o: *mut Obj, inner: *mut Obj, status: i32) -> Hr {
    let dn = d::<Done, 0>(o);
    let (mut resp, mut err) = (std::ptr::null_mut(), S_OK);
    if status == 1 {
        err = slot::<unsafe extern "system" fn(*mut Obj, *mut *mut Obj) -> Hr>(inner, 10)(inner, &mut resp);
    } else {
        let info = qi(inner, &IID_ASYNC_INFO);
        if !info.is_null() { slot::<unsafe extern "system" fn(*mut Obj, *mut Hr) -> Hr>(info, 8)(info, &mut err); release(info); }
        if err >= 0 { err = 0x8000_4004u32 as i32; }
    }
    let r = make(T_RESULT, &[RESULT_VT.0.as_ptr(), RESULT_CLOSE_VT.0.as_ptr()], &RESULT_IIDS, ReqResult { err, req: P::add(dn.req.0), resp: P(resp) });
    complete(dn.outer.0, Ok(Res::Obj(P(r))));
    S_OK
}
static DONE_VT: Vtbl<4> = Vtbl([c_qi::<Done, 0> as *const (), c_addref::<Done, 0> as *const (), c_release::<Done, 0> as *const (), done_invoke as *const ()]);
unsafe fn client_try_send(o: *mut Obj, req: *mut Obj, out: *mut *mut Obj) -> Hr {
    let outer = new_op(IID_OP_REQUEST_RESULT);
    let mut inner = std::ptr::null_mut();
    let hr = client_send(face(com::<Client, 2>(o), 0), req, &mut inner);
    let done = P(make(T_DONE, &[DONE_VT.0.as_ptr()], &DONE_IIDS, Done { outer: P::add(outer), req: P::add(req) }));
    if hr < 0 || inner.is_null() {
        let r = make(T_RESULT, &[RESULT_VT.0.as_ptr(), RESULT_CLOSE_VT.0.as_ptr()], &RESULT_IIDS, ReqResult { err: if hr < 0 { hr } else { E_FAIL }, req: P::add(req), resp: P::null() });
        complete(outer, Ok(Res::Obj(P(r))));
    } else {
        slot::<unsafe extern "system" fn(*mut Obj, *mut Obj) -> Hr>(inner, 8)(inner, done.0);
        release(inner);
    }
    *out = outer;
    S_OK
}
unsafe extern "system" fn cl2_try_send(o: *mut Obj, req: *mut Obj, out: *mut *mut Obj) -> Hr { client_try_send(o, req, out) }
unsafe extern "system" fn cl2_try_send_opt(o: *mut Obj, req: *mut Obj, _opt: i32, out: *mut *mut Obj) -> Hr { client_try_send(o, req, out) }
static CLIENT2_VT: Vtbl<16> = vt!(16, Client, 2; nyi::<156>, nyi::<157>, nyi::<158>, nyi::<159>, nyi::<160>, nyi::<161>, nyi::<162>, nyi::<163>, cl2_try_send, cl2_try_send_opt);

pub(crate) struct Factory;
pub(crate) unsafe fn static_factory(cell: &'static OnceLock<usize>, vts: &[*const *const ()], iids: &'static [(Guid, usize)]) -> *mut Obj {
    let f = *cell.get_or_init(|| make(T_FACTORY, vts, iids, Factory) as usize) as *mut Obj;
    c_addref::<Factory, 0>(f);
    f
}
macro_rules! fvt { ($n:literal, $k:literal; $($f:expr),*) => { vt!($n, Factory, $k; $($f),*) }; }
pub(crate) use fvt;

unsafe extern "system" fn act_none(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = std::ptr::null_mut(); E_NOTIMPL }
unsafe extern "system" fn act_client(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = new_client(std::ptr::null_mut()); if (*out).is_null() { E_FAIL } else { S_OK } }
unsafe extern "system" fn client_create(_: *mut Obj, filter: *mut Obj, out: *mut *mut Obj) -> Hr { *out = new_client(filter); if (*out).is_null() { E_INVALIDARG } else { S_OK } }
unsafe extern "system" fn act_filter(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = new_filter(); S_OK }
unsafe extern "system" fn filter_for_user(_: *mut Obj, _user: *mut Obj, out: *mut *mut Obj) -> Hr { *out = new_filter(); S_OK }
unsafe extern "system" fn act_request(_: *mut Obj, out: *mut *mut Obj) -> Hr { let m = P(new_method("GET")); *out = new_request(m.0, std::ptr::null_mut()); S_OK }
unsafe extern "system" fn request_create(_: *mut Obj, m: *mut Obj, uri: *mut Obj, out: *mut *mut Obj) -> Hr { *out = new_request(m, uri); S_OK }
unsafe extern "system" fn act_response(_: *mut Obj, out: *mut *mut Obj) -> Hr { response_create(std::ptr::null_mut(), 200, out) }
unsafe extern "system" fn response_create(_: *mut Obj, status: i32, out: *mut *mut Obj) -> Hr {
    *out = new_response(status, 2, String::new(), new_content(Vec::new(), Vec::new()), Vec::new(), std::ptr::null_mut());
    S_OK
}
unsafe extern "system" fn method_create(_: *mut Obj, m: *mut c_void, out: *mut *mut Obj) -> Hr { *out = new_method(&hstring_to_string(m)); S_OK }
unsafe extern "system" fn method_static<const I: usize>(_: *mut Obj, out: *mut *mut Obj) -> Hr {
    *out = new_method(["DELETE", "GET", "HEAD", "OPTIONS", "PATCH", "POST", "PUT"][I]);
    S_OK
}
unsafe extern "system" fn buffer_content(_: *mut Obj, b: *mut Obj, out: *mut *mut Obj) -> Hr {
    *out = new_content(crate::crypto::read_buffer(b).unwrap_or_default(), Vec::new());
    S_OK
}
unsafe extern "system" fn buffer_content_range(_: *mut Obj, b: *mut Obj, off: u32, n: u32, out: *mut *mut Obj) -> Hr {
    let all = crate::crypto::read_buffer(b).unwrap_or_default();
    let (s, e) = ((off as usize).min(all.len()), (off as usize + n as usize).min(all.len()));
    *out = new_content(all[s..e].to_vec(), Vec::new());
    S_OK
}
unsafe extern "system" fn act_content_headers(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = new_headers(2, Vec::new()); S_OK }
unsafe extern "system" fn media_create(_: *mut Obj, s: *mut c_void, out: *mut *mut Obj) -> Hr { *out = new_media(&hstring_to_string(s)); S_OK }
unsafe extern "system" fn media_try_parse(_: *mut Obj, s: *mut c_void, out: *mut *mut Obj, r: *mut u8) -> Hr { *out = new_media(&hstring_to_string(s)); *r = 1; S_OK }
unsafe extern "system" fn cred_scheme(_: *mut Obj, s: *mut c_void, out: *mut *mut Obj) -> Hr { *out = new_cred(hstring_to_string(s), String::new()); S_OK }
unsafe extern "system" fn cred_scheme_token(_: *mut Obj, s: *mut c_void, t: *mut c_void, out: *mut *mut Obj) -> Hr { *out = new_cred(hstring_to_string(s), hstring_to_string(t)); S_OK }
unsafe extern "system" fn cred_parse(_: *mut Obj, s: *mut c_void, out: *mut *mut Obj) -> Hr {
    let s = hstring_to_string(s);
    let (a, b) = s.split_once(' ').unwrap_or((&s, ""));
    *out = new_cred(a.to_string(), b.trim().to_string());
    S_OK
}
unsafe extern "system" fn cred_try_parse(o: *mut Obj, s: *mut c_void, out: *mut *mut Obj, r: *mut u8) -> Hr { cred_parse(o, s, out); *r = 1; S_OK }

static CLIENT_F0: Vtbl<7> = fvt!(7, 0; act_client);
static CLIENT_F1: Vtbl<7> = fvt!(7, 1; client_create);
static FILTER_F0: Vtbl<7> = fvt!(7, 0; act_filter);
static FILTER_F1: Vtbl<7> = fvt!(7, 1; filter_for_user);
static REQUEST_F0: Vtbl<7> = fvt!(7, 0; act_request);
static REQUEST_F1: Vtbl<7> = fvt!(7, 1; request_create);
static RESPONSE_F0: Vtbl<7> = fvt!(7, 0; act_response);
static RESPONSE_F1: Vtbl<7> = fvt!(7, 1; response_create);
static NONE_F0: Vtbl<7> = fvt!(7, 0; act_none);
static METHOD_F1: Vtbl<7> = fvt!(7, 1; method_create);
static METHOD_F2: Vtbl<13> = fvt!(13, 2; method_static::<0>, method_static::<1>, method_static::<2>, method_static::<3>, method_static::<4>, method_static::<5>, method_static::<6>);
static BUFFER_F1: Vtbl<8> = fvt!(8, 1; buffer_content, buffer_content_range);
static CHEADERS_F0: Vtbl<7> = fvt!(7, 0; act_content_headers);
static MEDIA_F1: Vtbl<7> = fvt!(7, 1; media_create);
static MEDIA_F2: Vtbl<8> = fvt!(8, 2; media_create, media_try_parse);
static CRED_F1: Vtbl<8> = fvt!(8, 1; cred_scheme, cred_scheme_token);
static CRED_F2: Vtbl<8> = fvt!(8, 2; cred_parse, cred_try_parse);

const IID_URI: Guid = g(0x9e365e57, 0x48b2, 0x4160, [0x95, 0x6f, 0xc7, 0x38, 0x51, 0x20, 0xbb, 0xfc]);
const IID_URI_FACTORY: Guid = g(0x44a9796f, 0x723e, 0x4fdf, [0xa2, 0x18, 0x03, 0x3e, 0x75, 0xb0, 0xc0, 0x84]);
const IID_URI_CANON: Guid = g(0x758d9661, 0x221c, 0x480f, [0xa3, 0x39, 0x50, 0x65, 0x66, 0x73, 0xf4, 0x6f]);
unsafe fn uri_slot_string(o: *mut Obj, n: usize, out: *mut *mut c_void) -> Hr {
    let u = qi(crate::extend::outer(o), &IID_URI);
    if u.is_null() { *out = std::ptr::null_mut(); return E_NOINTERFACE; }
    let hr = slot::<unsafe extern "system" fn(*mut Obj, *mut *mut c_void) -> Hr>(u, n)(u, out);
    release(u);
    hr
}
unsafe extern "system" fn uri_canonical(o: *mut Obj, out: *mut *mut c_void) -> Hr { uri_slot_string(o, 6, out) }
unsafe extern "system" fn uri_display_iri(o: *mut Obj, out: *mut *mut c_void) -> Hr { uri_slot_string(o, 7, out) }
static URI_CANON_VT: Vtbl<8> = Vtbl([
    crate::extend::t_qi::<0> as *const (), crate::extend::t_addref::<0> as *const (), crate::extend::t_release::<0> as *const (),
    getiids as *const (), getname as *const (), gettrust as *const (), uri_canonical as *const (), uri_display_iri as *const (),
]);
static URI_STR_VT: Vtbl<7> = Vtbl([
    crate::extend::t_qi::<0> as *const (), crate::extend::t_addref::<0> as *const (), crate::extend::t_release::<0> as *const (),
    getiids as *const (), getname as *const (), gettrust as *const (), uri_canonical as *const (),
]);
unsafe extern "system" fn uri_suspicious(_: *mut Obj, out: *mut u8) -> Hr { *out = 0; S_OK }
unsafe fn extend_uri() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        #[link(name = "runtimeobject")]
        extern "system" { fn RoGetActivationFactory(c: *mut c_void, iid: *const Guid, out: *mut *mut Obj) -> Hr; }
        let mut f = std::ptr::null_mut();
        if RoGetActivationFactory(HString::new("Windows.Foundation.Uri").0, &IID_URI_FACTORY, &mut f) < 0 || f.is_null() { return; }
        let mut u = std::ptr::null_mut();
        if slot::<unsafe extern "system" fn(*mut Obj, *mut c_void, *mut *mut Obj) -> Hr>(f, 6)(f, HString::new("http://localhost/").0, &mut u) >= 0 && !u.is_null() {
            crate::extend::add_interface(u, &[IID_URI], IID_URI_CANON, &URI_CANON_VT.0);
            crate::extend::add_interface(u, &[IID_URI], IID_STRINGABLE, &URI_STR_VT.0);
            patch_vtbl(u, 20, uri_suspicious as *const ());
            release(u);
        }
        release(f);
    });
}

pub unsafe fn factory(class: &str) -> *mut Obj {
    extend_uri();
    macro_rules! fac { ($vts:expr, $iids:expr) => {{ static C: OnceLock<usize> = OnceLock::new(); static I: &[(Guid, usize)] = $iids; static_factory(&C, $vts, I) }}; }
    match class {
        "Windows.Web.Http.HttpClient" => fac!(&[CLIENT_F0.0.as_ptr(), CLIENT_F1.0.as_ptr()], &[(IID_IACTIVATIONFACTORY, 0), (IID_CLIENT_FACTORY, 1)]),
        "Windows.Web.Http.Filters.HttpBaseProtocolFilter" => fac!(&[FILTER_F0.0.as_ptr(), FILTER_F1.0.as_ptr()], &[(IID_IACTIVATIONFACTORY, 0), (IID_BPF_STATICS, 1)]),
        "Windows.Web.Http.HttpRequestMessage" => fac!(&[REQUEST_F0.0.as_ptr(), REQUEST_F1.0.as_ptr()], &[(IID_IACTIVATIONFACTORY, 0), (IID_REQUEST_FACTORY, 1)]),
        "Windows.Web.Http.HttpResponseMessage" => fac!(&[RESPONSE_F0.0.as_ptr(), RESPONSE_F1.0.as_ptr()], &[(IID_IACTIVATIONFACTORY, 0), (IID_RESPONSE_FACTORY, 1)]),
        "Windows.Web.Http.HttpMethod" => fac!(&[NONE_F0.0.as_ptr(), METHOD_F1.0.as_ptr(), METHOD_F2.0.as_ptr()], &[(IID_IACTIVATIONFACTORY, 0), (IID_METHOD_FACTORY, 1), (IID_METHOD_STATICS, 2)]),
        "Windows.Web.Http.HttpCookie" => fac!(&[NONE_F0.0.as_ptr(), COOKIE_F1.0.as_ptr()], &[(IID_IACTIVATIONFACTORY, 0), (IID_COOKIE_FACTORY, 1)]),
        "Windows.Web.Http.HttpBufferContent" => fac!(&[NONE_F0.0.as_ptr(), BUFFER_F1.0.as_ptr()], &[(IID_IACTIVATIONFACTORY, 0), (IID_BUFFER_CONTENT_FACTORY, 1)]),
        "Windows.Web.Http.Headers.HttpContentHeaderCollection" => fac!(&[CHEADERS_F0.0.as_ptr()], &[(IID_IACTIVATIONFACTORY, 0)]),
        "Windows.Web.Http.Headers.HttpMediaTypeHeaderValue" => fac!(&[NONE_F0.0.as_ptr(), MEDIA_F1.0.as_ptr(), MEDIA_F2.0.as_ptr()], &[(IID_IACTIVATIONFACTORY, 0), (IID_MEDIA_FACTORY, 1), (IID_MEDIA_STATICS, 2)]),
        "Windows.Web.Http.Headers.HttpCredentialsHeaderValue" => fac!(&[NONE_F0.0.as_ptr(), CRED_F1.0.as_ptr(), CRED_F2.0.as_ptr()], &[(IID_IACTIVATIONFACTORY, 0), (IID_CRED_FACTORY, 1), (IID_CRED_STATICS, 2)]),
        _ => std::ptr::null_mut(),
    }
}
