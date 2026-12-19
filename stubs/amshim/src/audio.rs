//! Sound streams that stay open. CoreAudioToolbox gets an IAudioSessionControl for every stream it opens, takes its
//! notification off at the end and then forgets to release it. On Windows that costs a few bytes. In Wine the session
//! control holds the IAudioClient, so every song leaves a stream behind in the sound server; after about 150 songs PipeWire
//! has used up its 1024 files, and no program on the computer can play sound any more.
//! So CoreAudioToolbox gets a session control of our own. It lets go of the real one when the notification is taken off and
//! stays valid itself, because the library keeps the pointer and may look at it again.
//!
//! The event of a stream. At the end of a song CoreAudioToolbox closes the event handle first and releases the IAudioClient
//! after that. Windows keeps a reference of its own to the event. Wine keeps the bare number and goes on signalling it every
//! 10 ms until the stream is gone, and by then the number can belong to another thread: if that thread is waiting in select()
//! for a connection, it wakes up too early, frees its buffer, and the answer of the poll is written into whatever lies there
//! now (seen in the TLS context of a request: a crash in crypt32). So Wine gets a duplicate that lives as long as the stream.
use crate::com::*;
use crate::http::{c_addref, c_release, d, make, P};
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

pub const CLSID_DEVICE_ENUMERATOR: Guid = Guid(0xbcde0395, 0xe52f, 0x467c, [0x8e, 0x3d, 0xc4, 0x57, 0x92, 0x91, 0x69, 0x2e]);
const IID_AUDIO_CLIENT: Guid = Guid(0x1cb9ad4c, 0xdbfa, 0x4c32, [0xb1, 0x78, 0xc2, 0xf5, 0x68, 0xa7, 0x03, 0xb2]);
const IID_SESSION_CONTROL: Guid = Guid(0xf4b1a599, 0x7266, 0x4319, [0xa8, 0xca, 0xe7, 0x0a, 0xcb, 0x11, 0xe8, 0xcd]);
const IID_DEVICE_ENUMERATOR: Guid = Guid(0xa95664d2, 0x9614, 0x4f35, [0xa7, 0x46, 0xde, 0x8d, 0xb6, 0x36, 0x17, 0xe6]);
const AUDCLNT_E_NOT_INITIALIZED: Hr = 0x8889_0001u32 as i32;
const T_SESSION: u32 = 120;
const RELEASE: usize = 2;
const SET_EVENT_HANDLE: usize = 13;
const GET_SERVICE: usize = 14;

type GetServiceFn = unsafe extern "system" fn(*mut Obj, *const Guid, *mut *mut Obj) -> Hr;
type ReleaseFn = unsafe extern "system" fn(*mut Obj) -> u32;
type SetEventFn = unsafe extern "system" fn(*mut Obj, *mut c_void) -> Hr;
static REAL_GET_SERVICE: AtomicUsize = AtomicUsize::new(0);
static REAL_RELEASE: AtomicUsize = AtomicUsize::new(0);
static REAL_SET_EVENT: AtomicUsize = AtomicUsize::new(0);
/// An audio client and our duplicate of its event. Addresses and handles come back; `number` does not.
struct Event { client: usize, event: usize, number: usize }
/// Newest last.
static EVENTS: Mutex<Vec<Event>> = Mutex::new(Vec::new());
static NEXT: AtomicUsize = AtomicUsize::new(0);

#[link(name = "ntdll")]
extern "system" { fn RtlCaptureStackBackTrace(skip: u32, n: u32, frames: *mut *mut c_void, hash: *mut u32) -> u16; }
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(n: *const u16) -> *mut c_void;
    fn GetModuleHandleExW(flags: u32, a: *const c_void, out: *mut *mut c_void) -> i32;
    fn GetCurrentProcess() -> *mut c_void;
    fn DuplicateHandle(sp: *mut c_void, h: *mut c_void, tp: *mut c_void, out: *mut *mut c_void, access: u32, inherit: i32, opts: u32) -> i32;
    fn CloseHandle(h: *mut c_void) -> i32;
}

/// Called with every device enumerator the process makes: puts our functions into the table all audio clients share.
pub unsafe fn watch(e: *mut Obj) {
    if REAL_GET_SERVICE.load(Ordering::Acquire) != 0 { return; }
    let e = P(qi(e, &IID_DEVICE_ENUMERATOR));
    if e.0.is_null() { return; }
    let (mut dev, mut client) = (std::ptr::null_mut(), std::ptr::null_mut());
    slot::<unsafe extern "system" fn(*mut Obj, i32, i32, *mut *mut Obj) -> Hr>(e.0, 4)(e.0, 0, 1, &mut dev);
    if dev.is_null() { return; }    /* no sound output yet: the next enumerator tries again */
    let dev = P(dev);
    slot::<unsafe extern "system" fn(*mut Obj, *const Guid, u32, *mut c_void, *mut *mut Obj) -> Hr>(dev.0, 3)(dev.0, &IID_AUDIO_CLIENT, 1, std::ptr::null_mut(), &mut client);
    if client.is_null() { return; }
    let client = P(client);
    let real = *(*client.0).vtbl.add(GET_SERVICE) as usize;
    if REAL_GET_SERVICE.compare_exchange(0, real, Ordering::AcqRel, Ordering::Acquire).is_ok() {
        let table = (*client.0).vtbl;
        REAL_RELEASE.store(*table.add(RELEASE) as usize, Ordering::Release);
        REAL_SET_EVENT.store(*table.add(SET_EVENT_HANDLE) as usize, Ordering::Release);
        patch_vtbl(client.0, RELEASE, release_client as *const ());
        patch_vtbl(client.0, SET_EVENT_HANDLE, set_event_handle as *const ());
        patch_vtbl(client.0, GET_SERVICE, get_service as *const ());
    }
}

