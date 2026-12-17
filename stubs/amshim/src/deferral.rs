//! Windows.Foundation.Deferral. The stub in winrtstubs.dll accepts Complete() and drops it, so whoever handed out the
//! deferral waits forever. The app ends its shutdown with such a deferral (DispatcherQueue.FrameworkShutdownStarting):
//! without the handler call the event loop never ends and AppleMusic.exe stays behind without a window.
use crate::com::*;
use crate::http::{c_addref, c_qi, c_release, d, fvt, make, static_factory, vt, Factory, P};
use std::sync::{Mutex, OnceLock};

const IID_DEFERRAL: Guid = Guid(0xd6269732, 0x3b7f, 0x46a7, [0xb4, 0x0b, 0x4f, 0xdc, 0xa2, 0xa2, 0xc6, 0x93]);
const IID_DEFERRAL_FACTORY: Guid = Guid(0x65a1ecc5, 0x3fb5, 0x4832, [0x8c, 0xa9, 0xf0, 0x61, 0xb2, 0x81, 0xd1, 0x3a]);
const IID_CLOSABLE: Guid = Guid(0x30d5a829, 0x7fa4, 0x4026, [0x83, 0xbb, 0xd7, 0x5b, 0xae, 0x4e, 0xa9, 0x9e]);
const T_DEFERRAL: u32 = 110;

/// The handler that still has to be called, taken out by the first Complete or Close.
struct Deferral(Mutex<Option<P>>);

/// Complete (face 0) and Close (face 1) do the same: call the handler once and let go of it.
unsafe extern "system" fn complete<const K: usize>(o: *mut Obj) -> Hr {
    let handler = d::<Deferral, K>(o).0.lock().unwrap_or_else(|e| e.into_inner()).take();
    match handler {
        Some(h) => slot::<unsafe extern "system" fn(*mut Obj) -> Hr>(h.0, 3)(h.0),
        None => S_OK,
    }
}
static DEFERRAL: Vtbl<7> = vt!(7, Deferral, 0; complete::<0>);
static CLOSABLE: Vtbl<7> = vt!(7, Deferral, 1; complete::<1>);
static IIDS: [(Guid, usize); 2] = [(IID_DEFERRAL, 0), (IID_CLOSABLE, 1)];

unsafe extern "system" fn create(_: *mut Obj, handler: *mut Obj, out: *mut *mut Obj) -> Hr {
    if out.is_null() { return E_INVALIDARG; }
    let h = if handler.is_null() { None } else { Some(P::add(handler)) };
    *out = make(T_DEFERRAL, &[DEFERRAL.0.as_ptr(), CLOSABLE.0.as_ptr()], &IIDS, Deferral(Mutex::new(h)));
    S_OK
}
unsafe extern "system" fn act_none(_: *mut Obj, out: *mut *mut Obj) -> Hr { *out = std::ptr::null_mut(); E_NOTIMPL }
static F0: Vtbl<7> = fvt!(7, 0; act_none);
static F1: Vtbl<7> = fvt!(7, 1; create);

pub unsafe fn factory() -> *mut Obj {
    static FACTORY_IIDS: [(Guid, usize); 2] = [(IID_IACTIVATIONFACTORY, 0), (IID_DEFERRAL_FACTORY, 1)];
    static CELL: OnceLock<usize> = OnceLock::new();
    static_factory(&CELL, &[F0.0.as_ptr(), F1.0.as_ptr()], &FACTORY_IIDS)
}
