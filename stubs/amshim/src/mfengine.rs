use crate::com::*;
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

const CLSID_MF_MEDIA_ENGINE_CLASS_FACTORY: Guid = Guid(0xb44392da, 0x499b, 0x446b, [0xa4, 0xcb, 0x00, 0x5f, 0xea, 0xd0, 0xe6, 0xd5]);
const IID_IMF_MEDIA_ENGINE: Guid = Guid(0x98a1b0bb, 0x03eb, 0x4935, [0xae, 0x7c, 0x93, 0xc1, 0xfa, 0x0e, 0x1c, 0x93]);
const IID_IMF_MEDIA_ENGINE_EX: Guid = Guid(0x83015ead, 0xb1e6, 0x40d0, [0xa9, 0x8a, 0x37, 0x14, 0x5f, 0xfe, 0x1a, 0xd1]);
const IID_IMF_EXTENDED_DRM_TYPE_SUPPORT: Guid = Guid(0x332ec562, 0x3758, 0x468d, [0xa7, 0x84, 0xe3, 0x8f, 0x23, 0x55, 0x21, 0x28]);

type CoCreateFn = unsafe extern "system" fn(*const Guid, *mut c_void, u32, *const Guid, *mut *mut Obj) -> Hr;
type CreateFn = unsafe extern "system" fn(*mut Obj, u32, *mut c_void, *mut *mut Obj) -> Hr;

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(n: *const u16) -> *mut c_void;
    fn GetProcAddress(m: *mut c_void, n: *const u8) -> *mut c_void;
}

static REAL_CREATE: AtomicUsize = AtomicUsize::new(0);
static EXTENDED: AtomicUsize = AtomicUsize::new(0);

#[export_name = "CoCreateInstance"]
pub unsafe extern "system" fn co_create_instance(clsid: *const Guid, outer: *mut c_void, ctx: u32, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    let name: Vec<u16> = "combase.dll\0".encode_utf16().collect();
    let real: CoCreateFn = std::mem::transmute(GetProcAddress(GetModuleHandleW(name.as_ptr()), b"CoCreateInstance\0".as_ptr()));
    let hr = real(clsid, outer, ctx, iid, out);
    if hr >= 0 && !clsid.is_null() && *clsid == CLSID_MF_MEDIA_ENGINE_CLASS_FACTORY && !(*out).is_null() {
        let cur = *(*(*out)).vtbl.add(3) as usize;
        if cur != create_instance as *const () as usize {
            let _ = REAL_CREATE.compare_exchange(0, cur, Ordering::AcqRel, Ordering::Acquire);
            patch_vtbl(*out, 3, create_instance as *const ());
        }
    }
    if hr >= 0 && !clsid.is_null() && *clsid == crate::audio::CLSID_DEVICE_ENUMERATOR && !(*out).is_null() { crate::audio::watch(*out); }
    hr
}

unsafe extern "system" fn create_instance(f: *mut Obj, flags: u32, attrs: *mut c_void, out: *mut *mut Obj) -> Hr {
    let real: CreateFn = std::mem::transmute(REAL_CREATE.load(Ordering::Acquire));
    let hr = real(f, flags, attrs, out);
    if hr >= 0 && !(*out).is_null() && EXTENDED.swap(1, Ordering::AcqRel) == 0 {
        crate::extend::add_interface(*out, &[IID_IMF_MEDIA_ENGINE, IID_IMF_MEDIA_ENGINE_EX], IID_IMF_EXTENDED_DRM_TYPE_SUPPORT, &DRM_VT.0);
    }
    hr
}

unsafe extern "system" fn is_type_supported_ex(_: *mut Obj, _ty: *mut c_void, _key_system: *mut c_void, answer: *mut i32) -> Hr {
    if answer.is_null() { return E_INVALIDARG; }
    *answer = 0;
    S_OK
}

static DRM_VT: Vtbl<4> = Vtbl([
    crate::extend::t_qi::<0> as *const (), crate::extend::t_addref::<0> as *const (), crate::extend::t_release::<0> as *const (),
    is_type_supported_ex as *const (),
]);