unsafe extern "system" fn set_event_handle(client: *mut Obj, event: *mut c_void) -> Hr {
    let real: SetEventFn = std::mem::transmute(REAL_SET_EVENT.load(Ordering::Acquire));
    let (me, mut own) = (GetCurrentProcess(), std::ptr::null_mut());
    if event.is_null() || DuplicateHandle(me, event, me, &mut own, 0, 0, 2) == 0 { return real(client, event); }
    let hr = real(client, own);
    if hr < 0 { CloseHandle(own); return hr; }
    let e = Event { client: client as usize, event: own as usize, number: NEXT.fetch_add(1, Ordering::Relaxed) };
    EVENTS.lock().unwrap_or_else(|e| e.into_inner()).push(e);
    hr
}
/// With the last reference the stream and its timer are gone, and the event can go too. Its entry is looked up before that,
/// while the address still belongs to this client: as soon as Wine has freed it, another thread can get a new client there.
/// Only the thread that takes the entry out of the list closes the handle. The lock is not held during Wine's Release, which
/// waits for the timer and for the sound server.
unsafe extern "system" fn release_client(client: *mut Obj) -> u32 {
    let real: ReleaseFn = std::mem::transmute(REAL_RELEASE.load(Ordering::Acquire));
    let entry = EVENTS.lock().unwrap_or_else(|e| e.into_inner()).iter().rev().find(|e| e.client == client as usize).map(|e| e.number);
    let left = real(client);
    if let (0, Some(number)) = (left, entry) {
        let mut l = EVENTS.lock().unwrap_or_else(|e| e.into_inner());
        let mine = l.iter().position(|e| e.number == number).map(|i| l.remove(i));
        drop(l);
        if let Some(e) = mine { CloseHandle(e.event as *mut c_void); }
    }
    left
}

unsafe fn called_by_core_audio() -> bool {
    let name: Vec<u16> = "CoreAudioToolbox.dll\0".encode_utf16().collect();
    let lib = GetModuleHandleW(name.as_ptr());
    let mut f = [std::ptr::null_mut(); 5];
    let n = RtlCaptureStackBackTrace(0, f.len() as u32, f.as_mut_ptr(), std::ptr::null_mut()) as usize;
    !lib.is_null() && f[..n].iter().any(|a| { let mut m = std::ptr::null_mut(); GetModuleHandleExW(4 | 2, *a, &mut m) != 0 && m == lib })
}

unsafe extern "system" fn get_service(client: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    let real: GetServiceFn = std::mem::transmute(REAL_GET_SERVICE.load(Ordering::Acquire));
    let hr = real(client, iid, out);
    if hr >= 0 && *iid == IID_SESSION_CONTROL && !(*out).is_null() && called_by_core_audio() {
        *out = make(T_SESSION, &[SESSION.0.as_ptr()], &[(IID_SESSION_CONTROL, 0)], Session(Mutex::new(Some(P(*out)))));
    }
    hr
}

/// The real session control, until the notification is taken off.
struct Session(Mutex<Option<P>>);

unsafe fn real(o: *mut Obj) -> Option<P> { d::<Session, 0>(o).0.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|p| P::add(p.0)) }

unsafe extern "system" fn query(o: *mut Obj, iid: *const Guid, out: *mut *mut Obj) -> Hr {
    if *iid == IID_IUNKNOWN || *iid == IID_SESSION_CONTROL { c_addref::<Session, 0>(o); *out = o; return S_OK; }
    *out = real(o).map_or(std::ptr::null_mut(), |r| qi(r.0, &*iid));
    if (*out).is_null() { E_NOINTERFACE } else { S_OK }
}
/// Every method but the last one goes to the real object; none of them has more than two arguments.
unsafe extern "system" fn forward<const I: usize>(o: *mut Obj, a: usize, b: usize) -> Hr {
    match real(o) {
        Some(r) => slot::<unsafe extern "system" fn(*mut Obj, usize, usize) -> Hr>(r.0, I)(r.0, a, b),
        None => AUDCLNT_E_NOT_INITIALIZED,
    }
}
unsafe extern "system" fn unregister(o: *mut Obj, events: *mut Obj) -> Hr {
    let r = d::<Session, 0>(o).0.lock().unwrap_or_else(|e| e.into_inner()).take();
    match r {
        Some(r) => slot::<unsafe extern "system" fn(*mut Obj, *mut Obj) -> Hr>(r.0, 11)(r.0, events),
        None => S_OK,
    }
}
static SESSION: Vtbl<12> = Vtbl([
    query as *const (), c_addref::<Session, 0> as *const (), c_release::<Session, 0> as *const (),
    forward::<3> as *const (), forward::<4> as *const (), forward::<5> as *const (), forward::<6> as *const (), forward::<7> as *const (),
    forward::<8> as *const (), forward::<9> as *const (), forward::<10> as *const (), unregister as *const (),
]);
