use crate::com::*;
use std::ffi::c_void;
use std::sync::Mutex;

const IID_IAPPLICATIONDATA: Guid = Guid(0xc3da6fb7, 0xb744, 0x4b45, [0xb0, 0xb8, 0x22, 0x3a, 0x09, 0x38, 0xd0, 0xdc]);
const IID_KIDS_VIEW: Guid = Guid(0x216aafb1, 0x73d5, 0x56b4, [0x87, 0x20, 0x84, 0xba, 0xbe, 0x38, 0x19, 0x99]);
const IID_IAPPLICATIONDATA2: Guid = Guid(0x9e65cd69, 0x0ba3, 0x4e32, [0xbe, 0x29, 0xb0, 0x2d, 0xe6, 0x60, 0x76, 0x38]);
const IID_STATICS: Guid = Guid(0x5612147b, 0xe843, 0x45e3, [0x94, 0xd8, 0x06, 0x16, 0x9e, 0x3c, 0x8e, 0x17]);
const IID_CONTAINER: Guid = Guid(0xc5aefd1e, 0xf467, 0x40ba, [0x85, 0x66, 0xab, 0x64, 0x0a, 0x44, 0x1e, 0x1d]);
const IID_ICLOSABLE: Guid = Guid(0x30d5a829, 0x7fa4, 0x4026, [0x83, 0xbb, 0xd7, 0x5b, 0xae, 0x4e, 0xa9, 0x9e]);
const IID_IPROPERTYSET: Guid = Guid(0x8a43ed9f, 0xf4e6, 0x4421, [0xac, 0xf9, 0x1d, 0xab, 0x29, 0x86, 0x82, 0x0c]);
const NOT_FOUND: Hr = 0x8007_0490u32 as i32;

fn trace_iid(what: &str, i: &Guid) {
    crate::diag::trace(&format!("{what}: no interface {:08x}-{:04x}-{:04x}-{:02x?}", i.0, i.1, i.2, i.3));
}

#[repr(C)]
struct Container { vtbl: *const *const (), closable: *const *const (), path: String, name: String, locality: i32, values: Ptr, children: Mutex<Vec<(String, usize)>> }

unsafe fn new_container(path: String, name: &str, locality: i32) -> *mut Container {
    let mut ps = std::ptr::null_mut();
    if RoActivateInstance(HString::new("Windows.Foundation.Collections.PropertySet").0, &mut ps) < 0 { ps = std::ptr::null_mut(); }
    let values = if ps.is_null() { ps } else { let v = qi(ps, &IID_IPROPERTYSET); release(ps); v };
    if !values.is_null() { persist::attach(&path, values); }
    Box::into_raw(Box::new(Container {
        vtbl: CONTAINER_VTBL.0.as_ptr(), closable: CLOSABLE_VTBL.0.as_ptr(), path,
        name: name.into(), locality, values: Ptr(values), children: Mutex::new(Vec::new()),
    }))
}

