use crate::com::*;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

type H = *mut c_void;

const IID_AGILE: Guid = Guid(0x94ea2b94, 0xe9cc, 0x49e0, [0xc0, 0xff, 0xee, 0x64, 0xca, 0x8f, 0x5b, 0x90]);
const IID_ASYNC_INFO: Guid = Guid(0x00000036, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
const IID_PACKAGE: Guid = Guid(0x61ebf5c7, 0xefea, 0x4346, [0x95, 0x54, 0x98, 0x1d, 0x7e, 0x19, 0x8f, 0xfe]);
const IID_PACKAGE2: Guid = Guid(0x041c1fe9, 0x2409, 0x45e1, [0xa5, 0x38, 0x4c, 0x53, 0xee, 0xee, 0x04, 0xa7]);
const IID_PACKAGE3: Guid = Guid(0x88f31f5d, 0x787b, 0x4d32, [0x96, 0x5a, 0xa9, 0x83, 0x81, 0x05, 0xa0, 0x56]);
const IID_PACKAGE4: Guid = Guid(0x13a24ec8, 0x9382, 0x536f, [0x85, 0x2a, 0x30, 0x45, 0xe1, 0xb2, 0x9a, 0x3b]);
const IID_VIEW: Guid = Guid(0x7b840471, 0x5900, 0x4d85, [0xa9, 0x0b, 0x10, 0xcb, 0x85, 0xfe, 0x35, 0x52]);
const IID_VIEW2: Guid = Guid(0x40ecba95, 0x2450, 0x4c1d, [0xb6, 0xb4, 0xed, 0x45, 0x46, 0x3d, 0xee, 0x9c]);
const IID_VIEW4: Guid = Guid(0xdfe96f1f, 0xe042, 0x4433, [0xa0, 0x9f, 0x26, 0xd6, 0xff, 0xda, 0x8b, 0x85]);
const IID_PROPS: Guid = Guid(0xcd1c93eb, 0x4c4c, 0x443a, [0xa8, 0xd3, 0xf5, 0xc2, 0x41, 0xe9, 0x16, 0x89]);
const IID_PROPS_VIEW: Guid = Guid(0xb94cec01, 0x0c1a, 0x4c57, [0xbe, 0x55, 0x75, 0xd0, 0x12, 0x89, 0x73, 0x5d]);
const IID_MAP: Guid = Guid(0x1b0d3570, 0x0877, 0x5ec2, [0x8a, 0x2c, 0x3b, 0x95, 0x39, 0x50, 0x6a, 0xca]);
const IID_MAP_VIEW: Guid = Guid(0xbb78502a, 0xf79d, 0x54fa, [0x92, 0xc9, 0x90, 0xc5, 0x03, 0x9f, 0xdf, 0x7e]);
const IID_STRINGS: Guid = Guid(0x2f13c006, 0xa03a, 0x5f69, [0xb0, 0x90, 0x75, 0xa4, 0x3e, 0x33, 0x42, 0x3e]);
const IID_OP_OBJECT: Guid = Guid(0xabf53c57, 0xee50, 0x5342, [0xb5, 0x2a, 0x26, 0xe3, 0xb8, 0xcc, 0x02, 0x4f]);
const IID_OP_STRING: Guid = Guid(0x3e1fe603, 0xf897, 0x5263, [0xb3, 0x28, 0x08, 0x06, 0x42, 0x6b, 0x8a, 0x79]);
const IID_OP_OPERATION: Guid = Guid(0x8b98aea9, 0x64f0, 0x5672, [0xb3, 0x0e, 0xdf, 0xd9, 0xc2, 0xe4, 0xf6, 0xfe]);
const IID_OPERATION_DONE: Guid = Guid(0xadd21d46, 0x17df, 0x5a43, [0xa6, 0x85, 0x32, 0x62, 0xfc, 0xe8, 0x46, 0x43]);
const IID_DRAG_OP: Guid = Guid(0xcc06de4f, 0x6db0, 0x4e62, [0xab, 0x1b, 0xa7, 0x4a, 0x02, 0xdc, 0x6d, 0x85]);
const IID_DRAG_OP2: Guid = Guid(0x824b1e2c, 0xd99a, 0x4fc3, [0x85, 0x07, 0x6c, 0x18, 0x2f, 0x33, 0xb4, 0x6a]);
const IID_MANAGER: Guid = Guid(0x7d56d344, 0x8464, 0x4faf, [0xaa, 0x49, 0x37, 0xea, 0x6e, 0x2d, 0x7b, 0xd1]);
const IID_MANAGER_STATICS: Guid = Guid(0x9542fdca, 0xda12, 0x4c1c, [0x8d, 0x06, 0x04, 0x1d, 0xb2, 0x97, 0x33, 0xc3]);
const IID_MANAGER_INTEROP: Guid = Guid(0x5ad8cba7, 0x4c01, 0x4dac, [0x90, 0x74, 0x82, 0x78, 0x94, 0x29, 0x2d, 0x63]);
const IID_TARGET_ARGS: Guid = Guid(0x2aca929a, 0x5e28, 0x4ea6, [0x82, 0x9e, 0x29, 0x13, 0x4e, 0x66, 0x5d, 0x6d]);
const IID_INFO: Guid = Guid(0x48353a8b, 0xcb50, 0x464e, [0x95, 0x75, 0xcd, 0x4e, 0x3a, 0x7a, 0xb0, 0x28]);
const IID_INFO2: Guid = Guid(0xc54691e5, 0xe6fb, 0x4d74, [0xb4, 0xb1, 0x8a, 0x3c, 0x17, 0xf2, 0x5e, 0x9e]);
const IID_UI_OVERRIDE: Guid = Guid(0x89a85064, 0x3389, 0x4f4f, [0x88, 0x97, 0x7e, 0x8a, 0x3f, 0xfb, 0x3c, 0x93]);
const E_BOUNDS: Hr = 0x8000_000bu32 as i32;
const DV_E_FORMATETC: Hr = 0x8004_0064u32 as i32;
const DRAG_LEFT_BUTTON: u32 = 8;

#[link(name = "user32")]
extern "system" {
    fn WindowFromPoint(p: u64) -> usize;
    fn GetParent(h: *mut c_void) -> *mut c_void;
    fn ScreenToClient(h: usize, p: *mut [i32; 2]) -> i32;
    fn GetWindowThreadProcessId(h: usize, pid: *mut u32) -> u32;
    fn PostThreadMessageW(tid: u32, msg: u32, w: usize, l: isize) -> i32;
}

struct R(*mut Obj);
unsafe impl Send for R {}
unsafe impl Sync for R {}
impl R {
    unsafe fn add(o: *mut Obj) -> R { if !o.is_null() { slot::<unsafe extern "system" fn(*mut Obj) -> u32>(o, 1)(o); } R(o) }
    unsafe fn give(&self) -> *mut Obj { R::add(self.0); self.0 }
}
impl Drop for R { fn drop(&mut self) { if !self.0.is_null() { unsafe { release(self.0) } } } }

#[repr(C)]
struct Face { vtbl: *const *const (), base: *mut Com }
struct Com { faces: [Face; 4], iids: [Guid; 4], n: usize, refs: AtomicU32, data: Data }

#[derive(Default)]
struct Pkg { data: Vec<(String, R)>, texts: Vec<(String, String)>, props: Vec<(String, R)>, op: u32 }
#[derive(Default)]
struct OpState { done: bool, obj: Option<R>, text: Option<String>, op: u32, handler: Option<R> }
enum Data {
    Package(Mutex<Pkg>),
    View(R),
    Props(R),
    Strings(Vec<String>),
    Drag(R, AtomicU32),
    Info(R, [f32; 2], u32),
    Plain,
    Args(Mutex<Option<R>>),
    Manager(Mutex<Vec<(i64, R)>>),
    Op(Mutex<OpState>),
}

unsafe fn new(data: Data, faces: &[(Guid, *const *const ())]) -> *mut Obj {
    let z = || Face { vtbl: std::ptr::null(), base: std::ptr::null_mut() };
    let c = Box::into_raw(Box::new(Com { faces: [z(), z(), z(), z()], iids: [IID_IUNKNOWN; 4], n: faces.len(), refs: AtomicU32::new(1), data }));
    for (i, (g, v)) in faces.iter().enumerate() { (*c).faces[i] = Face { vtbl: *v, base: c }; (*c).iids[i] = *g; }
    &mut (*c).faces[0] as *mut Face as *mut Obj
}
unsafe fn me<'a>(o: *mut Obj) -> &'a Com { &*(*(o as *mut Face)).base }
unsafe fn pkg<'a>(o: *mut Obj) -> std::sync::MutexGuard<'a, Pkg> {
    match &me(o).data {
        Data::Package(p) => p.lock().unwrap(),
        Data::View(r) | Data::Props(r) | Data::Drag(r, _) | Data::Info(r, _, _) => pkg(r.0),
        _ => unreachable!(),
    }
}
unsafe fn pkg_ref(o: *mut Obj) -> *mut Obj {
    match &me(o).data { Data::View(r) | Data::Props(r) | Data::Drag(r, _) | Data::Info(r, _, _) => r.0, _ => o }
}

unsafe extern "system" fn qi_(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    let (c, i) = (me(o), *iid);
    let k = if i == IID_IUNKNOWN || i == IID_IINSPECTABLE || i == IID_AGILE { Some(0) } else { c.iids[..c.n].iter().position(|g| *g == i) };
    let Some(k) = k else { *out = std::ptr::null_mut(); return E_NOINTERFACE };
    c.refs.fetch_add(1, Ordering::Relaxed);
    *out = &c.faces[k] as *const Face as *mut Obj;
    S_OK
}
unsafe extern "system" fn addref_(o: *mut Obj) -> u32 { me(o).refs.fetch_add(1, Ordering::Relaxed) + 1 }
unsafe extern "system" fn release_(o: *mut Obj) -> u32 {
    let b = (*(o as *mut Face)).base;
    let n = (*b).refs.fetch_sub(1, Ordering::AcqRel) - 1;
    if n == 0 { drop(Box::from_raw(b)); }
    n
}

macro_rules! vt {
    ($($f:expr),*) => { Vtbl([qi_ as *const (), addref_ as *const (), release_ as *const (), getiids as *const (), getname as *const (), gettrust as *const (), $($f as *const ()),*]) };
}

fn hs(h: H) -> String { unsafe { hstring_to_string(h) } }
fn mk_hs(s: &str) -> H { std::mem::ManuallyDrop::new(HString::new(s)).0 }
unsafe extern "system" fn ok1(_: *mut Obj, _: usize) -> Hr { S_OK }
unsafe extern "system" fn ok0(_: *mut Obj) -> Hr { S_OK }
unsafe extern "system" fn ok2(_: *mut Obj, _: usize, _: usize) -> Hr { S_OK }
unsafe extern "system" fn null_out(_: *mut Obj, out: *mut usize) -> Hr { *out = 0; S_OK }
unsafe extern "system" fn false_out(_: *mut Obj, out: *mut u8) -> Hr { *out = 0; S_OK }
unsafe extern "system" fn zero_out(_: *mut Obj, out: *mut u32) -> Hr { *out = 0; S_OK }
unsafe extern "system" fn add_event(_: *mut Obj, _: *mut Obj, tok: *mut i64) -> Hr { *tok = 1; S_OK }
unsafe extern "system" fn notimpl1(_: *mut Obj, _: usize) -> Hr { E_NOTIMPL }

const TEXT: &str = "Text";
const URI: &str = "UniformResourceLocatorW";

unsafe fn put_data(o: *mut Obj, fmt: &str, v: *mut Obj) -> Hr {
    let mut p = pkg(o);
    p.data.retain(|e| e.0 != fmt);
    p.data.push((fmt.into(), R::add(v)));
    S_OK
}
unsafe fn put_text(o: *mut Obj, fmt: &str, h: H) -> Hr {
    let mut p = pkg(o);
    p.texts.retain(|e| e.0 != fmt);
    p.texts.push((fmt.into(), hs(h)));
    S_OK
}
unsafe extern "system" fn p_get_view(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = new_view(pkg_ref(o)); S_OK }
unsafe extern "system" fn p_get_props(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    *out = new(Data::Props(R::add(pkg_ref(o))), &[(IID_PROPS, PROPS_VTBL.0.as_ptr()), (IID_MAP, MAP_VTBL.0.as_ptr())]);
    S_OK
}
unsafe extern "system" fn p_get_op(o: *mut Obj, out: *mut u32) -> Hr { *out = pkg(o).op; S_OK }
unsafe extern "system" fn p_put_op(o: *mut Obj, v: u32) -> Hr { pkg(o).op = v; S_OK }
unsafe extern "system" fn p_set_data(o: *mut Obj, fmt: H, v: *mut Obj) -> Hr { put_data(o, &hs(fmt), v) }
unsafe extern "system" fn p_set_text(o: *mut Obj, h: H) -> Hr { put_text(o, TEXT, h) }
unsafe extern "system" fn p_set_uri(o: *mut Obj, v: *mut Obj) -> Hr { put_data(o, URI, v) }
unsafe extern "system" fn p_set_html(o: *mut Obj, h: H) -> Hr { put_text(o, "HTML Format", h) }
unsafe extern "system" fn p_set_rtf(o: *mut Obj, h: H) -> Hr { put_text(o, "Rich Text Format", h) }
unsafe extern "system" fn p_set_bitmap(o: *mut Obj, v: *mut Obj) -> Hr { put_data(o, "Bitmap", v) }
unsafe extern "system" fn p_set_items(o: *mut Obj, v: *mut Obj) -> Hr { put_data(o, "Shell IDList Array", v) }
unsafe extern "system" fn p_set_items2(o: *mut Obj, v: *mut Obj, _: u8) -> Hr { put_data(o, "Shell IDList Array", v) }
unsafe extern "system" fn p_set_app_link(o: *mut Obj, v: *mut Obj) -> Hr { put_data(o, "ApplicationLink", v) }
static PACKAGE_VTBL: Vtbl<24> = vt!(
    p_get_view, p_get_props, p_get_op, p_put_op, add_event, ok1, add_event, ok1, p_set_data, ok2,
    p_set_text, p_set_uri, p_set_html, notimpl1, p_set_rtf, p_set_bitmap, p_set_items, p_set_items2
);
static PACKAGE2_VTBL: Vtbl<8> = vt!(p_set_app_link, p_set_uri);
static PACKAGE3_VTBL: Vtbl<8> = vt!(add_event, ok1);

unsafe fn new_package() -> *mut Obj {
    new(Data::Package(Mutex::new(Pkg::default())), &[
        (IID_PACKAGE, PACKAGE_VTBL.0.as_ptr()), (IID_PACKAGE2, PACKAGE2_VTBL.0.as_ptr()),
        (IID_PACKAGE3, PACKAGE3_VTBL.0.as_ptr()), (IID_PACKAGE4, PACKAGE3_VTBL.0.as_ptr()),
    ])
}
unsafe fn new_view(p: *mut Obj) -> *mut Obj {
    new(Data::View(R::add(p)), &[(IID_VIEW, VIEW_VTBL.0.as_ptr()), (IID_VIEW2, VIEW2_VTBL.0.as_ptr()), (IID_VIEW4, VIEW4_VTBL.0.as_ptr())])
}

unsafe fn new_op(iid: Guid, st: OpState) -> *mut Obj {
    let v = if iid == IID_OP_OBJECT { OP_OBJECT_VTBL.0.as_ptr() } else if iid == IID_OP_STRING { OP_STRING_VTBL.0.as_ptr() } else { OP_OPERATION_VTBL.0.as_ptr() };
    new(Data::Op(Mutex::new(st)), &[(iid, v), (IID_ASYNC_INFO, INFO_VTBL.0.as_ptr())])
}
unsafe fn op_state<'a>(o: *mut Obj) -> std::sync::MutexGuard<'a, OpState> { let Data::Op(s) = &me(o).data else { unreachable!() }; s.lock().unwrap() }
unsafe fn complete(o: *mut Obj, op: u32) {
    let h = { let mut s = op_state(o); s.done = true; s.op = op; s.handler.take() };
    if let Some(h) = h { slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, i32) -> Hr>(h.0, 3)(h.0, o, 1); }
}
unsafe extern "system" fn op_put_completed(o: *mut Obj, h: *mut Obj) -> Hr {
    let done = { let mut s = op_state(o); if !s.done { s.handler = Some(R::add(h)); } s.done };
    if done && !h.is_null() { slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, i32) -> Hr>(h, 3)(h, o, 1); }
    S_OK
}
unsafe extern "system" fn op_get_completed(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    *out = op_state(o).handler.as_ref().map_or(std::ptr::null_mut(), |h| h.give());
    S_OK
}
unsafe extern "system" fn op_results_object(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    *out = op_state(o).obj.as_ref().map_or(std::ptr::null_mut(), |r| r.give());
    S_OK
}
unsafe extern "system" fn op_results_string(o: *mut Obj, out: *mut H) -> Hr {
    *out = op_state(o).text.as_deref().map_or(std::ptr::null_mut(), mk_hs);
    S_OK
}
unsafe extern "system" fn op_results_operation(o: *mut Obj, out: *mut u32) -> Hr { *out = op_state(o).op; S_OK }
static OP_OBJECT_VTBL: Vtbl<9> = vt!(op_put_completed, op_get_completed, op_results_object);
static OP_STRING_VTBL: Vtbl<9> = vt!(op_put_completed, op_get_completed, op_results_string);
static OP_OPERATION_VTBL: Vtbl<9> = vt!(op_put_completed, op_get_completed, op_results_operation);
unsafe extern "system" fn i_id(_: *mut Obj, out: *mut u32) -> Hr { *out = 1; S_OK }
unsafe extern "system" fn i_status(o: *mut Obj, out: *mut i32) -> Hr { *out = op_state(o).done as i32; S_OK }
static INFO_VTBL: Vtbl<11> = vt!(i_id, i_status, zero_out, ok0, ok0);

