//! Wine's Windows.Foundation.Uri has no IUriEscapeStatics (EscapeComponent, UnescapeComponent). The app's blurred artwork
//! background (AMP.UI.Controls.BlurControl, used by the mini player) calls it without a guard and ends when it is missing.
//! QueryInterface of Wine's factory is extended by that one interface; everything else stays Wine's.
use crate::com::*;
use std::ffi::c_void;
use std::sync::OnceLock;

const IID_URI_ESCAPE_STATICS: Guid = Guid(0xc1d432ba, 0xc824, 0x4452, [0xa7, 0xfd, 0x51, 0x2b, 0xc3, 0xbb, 0xe9, 0xa1]);
type QiFn = unsafe extern "system" fn(*mut Obj, *const Guid, *mut *mut Obj) -> Hr;

/// Wine's factory (a static object) and its own QueryInterface.
static FACTORY: OnceLock<(usize, usize)> = OnceLock::new();
static VTBL: Vtbl<8> = Vtbl([
    qi_escape as *const (), addref as *const (), release_static as *const (),
    getiids as *const (), getname as *const (), gettrust as *const (),
    unescape as *const (), escape as *const (),
]);
struct Static(Obj);
unsafe impl Sync for Static {}
static ESCAPE: Static = Static(Obj { vtbl: VTBL.0.as_ptr() });

unsafe extern "system" fn qi_escape(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    if *iid == IID_URI_ESCAPE_STATICS { *out = o; return S_OK; }
    let (f, orig) = *FACTORY.get().unwrap();
    std::mem::transmute::<usize, QiFn>(orig)(f as *mut Obj, iid, out)
}
unsafe extern "system" fn qi_factory(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    if !iid.is_null() && !out.is_null() && *iid == IID_URI_ESCAPE_STATICS { *out = &ESCAPE.0 as *const Obj as *mut Obj; return S_OK; }
    std::mem::transmute::<usize, QiFn>(FACTORY.get().unwrap().1)(o, iid, out)
}
unsafe fn convert(s: *mut c_void, out: *mut *mut c_void, f: fn(&str) -> String) -> Hr {
    if out.is_null() { return E_INVALIDARG; }
    *out = std::mem::ManuallyDrop::new(HString::new(&f(&hstring_to_string(s)))).0;
    S_OK
}
unsafe extern "system" fn unescape(_: *mut Obj, s: *mut c_void, out: *mut *mut c_void) -> Hr { convert(s, out, crate::uri::unescape_component) }
unsafe extern "system" fn escape(_: *mut Obj, s: *mut c_void, out: *mut *mut c_void) -> Hr { convert(s, out, crate::uri::escape_component) }

/// Called from DllGetActivationFactory, so never under the loader lock.
pub fn hook() {
    FACTORY.get_or_init(|| unsafe {
        let class = HString::new("Windows.Foundation.Uri");
        let f = wine_factory("iertutil.dll", class.0);
        if f.is_null() { crate::diag::trace("uri: no factory in iertutil.dll, escape functions not added"); return (0, 0); }
        (f as usize, *(*f).vtbl as usize)
    });
    static PATCH: std::sync::Once = std::sync::Once::new();
    PATCH.call_once(|| unsafe {
        let (f, _) = *FACTORY.get().unwrap();
        if f == 0 { return; }
        let mut have = std::ptr::null_mut();
        if slot::<QiFn>(f as *mut Obj, 0)(f as *mut Obj, &IID_URI_ESCAPE_STATICS, &mut have) >= 0 && !have.is_null() { release(have); return; }
        patch_vtbl(f as *mut Obj, 0, qi_factory as *const ());
    });
}