unsafe extern "system" fn c_qi(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    let c = o as *mut Container;
    let i = *iid;
    if i == IID_IUNKNOWN || i == IID_IINSPECTABLE || i == IID_CONTAINER { *out = o; return S_OK; }
    if i == IID_ICLOSABLE { *out = &mut (*c).closable as *mut _ as *mut Obj; return S_OK; }
    trace_iid("ApplicationDataContainer", &i);
    *out = std::ptr::null_mut();
    E_NOINTERFACE
}
unsafe extern "system" fn c_name(o: *mut Obj, out: *mut *mut c_void) -> Hr {
    *out = std::mem::ManuallyDrop::new(HString::new(&(*(o as *mut Container)).name)).0;
    S_OK
}
unsafe extern "system" fn c_locality(o: *mut Obj, out: *mut i32) -> Hr { *out = (*(o as *mut Container)).locality; S_OK }
unsafe extern "system" fn c_values(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    let v = (*(o as *mut Container)).values.0;
    if v.is_null() { *out = std::ptr::null_mut(); return E_NOTIMPL; }
    slot::<unsafe extern "system" fn(*mut Obj) -> u32>(v, 1)(v);
    *out = v;
    S_OK
}
unsafe fn ensure_saved_children(c: &Container, kids: &mut Vec<(String, usize)>) {
    for name in persist::saved_children(&c.path) {
        if !kids.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name)) {
            let p = new_container(format!("{}/{name}", c.path), &name, c.locality);
            kids.push((name, p as usize));
        }
    }
}
unsafe extern "system" fn c_containers(o: *mut Obj, out: *mut *mut Obj) -> Hr {
    let c = &*(o as *mut Container);
    let mut kids = c.children.lock().unwrap();
    ensure_saved_children(c, &mut kids);
    *out = Box::into_raw(Box::new(Kids { vtbl: KIDS_VTBL.0.as_ptr(), refs: std::sync::atomic::AtomicU32::new(1), kids: kids.clone() })) as *mut Obj;
    S_OK
}
#[repr(C)]
struct Kids { vtbl: *const *const (), refs: std::sync::atomic::AtomicU32, kids: Vec<(String, usize)> }
unsafe fn kid(o: *mut Obj, key: *mut c_void) -> Option<usize> {
    let k = hstring_to_string(key);
    (*(o as *mut Kids)).kids.iter().find(|(n, _)| n.eq_ignore_ascii_case(&k)).map(|e| e.1)
}
unsafe extern "system" fn k_qi(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    let i = *iid;
    if i == IID_IUNKNOWN || i == IID_IINSPECTABLE || i == IID_KIDS_VIEW { k_addref(o); *out = o; return S_OK; }
    trace_iid("Containers view", &i);
    *out = std::ptr::null_mut();
    E_NOINTERFACE
}
unsafe extern "system" fn k_addref(o: *mut Obj) -> u32 { (&(*(o as *mut Kids))).refs.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1 }
unsafe extern "system" fn k_release(o: *mut Obj) -> u32 {
    let n = (&(*(o as *mut Kids))).refs.fetch_sub(1, std::sync::atomic::Ordering::AcqRel) - 1;
    if n == 0 { drop(Box::from_raw(o as *mut Kids)); }
    n
}
unsafe extern "system" fn k_lookup(o: *mut Obj, key: *mut c_void, out: *mut *mut Obj) -> Hr {
    match kid(o, key) { Some(p) => { *out = p as *mut Obj; S_OK } None => { *out = std::ptr::null_mut(); 0x8000_000Bu32 as i32 } }
}
unsafe extern "system" fn k_size(o: *mut Obj, n: *mut u32) -> Hr { *n = (&(*(o as *mut Kids))).kids.len() as u32; S_OK }
unsafe extern "system" fn k_haskey(o: *mut Obj, key: *mut c_void, out: *mut u8) -> Hr { *out = kid(o, key).is_some() as u8; S_OK }
unsafe extern "system" fn k_split(_: *mut Obj, a: *mut *mut Obj, b: *mut *mut Obj) -> Hr { *a = std::ptr::null_mut(); *b = std::ptr::null_mut(); S_OK }
static KIDS_VTBL: Vtbl<10> = Vtbl([
    k_qi as *const (), k_addref as *const (), k_release as *const (), getiids as *const (), getname as *const (), gettrust as *const (),
    k_lookup as *const (), k_size as *const (), k_haskey as *const (), k_split as *const (),
]);
unsafe extern "system" fn c_create(o: *mut Obj, name: *mut c_void, disposition: i32, out: *mut *mut Obj) -> Hr {
    let c = &*(o as *mut Container);
    let name = hstring_to_string(name);
    if name.is_empty() || name.len() > 255 { *out = std::ptr::null_mut(); return E_INVALIDARG; }
    let mut kids = c.children.lock().unwrap();
    ensure_saved_children(c, &mut kids);
    let found = kids.iter().find(|(n, _)| n.eq_ignore_ascii_case(&name)).map(|k| k.1);
    *out = match (found, disposition) {
        (Some(p), _) => p as *mut Obj,
        (None, 1) => { *out = std::ptr::null_mut(); return NOT_FOUND; }
        (None, _) => { let p = new_container(format!("{}/{name}", c.path), &name, c.locality); kids.push((name, p as usize)); p as *mut Obj }
    };
    S_OK
}
unsafe extern "system" fn c_delete(o: *mut Obj, name: *mut c_void) -> Hr {
    let c = &*(o as *mut Container);
    let name = hstring_to_string(name);
    let mut kids = c.children.lock().unwrap();
    ensure_saved_children(c, &mut kids);
    for (n, _) in kids.iter().filter(|(n, _)| n.eq_ignore_ascii_case(&name)) { persist::forget(&format!("{}/{n}", c.path)); }
    kids.retain(|(n, _)| !n.eq_ignore_ascii_case(&name));
    S_OK
}
static CONTAINER_VTBL: Vtbl<12> = Vtbl([
    c_qi as *const (), addref as *const (), release_static as *const (), getiids as *const (), getname as *const (), gettrust as *const (),
    c_name as *const (), c_locality as *const (), c_values as *const (), c_containers as *const (), c_create as *const (), c_delete as *const (),
]);