unsafe fn object_op(o: *mut Obj, fmt: &str, out: *mut *mut Obj) -> Hr {
    let v = pkg(o).data.iter().find(|e| e.0 == fmt).map(|e| R::add(e.1 .0));
    if v.is_none() { *out = std::ptr::null_mut(); return DV_E_FORMATETC; }
    *out = new_op(IID_OP_OBJECT, OpState { done: true, obj: v, ..Default::default() });
    S_OK
}
unsafe fn text_op(o: *mut Obj, fmt: &str, out: *mut *mut Obj) -> Hr {
    let v = pkg(o).texts.iter().find(|e| e.0 == fmt).map(|e| e.1.clone());
    if v.is_none() { *out = std::ptr::null_mut(); return DV_E_FORMATETC; }
    *out = new_op(IID_OP_STRING, OpState { done: true, text: v, ..Default::default() });
    S_OK
}
unsafe extern "system" fn v_props(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    *out = new(Data::Props(R::add(pkg_ref(o))), &[(IID_PROPS_VIEW, PROPS_VIEW_VTBL.0.as_ptr()), (IID_MAP_VIEW, MAP_VIEW_VTBL.0.as_ptr())]);
    S_OK
}
unsafe extern "system" fn v_formats(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    let f: Vec<String> = { let p = pkg(o); p.data.iter().map(|e| e.0.clone()).chain(p.texts.iter().map(|e| e.0.clone())).collect() };
    *out = new(Data::Strings(f), &[(IID_STRINGS, STRINGS_VTBL.0.as_ptr())]);
    S_OK
}
unsafe extern "system" fn v_contains(o: *mut Obj, fmt: H, out: *mut u8) -> Hr {
    let f = hs(fmt);
    let p = pkg(o);
    *out = (p.data.iter().any(|e| e.0 == f) || p.texts.iter().any(|e| e.0 == f)) as u8;
    S_OK
}
unsafe extern "system" fn v_data(o: *mut Obj, fmt: H, out: *mut *mut Obj) -> Hr { object_op(o, &hs(fmt), out) }
unsafe extern "system" fn v_text(o: *mut Obj, out: *mut *mut Obj) -> Hr { text_op(o, TEXT, out) }
unsafe extern "system" fn v_text_fmt(o: *mut Obj, fmt: H, out: *mut *mut Obj) -> Hr { text_op(o, &hs(fmt), out) }
unsafe extern "system" fn v_uri(o: *mut Obj, out: *mut *mut Obj) -> Hr { object_op(o, URI, out) }
unsafe extern "system" fn v_html(o: *mut Obj, out: *mut *mut Obj) -> Hr { text_op(o, "HTML Format", out) }
unsafe extern "system" fn v_rtf(o: *mut Obj, out: *mut *mut Obj) -> Hr { text_op(o, "Rich Text Format", out) }
unsafe extern "system" fn v_bitmap(o: *mut Obj, out: *mut *mut Obj) -> Hr { object_op(o, "Bitmap", out) }
unsafe extern "system" fn v_items(o: *mut Obj, out: *mut *mut Obj) -> Hr { object_op(o, "Shell IDList Array", out) }
unsafe extern "system" fn v_app_link(o: *mut Obj, out: *mut *mut Obj) -> Hr { object_op(o, "ApplicationLink", out) }
static VIEW_VTBL: Vtbl<20> = vt!(
    v_props, p_get_op, ok1, v_formats, v_contains, v_data, v_text, v_text_fmt, v_uri, v_html, notimpl1, v_rtf, v_bitmap, v_items
);
static VIEW2_VTBL: Vtbl<8> = vt!(v_app_link, v_uri);
static VIEW4_VTBL: Vtbl<7> = vt!(ok1);

unsafe extern "system" fn s_get_at(o: *mut Obj, i: u32, out: *mut H) -> Hr {
    let Data::Strings(v) = &me(o).data else { unreachable!() };
    match v.get(i as usize) { Some(s) => { *out = mk_hs(s); S_OK } None => E_BOUNDS }
}
unsafe extern "system" fn s_size(o: *mut Obj, out: *mut u32) -> Hr {
    let Data::Strings(v) = &me(o).data else { unreachable!() };
    *out = v.len() as u32;
    S_OK
}
unsafe extern "system" fn s_index_of(o: *mut Obj, h: H, idx: *mut u32, found: *mut u8) -> Hr {
    let Data::Strings(v) = &me(o).data else { unreachable!() };
    let k = v.iter().position(|s| *s == hs(h));
    *idx = k.unwrap_or(0) as u32;
    *found = k.is_some() as u8;
    S_OK
}
unsafe extern "system" fn s_get_many(o: *mut Obj, start: u32, cap: u32, items: *mut H, n: *mut u32) -> Hr {
    let Data::Strings(v) = &me(o).data else { unreachable!() };
    let part: Vec<&String> = v.iter().skip(start as usize).take(cap as usize).collect();
    for (i, s) in part.iter().enumerate() { *items.add(i) = mk_hs(s); }
    *n = part.len() as u32;
    S_OK
}
static STRINGS_VTBL: Vtbl<10> = vt!(s_get_at, s_size, s_index_of, s_get_many);