unsafe fn closable_owner(o: *mut Obj) -> *mut Obj { (o as *mut *const *const ()).sub(1) as *mut Obj }
unsafe extern "system" fn cl_qi(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr { c_qi(closable_owner(o), iid, out) }
unsafe extern "system" fn cl_close(_: *mut Obj) -> Hr { S_OK }
static CLOSABLE_VTBL: Vtbl<7> = Vtbl([
    cl_qi as *const (), addref as *const (), release_static as *const (), getiids as *const (), getname as *const (), gettrust as *const (),
    cl_close as *const (),
]);

static ROOTS: Mutex<[usize; 2]> = Mutex::new([0, 0]);
unsafe fn root(locality: usize) -> *mut Obj {
    let mut r = ROOTS.lock().unwrap();
    if r[locality] == 0 { r[locality] = new_container(["L", "R"][locality].into(), "", locality as i32) as usize; }
    r[locality] as *mut Obj
}

unsafe extern "system" fn d_qi(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    let i = *iid;
    if i == IID_IUNKNOWN || i == IID_IINSPECTABLE || i == IID_IAPPLICATIONDATA { *out = &DATA as *const Obj as *mut Obj; return S_OK; }
    if i == IID_IAPPLICATIONDATA2 { *out = &DATA2 as *const Obj as *mut Obj; return S_OK; }
    if i == IID_WEAK_SOURCE { *out = &WEAK_SRC as *const Obj as *mut Obj; return S_OK; }
    let _ = o;
    trace_iid("ApplicationData", &i);
    *out = std::ptr::null_mut();
    E_NOINTERFACE
}
unsafe extern "system" fn d_version(_: *mut Obj, v: *mut u32) -> Hr { *v = 0; S_OK }
unsafe extern "system" fn d_local(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = root(0); S_OK }
unsafe extern "system" fn d_roaming(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = root(1); S_OK }
unsafe extern "system" fn d_unimpl<const S: usize>(_: *mut Obj, out: *mut *mut Obj) -> Hr {
    crate::diag::trace(&format!("IApplicationData slot {S} not implemented"));
    *out = std::ptr::null_mut();
    E_NOTIMPL
}
unsafe extern "system" fn d_add(_: *mut Obj, _h: *mut Obj, token: *mut i64) -> Hr { *token = 1; S_OK }
unsafe extern "system" fn d_remove(_: *mut Obj, _t: i64) -> Hr { S_OK }
unsafe extern "system" fn d_signal(_: *mut Obj) -> Hr { S_OK }
unsafe extern "system" fn d_quota(_: *mut Obj, v: *mut u64) -> Hr { *v = 0; S_OK }
static DATA_VTBL: Vtbl<19> = Vtbl([
    d_qi as *const (), addref as *const (), release_static as *const (), getiids as *const (), getname as *const (), gettrust as *const (),
    d_version as *const (), d_unimpl::<7> as *const (), d_unimpl::<8> as *const (), d_unimpl::<9> as *const (),
    d_local as *const (), d_roaming as *const (), d_local_folder as *const (), d_roaming_folder as *const (), d_temp_folder as *const (),
    d_add as *const (), d_remove as *const (), d_signal as *const (), d_quota as *const (),
]);
static DATA: Obj = Obj { vtbl: DATA_VTBL.0.as_ptr() };
static DATA2_VTBL: Vtbl<7> = Vtbl([
    d_qi as *const (), addref as *const (), release_static as *const (), getiids as *const (), getname as *const (), gettrust as *const (),
    d_local_cache as *const (),
]);
static DATA2: Obj = Obj { vtbl: DATA2_VTBL.0.as_ptr() };

const IID_WEAK_SOURCE: Guid = Guid(0x00000038, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
const IID_WEAK_REF: Guid = Guid(0x00000037, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
unsafe extern "system" fn w_qi(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    let i = *iid;
    let mine = if o as *const Obj == &WEAK_SRC as *const Obj { IID_WEAK_SOURCE } else { IID_WEAK_REF };
    if i == IID_IUNKNOWN || i == mine { *out = o; return S_OK; }
    *out = std::ptr::null_mut();
    E_NOINTERFACE
}
unsafe extern "system" fn w_get(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = &WEAK_REF as *const Obj as *mut Obj; S_OK }
unsafe extern "system" fn w_resolve(_: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr { d_qi(&DATA as *const Obj as *mut Obj, iid, out) }
static WEAK_SRC_VTBL: Vtbl<4> = Vtbl([w_qi as *const (), addref as *const (), release_static as *const (), w_get as *const ()]);
static WEAK_REF_VTBL: Vtbl<4> = Vtbl([w_qi as *const (), addref as *const (), release_static as *const (), w_resolve as *const ()]);
static WEAK_SRC: Obj = Obj { vtbl: WEAK_SRC_VTBL.0.as_ptr() };
static WEAK_REF: Obj = Obj { vtbl: WEAK_REF_VTBL.0.as_ptr() };

unsafe fn package_folder(name: &str, out: *mut *mut Obj) -> Hr {
    if out.is_null() { return E_INVALIDARG; }
    let Some(base) = std::env::var_os("LOCALAPPDATA") else { *out = std::ptr::null_mut(); return E_FAIL };
    let dir = std::path::PathBuf::from(base).join("Packages").join("AppleInc.AppleMusicWin_nzyj5cx40ttqa").join(name);
    if std::fs::create_dir_all(&dir).is_err() { *out = std::ptr::null_mut(); return E_FAIL; }
    *out = crate::storage::new_folder(dir.to_string_lossy().into_owned());
    S_OK
}
unsafe extern "system" fn d_local_folder(_: *mut Obj, out: *mut *mut Obj) -> Hr { package_folder("LocalState", out) }
unsafe extern "system" fn d_roaming_folder(_: *mut Obj, out: *mut *mut Obj) -> Hr { package_folder("RoamingState", out) }
unsafe extern "system" fn d_temp_folder(_: *mut Obj, out: *mut *mut Obj) -> Hr { package_folder("TempState", out) }
unsafe extern "system" fn d_local_cache(_: *mut Obj, out: *mut *mut Obj) -> Hr { package_folder("LocalCache", out) }

unsafe extern "system" fn f_qi(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    let i = *iid;
    const IID_AGILE: Guid = Guid(0x94ea2b94, 0xe9cc, 0x49e0, [0xc0, 0xff, 0xee, 0x64, 0xca, 0x8f, 0x5b, 0x90]);
    if i == IID_IUNKNOWN || i == IID_IINSPECTABLE || i == IID_IACTIVATIONFACTORY || i == IID_AGILE { *out = &FACTORY as *const Obj as *mut Obj; return S_OK; }
    if i == IID_STATICS { *out = &STATICS as *const Obj as *mut Obj; return S_OK; }
    let _ = o;
    trace_iid("ApplicationData factory", &i);
    *out = std::ptr::null_mut();
    E_NOINTERFACE
}
unsafe extern "system" fn f_activate(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = std::ptr::null_mut(); E_NOTIMPL }
unsafe extern "system" fn s_current(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = &DATA as *const Obj as *mut Obj; S_OK }
static FACTORY_VTBL: Vtbl<7> = Vtbl([
    f_qi as *const (), addref as *const (), release_static as *const (), getiids as *const (), getname as *const (), gettrust as *const (),
    f_activate as *const (),
]);
static STATICS_VTBL: Vtbl<7> = Vtbl([
    f_qi as *const (), addref as *const (), release_static as *const (), getiids as *const (), getname as *const (), gettrust as *const (),
    s_current as *const (),
]);
static FACTORY: Obj = Obj { vtbl: FACTORY_VTBL.0.as_ptr() };
static STATICS: Obj = Obj { vtbl: STATICS_VTBL.0.as_ptr() };

pub fn factory() -> *mut Obj { &FACTORY as *const Obj as *mut Obj }

pub(crate) mod persist {
    use crate::com::*;
    use std::ffi::c_void;
    use std::sync::{Mutex, OnceLock};

    const IID_IMAP: Guid = Guid(0x1b0d3570, 0x0877, 0x5ec2, [0x8a, 0x2c, 0x3b, 0x95, 0x39, 0x50, 0x6a, 0xca]);
    const IID_PROPERTY_VALUE: Guid = Guid(0x4bd682dd, 0x7554, 0x40e9, [0x9a, 0x9b, 0x82, 0x65, 0x4e, 0xde, 0x7e, 0x62]);
    const IID_PV_STATICS: Guid = Guid(0x629bdbc8, 0xd932, 0x4ff4, [0x96, 0xb9, 0x8d, 0x96, 0xc5, 0xc1, 0xe8, 0x58]);

    #[link(name = "runtimeobject")]
    extern "system" { fn RoGetActivationFactory(class: *mut c_void, iid: *const Guid, out: *mut *mut Obj) -> Hr; }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attr: *mut c_void, owned: i32, name: *const u16) -> *mut c_void;
        fn WaitForSingleObject(h: *mut c_void, ms: u32) -> u32;
        fn ReleaseMutex(h: *mut c_void) -> i32;
    }

    static MAPS: Mutex<Vec<(String, usize)>> = Mutex::new(Vec::new());
    static ORIG: OnceLock<[usize; 3]> = OnceLock::new();
    thread_local! { static LOADING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

    fn file() -> Option<std::path::PathBuf> {
        let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Packages").join("AppleInc.AppleMusicWin_nzyj5cx40ttqa").join("Settings");
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir.join("amshim-settings.txt"))
    }

    /// The app and AMPLibraryAgent.exe keep their settings in the same file, and both write from several threads. So whoever reads
    /// or writes it holds this mutex. A process that ends while it holds it leaves it free; after two seconds we go on without it.
    /// The wait is for the outermost lock of a thread only: a change takes it, and so do the parts of the change.
    struct Lock(*mut c_void);
    thread_local! { static DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
    impl Drop for Lock { fn drop(&mut self) { if DEPTH.with(|d| { d.set(d.get() - 1); d.get() }) == 0 { unsafe { ReleaseMutex(self.0) }; } } }
    fn lock() -> Lock {
        static M: OnceLock<usize> = OnceLock::new();
        let n: Vec<u16> = "amshim-settings\0".encode_utf16().collect();
        let m = *M.get_or_init(|| unsafe { CreateMutexW(std::ptr::null_mut(), 0, n.as_ptr()) } as usize) as *mut c_void;
        // Once it took two seconds, the other process stands still, and the next waits are short until it lets go.
        static STUCK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if DEPTH.with(|d| { d.set(d.get() + 1); d.get() }) == 1 {
            let ms = if STUCK.load(std::sync::atomic::Ordering::Relaxed) { 50 } else { 2000 };
            STUCK.store(unsafe { WaitForSingleObject(m, ms) } == 0x102, std::sync::atomic::Ordering::Relaxed);
        }
        Lock(m)
    }
    fn stored() -> std::io::Result<Vec<crate::settingsfile::Entry>> {
        let f = file().ok_or(std::io::ErrorKind::Other)?;
        let _l = lock();
        match std::fs::read(f) {
            Ok(b) => Ok(crate::settingsfile::parse(&String::from_utf8_lossy(&b))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(e),
        }
    }
    /// One change goes into the file as it is now, and nothing else in it is touched: a container that nobody has opened yet and a
    /// value of the other process stay. (Before, every change wrote what this process had open, and the rest was lost. The walk
    /// over the open sets also never ended when another thread changed one of them: Wine's iterator then refuses to move on.)
    /// A change that cannot be written (disk full, file open elsewhere) waits here and goes in with the next one.
    fn edit(change: impl Fn(&mut Vec<crate::settingsfile::Entry>) + Send + 'static) {
        static WAITING: Mutex<Vec<Box<dyn Fn(&mut Vec<crate::settingsfile::Entry>) + Send>>> = Mutex::new(Vec::new());
        let _l = lock();
        let mut waiting = WAITING.lock().unwrap();
        waiting.push(Box::new(change));
        let write = || -> std::io::Result<usize> {
            let f = file().ok_or(std::io::ErrorKind::Other)?;
            let mut entries = stored()?;
            for c in waiting.iter() { c(&mut entries); }
            let tmp = f.with_extension("tmp");
            std::fs::write(&tmp, crate::settingsfile::format(&entries))?;
            std::fs::rename(&tmp, &f)?;
            Ok(entries.len())
        };
        match write() {
            Ok(n) => { waiting.clear(); crate::diag::trace(&format!("ApplicationData saved {n} value(s)")); }
            Err(e) => crate::diag::trace(&format!("ApplicationData not saved ({e}), {} change(s) wait for the next one", waiting.len())),
        }
    }
    /// The container whose values these are. None for every other PropertySet of the process, and while a container is filled.
    fn path_of(m: *mut Obj) -> Option<String> {
        if LOADING.with(|l| l.get()) { return None; }
        MAPS.lock().unwrap().iter().find(|e| e.1 == m as usize).map(|e| e.0.clone())
    }

    type Insert = unsafe extern "system" fn(*mut Obj, *mut c_void, *mut Obj, *mut u8) -> Hr;
    unsafe extern "system" fn insert(m: *mut Obj, key: *mut c_void, v: *mut Obj, replaced: *mut u8) -> Hr {
        let real = std::mem::transmute::<usize, Insert>(ORIG.get().unwrap()[0]);
        let Some(path) = path_of(m) else { return real(m, key, v, replaced) };
        let _l = lock();
        let hr = real(m, key, v, replaced);
        if hr >= 0 { let (k, v) = (hstring_to_string(key), encode(v)); edit(move |e| crate::settingsfile::set(e, &path, &k, v.clone())); }
        hr
    }
    unsafe extern "system" fn remove(m: *mut Obj, key: *mut c_void) -> Hr {
        let real = std::mem::transmute::<usize, unsafe extern "system" fn(*mut Obj, *mut c_void) -> Hr>(ORIG.get().unwrap()[1]);
        let Some(path) = path_of(m) else { return real(m, key) };
        let _l = lock();
        let hr = real(m, key);
        if hr >= 0 { let k = hstring_to_string(key); edit(move |e| crate::settingsfile::set(e, &path, &k, None)); }
        hr
    }
    unsafe extern "system" fn clear(m: *mut Obj) -> Hr {
        let real = std::mem::transmute::<usize, unsafe extern "system" fn(*mut Obj) -> Hr>(ORIG.get().unwrap()[2]);
        let Some(path) = path_of(m) else { return real(m) };
        let _l = lock();
        let hr = real(m);
        if hr >= 0 { edit(move |e| e.retain(|x| x.0 != path)); }
        hr
    }
    /// The container is deleted: its values and those of the containers in it go, and an object of it still in use is no longer stored.
    pub fn forget(path: &str) {
        let path = path.to_string();
        let gone = move |p: &str| p.strip_prefix(path.as_str()).map_or(false, |r| r.is_empty() || r.starts_with('/'));
        MAPS.lock().unwrap().retain(|e| !gone(&e.0));
        edit(move |e| e.retain(|x| !gone(&x.0)));
    }

    pub fn saved_children(path: &str) -> Vec<String> { crate::settingsfile::child_names(&stored().unwrap_or_default(), path) }

    pub unsafe fn attach(path: &str, values: *mut Obj) {
        let map = qi(values, &IID_IMAP);
        if map.is_null() { return; }
        release(map);
        ORIG.get_or_init(|| {
            let o = [slot::<usize>(map, 10), slot::<usize>(map, 11), slot::<usize>(map, 12)];
            patch_vtbl(map, 10, insert as *const ());
            patch_vtbl(map, 11, remove as *const ());
            patch_vtbl(map, 12, clear as *const ());
            o
        });
        MAPS.lock().unwrap().push((path.to_string(), map as usize));
        LOADING.with(|l| l.set(true));
        for (_, k, t, v) in crate::settingsfile::shown(stored().unwrap_or_default()).into_iter().filter(|e| e.0 == path) {
            let value = decode(t, &v);
            if value.is_null() { continue; }
            let mut replaced = 0u8;
            insert(map, HString::new(&k).0, value, &mut replaced);
            release(value);
        }
        LOADING.with(|l| l.set(false));
        crate::diag::trace(&format!("ApplicationData {path}: settings loaded"));
    }

    unsafe fn get<T: Default>(pv: *mut Obj, s: usize) -> T {
        let mut v = T::default();
        slot::<unsafe extern "system" fn(*mut Obj, *mut T) -> Hr>(pv, s)(pv, &mut v);
        v
    }
    unsafe fn encode(v: *mut Obj) -> Option<(u32, String)> {
        if v.is_null() { return None; }
        let pv = qi(v, &IID_PROPERTY_VALUE);
        if pv.is_null() { return None; }
        let t: u32 = get(pv, 6);
        let text = match t {
            1 => Some(get::<u8>(pv, 8).to_string()), 2 => Some(get::<i16>(pv, 9).to_string()), 3 => Some(get::<u16>(pv, 10).to_string()),
            4 => Some(get::<i32>(pv, 11).to_string()), 5 => Some(get::<u32>(pv, 12).to_string()), 6 => Some(get::<i64>(pv, 13).to_string()),
            7 => Some(get::<u64>(pv, 14).to_string()), 8 => Some(get::<f32>(pv, 15).to_string()), 9 => Some(get::<f64>(pv, 16).to_string()),
            10 => Some(get::<u16>(pv, 17).to_string()), 11 => Some(get::<u8>(pv, 18).to_string()),
            12 => { let h: *mut c_void = get::<usize>(pv, 19) as *mut c_void; let s = hstring_to_string(h); if !h.is_null() { WindowsDeleteString(h); } Some(s) }
            14 => Some(get::<i64>(pv, 21).to_string()), 15 => Some(get::<i64>(pv, 22).to_string()),
            _ => None,
        };
        release(pv);
        text.map(|s| (t, s))
    }
    pub(crate) unsafe fn decode(t: u32, s: &str) -> *mut Obj {
        static STATICS: OnceLock<usize> = OnceLock::new();
        let st = *STATICS.get_or_init(|| {
            let mut f = std::ptr::null_mut();
            RoGetActivationFactory(HString::new("Windows.Foundation.PropertyValue").0, &IID_PV_STATICS, &mut f);
            f as usize
        }) as *mut Obj;
        if st.is_null() { return st; }
        let mut out = std::ptr::null_mut();
        type Int = unsafe extern "system" fn(*mut Obj, u64, *mut *mut Obj) -> Hr;
        let mut int = |slot_i: usize, v: Option<u64>| { if let Some(v) = v { slot::<Int>(st, slot_i)(st, v, &mut out); } };
        match t {
            1..=6 | 10 | 11 | 14 | 15 => {
                let s_i = match t { 1..=6 => t as usize + 6, 10 => 16, 11 => 17, 14 => 21, _ => 22 };
                int(s_i, s.parse::<i64>().ok().map(|v| v as u64));
            }
            7 => int(13, s.parse::<u64>().ok()),
            8 => if let Ok(v) = s.parse::<f32>() { slot::<unsafe extern "system" fn(*mut Obj, f32, *mut *mut Obj) -> Hr>(st, 14)(st, v, &mut out); },
            9 => if let Ok(v) = s.parse::<f64>() { slot::<unsafe extern "system" fn(*mut Obj, f64, *mut *mut Obj) -> Hr>(st, 15)(st, v, &mut out); },
            12 => { let h = HString::new(s); slot::<unsafe extern "system" fn(*mut Obj, *mut c_void, *mut *mut Obj) -> Hr>(st, 18)(st, h.0, &mut out); }
            _ => {}
        }
        out
    }
}