unsafe extern "system" fn m_lookup(o: *mut Obj, k: H, out: *mut *mut Obj) -> Hr {
    let k = hs(k);
    match pkg(o).props.iter().find(|e| e.0 == k) { Some(e) => { *out = e.1.give(); S_OK } None => { *out = std::ptr::null_mut(); E_BOUNDS } }
}
unsafe extern "system" fn m_size(o: *mut Obj, out: *mut u32) -> Hr { *out = pkg(o).props.len() as u32; S_OK }
unsafe extern "system" fn m_has_key(o: *mut Obj, k: H, out: *mut u8) -> Hr { let k = hs(k); *out = pkg(o).props.iter().any(|e| e.0 == k) as u8; S_OK }
unsafe extern "system" fn m_view(o: *mut Obj, out: *mut *mut Obj) -> Hr { v_props(o, out) }
unsafe extern "system" fn m_insert(o: *mut Obj, k: H, v: *mut Obj, replaced: *mut u8) -> Hr {
    let k = hs(k);
    let old = {
        let mut p = pkg(o);
        let old = p.props.iter().position(|e| e.0 == k).map(|i| p.props.remove(i));
        p.props.push((k, R::add(v)));
        old
    };
    *replaced = old.is_some() as u8;
    S_OK
}
unsafe extern "system" fn m_remove(o: *mut Obj, k: H) -> Hr {
    let k = hs(k);
    let old = { let mut p = pkg(o); p.props.iter().position(|e| e.0 == k).map(|i| p.props.remove(i)) };
    if old.is_some() { S_OK } else { E_BOUNDS }
}
unsafe extern "system" fn m_clear(o: *mut Obj) -> Hr { let old = std::mem::take(&mut pkg(o).props); drop(old); S_OK }
static PROPS_VTBL: Vtbl<17> = vt!(null_out, ok1, null_out, ok1, null_out, ok1, notimpl1, null_out, ok1, null_out, ok1);
static MAP_VTBL: Vtbl<13> = vt!(m_lookup, m_size, m_has_key, m_view, m_insert, m_remove, m_clear);
static PROPS_VIEW_VTBL: Vtbl<12> = vt!(null_out, null_out, null_out, notimpl1, null_out, null_out);
static MAP_VIEW_VTBL: Vtbl<10> = vt!(m_lookup, m_size, m_has_key, notimpl1);

unsafe extern "system" fn d_data(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = std::mem::ManuallyDrop::new(R::add(pkg_ref(o))).0; S_OK }
unsafe extern "system" fn d_start(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    let Data::Drag(p, allowed) = &me(o).data else { unreachable!() };
    let op = R(new_op(IID_OP_OPERATION, OpState::default()));
    *out = op.give();
    let old = SESSION.lock().unwrap().replace(Session { op, pkg: R::add(p.0), allowed: allowed.load(Ordering::Relaxed), target: None });
    if let Some(s) = old { complete(s.op.0, 0); }
    S_OK
}
unsafe extern "system" fn d_get_allowed(o: *mut Obj, out: *mut u32) -> Hr { let Data::Drag(_, a) = &me(o).data else { unreachable!() }; *out = a.load(Ordering::Relaxed); S_OK }
unsafe extern "system" fn d_put_allowed(o: *mut Obj, v: u32) -> Hr { let Data::Drag(_, a) = &me(o).data else { unreachable!() }; a.store(v, Ordering::Relaxed); S_OK }
static DRAG_VTBL: Vtbl<13> = vt!(d_data, ok1, ok1, ok1, zero_out, ok1, d_start);
static DRAG2_VTBL: Vtbl<8> = vt!(d_get_allowed, d_put_allowed);

unsafe extern "system" fn f_activate(_: *mut Obj, out: *mut *mut Obj) -> Hr {
    let p = new_package();
    *out = new(Data::Drag(R(p), AtomicU32::new(1 | 2 | 4)), &[(IID_DRAG_OP, DRAG_VTBL.0.as_ptr()), (IID_DRAG_OP2, DRAG2_VTBL.0.as_ptr())]);
    S_OK
}
static OP_FACTORY_VTBL: Vtbl<7> = vt!(f_activate);
unsafe extern "system" fn notimpl_out(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = std::ptr::null_mut(); E_NOTIMPL }
unsafe extern "system" fn mf_for_window(_: *mut Obj, hwnd: usize, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    let mut m = MANAGERS.lock().unwrap();
    if !m.iter().any(|e| e.0 == hwnd) {
        m.push((hwnd, R(new(Data::Manager(Mutex::new(Vec::new())), &[(IID_MANAGER, MANAGER_VTBL.0.as_ptr())]))));
    }
    let o = m.iter().find(|e| e.0 == hwnd).unwrap().1 .0;
    qi_(o, iid, out)
}
static MF_VTBL: Vtbl<7> = vt!(notimpl_out);
static MF_STATICS_VTBL: Vtbl<7> = vt!(notimpl_out);
static MF_INTEROP_VTBL: Vtbl<7> = vt!(mf_for_window);

unsafe fn handlers<'a>(o: *mut Obj) -> std::sync::MutexGuard<'a, Vec<(i64, R)>> { let Data::Manager(h) = &me(o).data else { unreachable!() }; h.lock().unwrap() }
unsafe extern "system" fn mg_add(o: *mut Obj, h: *mut Obj, tok: *mut i64) -> Hr {
    static NEXT: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(1);
    *tok = NEXT.fetch_add(1, Ordering::Relaxed);
    handlers(o).push((*tok, R::add(h)));
    S_OK
}
unsafe extern "system" fn mg_remove(o: *mut Obj, tok: i64) -> Hr { let old: Vec<_> = { let mut h = handlers(o); let (a, b) = h.drain(..).partition(|e| e.0 == tok); *h = b; a }; drop(old); S_OK }
static MANAGER_VTBL: Vtbl<10> = vt!(mg_add, mg_remove, false_out, ok1);

unsafe extern "system" fn a_set_target(o: *mut Obj, t: *mut Obj) -> Hr { let Data::Args(a) = &me(o).data else { unreachable!() }; *a.lock().unwrap() = Some(R::add(t)); S_OK }
static ARGS_VTBL: Vtbl<7> = vt!(a_set_target);

unsafe extern "system" fn n_data(o: *mut Obj, out: *mut *mut Obj) -> Hr { *out = new_view(pkg_ref(o)); S_OK }
unsafe extern "system" fn n_modifiers(_: *mut Obj, out: *mut u32) -> Hr { *out = DRAG_LEFT_BUTTON; S_OK }
unsafe extern "system" fn n_position(o: *mut Obj, out: *mut [f32; 2]) -> Hr { let Data::Info(_, p, _) = &me(o).data else { unreachable!() }; *out = *p; S_OK }
unsafe extern "system" fn n_allowed(o: *mut Obj, out: *mut u32) -> Hr { let Data::Info(_, _, a) = &me(o).data else { unreachable!() }; *out = *a; S_OK }
static INFO_DRAG_VTBL: Vtbl<9> = vt!(n_data, n_modifiers, n_position);
static INFO2_VTBL: Vtbl<7> = vt!(n_allowed);
static OVERRIDE_VTBL: Vtbl<17> = vt!(ok1, ok1, false_out, ok1, null_out, ok1, false_out, ok1, false_out, ok1, ok0);

unsafe extern "system" fn done_invoke(_: *mut Obj, op: *mut Obj, status: i32) -> Hr {
    let mut r = 0u32;
    if status == 1 { slot::<unsafe extern "system" fn(*mut Obj, *mut u32) -> Hr>(op, 8)(op, &mut r); }
    let s = DROPPING.lock().unwrap().take();
    if let Some(s) = s { complete(s.0, r); }
    S_OK
}
static DONE_VTBL: Vtbl<4> = Vtbl([qi_ as *const (), addref_ as *const (), release_ as *const (), done_invoke as *const ()]);

struct Session { op: R, pkg: R, allowed: u32, target: Option<(usize, R)> }
static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static DROPPING: Mutex<Option<R>> = Mutex::new(None);
static MANAGERS: Mutex<Vec<(usize, R)>> = Mutex::new(Vec::new());

pub fn factory(class: &str) -> *mut Obj {
    static OP: Mutex<Option<R>> = Mutex::new(None);
    static MGR: Mutex<Option<R>> = Mutex::new(None);
    unsafe {
        let (cell, faces): (_, &[(Guid, *const *const ())]) = if class.ends_with("CoreDragOperation") {
            (&OP, &[(IID_IACTIVATIONFACTORY, OP_FACTORY_VTBL.0.as_ptr())])
        } else {
            (&MGR, &[(IID_IACTIVATIONFACTORY, MF_VTBL.0.as_ptr()), (IID_MANAGER_STATICS, MF_STATICS_VTBL.0.as_ptr()), (IID_MANAGER_INTEROP, MF_INTEROP_VTBL.0.as_ptr())])
        };
        cell.lock().unwrap().get_or_insert_with(|| R(new(Data::Plain, faces))).give()
    }
}

pub fn active() -> bool { SESSION.lock().unwrap().is_some() }

unsafe fn manager_at(pt: [i32; 2]) -> Option<(usize, R)> {
    let m = MANAGERS.lock().unwrap();
    let mut h = WindowFromPoint(pt[0] as u32 as u64 | (pt[1] as u32 as u64) << 32);
    while h != 0 {
        if let Some(e) = m.iter().find(|e| e.0 == h) { return Some((h, R::add(e.1 .0))); }
        h = GetParent(h as *mut c_void) as usize;
    }
    None
}

pub const WM_DRAG: u32 = 0x8000 + 0x3a2;
static QUEUE: Mutex<Vec<(bool, [i32; 2])>> = Mutex::new(Vec::new());

pub unsafe fn pointer(flags: u32, pt: [i32; 2]) {
    // A window that was closed has no thread any more: a drag that waited for it never ended and swallowed every click.
    let Some(t) = MANAGERS.lock().unwrap().iter().map(|e| GetWindowThreadProcessId(e.0, std::ptr::null_mut())).find(|t| *t != 0) else { return };
    QUEUE.lock().unwrap().push((flags & 4 == 0, pt));
    PostThreadMessageW(t, WM_DRAG, 0, 0);
}

pub unsafe fn pump() {
    let q = std::mem::take(&mut *QUEUE.lock().unwrap());
    for (up, pt) in q { step(up, pt); }
}

unsafe fn step(up: bool, pt: [i32; 2]) {
    let (pkg_obj, allowed, old) = {
        let s = SESSION.lock().unwrap();
        let Some(s) = s.as_ref() else { return };
        (R::add(s.pkg.0), s.allowed, s.target.as_ref().map(|t| (t.0, R::add(t.1 .0))))
    };
    let found = manager_at(pt);
    let info = |hwnd: usize| {
        let mut p = pt;
        ScreenToClient(hwnd, &mut p);
        R(new(Data::Info(R::add(pkg_obj.0), [p[0] as f32, p[1] as f32], allowed), &[(IID_INFO, INFO_DRAG_VTBL.0.as_ptr()), (IID_INFO2, INFO2_VTBL.0.as_ptr())]))
    };
    let ui = R(new(Data::Plain, &[(IID_UI_OVERRIDE, OVERRIDE_VTBL.0.as_ptr())]));
    type Enter = unsafe extern "system" fn(*mut Obj, *mut Obj, *mut Obj, *mut *mut Obj) -> Hr;
    type Leave = unsafe extern "system" fn(*mut Obj, *mut Obj, *mut *mut Obj) -> Hr;
    let mut target = old;
    if target.as_ref().map(|t| t.0) != found.as_ref().map(|f| f.0) {
        if let Some((h, t)) = target.take() {
            let mut a = std::ptr::null_mut();
            slot::<Leave>(t.0, 8)(t.0, info(h).0, &mut a);
            drop(R(a));
        }
        if let Some((h, mgr)) = &found {
            let args = R(new(Data::Args(Mutex::new(None)), &[(IID_TARGET_ARGS, ARGS_VTBL.0.as_ptr())]));
            let list: Vec<R> = handlers(mgr.0).iter().map(|e| R::add(e.1 .0)).collect();
            for f in list { slot::<unsafe extern "system" fn(*mut Obj, *mut Obj, *mut Obj) -> Hr>(f.0, 3)(f.0, mgr.0, args.0); }
            let Data::Args(a) = &me(args.0).data else { unreachable!() };
            let t = a.lock().unwrap().take();
            if let Some(t) = t {
                let mut a = std::ptr::null_mut();
                slot::<Enter>(t.0, 6)(t.0, info(*h).0, ui.0, &mut a);
                drop(R(a));
                target = Some((*h, t));
            }
        }
    } else if let Some((h, t)) = &target {
        if !up {
            let mut a = std::ptr::null_mut();
            slot::<Enter>(t.0, 7)(t.0, info(*h).0, ui.0, &mut a);
            drop(R(a));
        }
    }
    if !up {
        if let Some(s) = SESSION.lock().unwrap().as_mut() { s.target = target; }
        return;
    }
    let Some(s) = SESSION.lock().unwrap().take() else { return };
    let Some((h, t)) = target else {
        complete(s.op.0, 0);
        return;
    };
    let mut a = std::ptr::null_mut();
    *DROPPING.lock().unwrap() = Some(R::add(s.op.0));
    if slot::<Leave>(t.0, 9)(t.0, info(h).0, &mut a) < 0 || a.is_null() {
        DROPPING.lock().unwrap().take();
        complete(s.op.0, 0);
        return;
    }
    let done = R(new(Data::Plain, &[(IID_OPERATION_DONE, DONE_VTBL.0.as_ptr())]));
    slot::<unsafe extern "system" fn(*mut Obj, *mut Obj) -> Hr>(a, 6)(a, done.0);
    drop(R(a));
}
