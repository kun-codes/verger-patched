use std::collections::{HashMap, VecDeque};
use std::ffi::c_void;
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

type Ntstatus = i32;
pub const OK: Ntstatus = 0;
pub const TIMEOUT: Ntstatus = 0x102;
pub const UNSUCCESSFUL: Ntstatus = 0xC000_0001u32 as i32;
pub const BUFFER_TOO_SMALL: Ntstatus = 0xC000_0023u32 as i32;
pub const INVALID_HANDLE: Ntstatus = 0xC000_0008u32 as i32;
pub const INVALID_PARAMETER: Ntstatus = 0xC000_000Du32 as i32;
pub const NAME_NOT_FOUND: Ntstatus = 0xC000_0034u32 as i32;
pub const PORT_DISCONNECTED: Ntstatus = 0xC000_0037u32 as i32;
pub const CONNECTION_REFUSED: Ntstatus = 0xC000_0041u32 as i32;

pub const LPC_REQUEST: u16 = 1;
pub const LPC_REPLY: u16 = 2;
pub const LPC_DATAGRAM: u16 = 3;
pub const LPC_PORT_CLOSED: u16 = 5;
pub const LPC_CONNECTION_REQUEST: u16 = 10;
pub const LPC_CONNECTION_REPLY: u16 = 11;
pub const LPC_CONNECTION_REFUSED: u16 = 12;
pub const LPC_CONTINUATION_REQUIRED: u16 = 0x2000;

const MSGFLG_SYNC_REQUEST: u32 = 0x20000;
const SYNC_CONNECTION: u32 = 0x20000;
pub const HDR: usize = 40;
pub const WAITABLE_PORT: u32 = 0x40000;   // in the port's attributes: its owner waits on the handle and reads when that is signalled

pub const ATTR_CONTEXT: u32 = 0x2000_0000;
const ATTR_SIZES: [(u32, usize); 7] = [
    (0x8000_0000, 24),
    (0x4000_0000, 32),
    (0x2000_0000, 32),
    (0x1000_0000, 24),
    (0x0800_0000, 24),
    (0x0400_0000, 8),
    (0x0200_0000, 8),
];

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct PortMessage {
    pub data_len: u16,
    pub total_len: u16,
    pub ty: u16,
    pub data_info_off: u16,
    pub pid: usize,
    pub tid: usize,
    pub msg_id: u32,
    pub pad: u32,
    pub callback: usize,
}
const _: () = assert!(std::mem::size_of::<PortMessage>() == HDR);

#[repr(C)]
pub struct ContextAttr {
    pub port_context: usize,
    pub message_context: usize,
    pub sequence: u32,
    pub message_id: u32,
    pub callback_id: u32,
}

#[repr(C)]
pub struct UnicodeString {
    len: u16,
    max: u16,
    buf: *const u16,
}

#[repr(C)]
pub struct ObjectAttributes {
    length: u32,
    root: *mut c_void,
    name: *const UnicodeString,
}

#[cfg(windows)]
fn trace(s: &str) { crate::diag::trace(s) }
#[cfg(not(windows))]
fn trace(_: &str) {}

#[cfg(windows)]
mod ev {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateEventW(a: *mut c_void, manual: i32, initial: i32, name: *const u16) -> *mut c_void;
        fn SetEvent(h: *mut c_void) -> i32;
        fn ResetEvent(h: *mut c_void) -> i32;
        fn GetCurrentProcess() -> *mut c_void;
        fn DuplicateHandle(sp: *mut c_void, h: *mut c_void, tp: *mut c_void, out: *mut *mut c_void, access: u32, inherit: i32, opts: u32) -> i32;
        fn GetCurrentProcessId() -> u32;
        fn GetCurrentThreadId() -> u32;
    }
    #[link(name = "advapi32")]
    extern "system" {
        fn ImpersonateSelf(level: u32) -> i32;
    }
    pub fn create() -> usize { unsafe { CreateEventW(std::ptr::null_mut(), 1, 0, std::ptr::null()) as usize } }
    pub fn dup(h: usize) -> usize {
        let mut out = std::ptr::null_mut();
        unsafe { DuplicateHandle(GetCurrentProcess(), h as _, GetCurrentProcess(), &mut out, 0, 0, 2) };
        if out.is_null() { h } else { out as usize }
    }
    pub fn set(h: usize, on: bool) { unsafe { if on { SetEvent(h as _) } else { ResetEvent(h as _) }; } }
    pub fn impersonate_self() { unsafe { ImpersonateSelf(2) }; }
    pub fn ids() -> (usize, usize) { unsafe { (GetCurrentProcessId() as usize, GetCurrentThreadId() as usize) } }
}

#[cfg(not(windows))]
mod ev {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0x1000);
    pub fn create() -> usize { NEXT.fetch_add(4, Ordering::Relaxed) }
    pub fn dup(h: usize) -> usize { h + 2 }
    thread_local! { pub static LAST_SET: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
    pub fn set(h: usize, _: bool) { LAST_SET.with(|c| c.set(h)); }
    pub fn impersonate_self() {}
    pub fn ids() -> (usize, usize) { (1, 2) }
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum Kind { Connection, ServerComm, Client }

struct Msg {
    bytes: Vec<u8>,
    ctx: usize,
}

struct Port {
    h: usize,
    own: usize,
    kind: Kind,
    name: Vec<u16>,
    ctx: usize,
    waitable: bool,
    q: Mutex<VecDeque<Msg>>,
    cv: Condvar,
    peer: Mutex<Weak<Port>>,
    conn: Mutex<Weak<Port>>,
}

#[derive(Default)]
struct Slot { v: Mutex<Option<Vec<u8>>>, cv: Condvar }

struct PendingConn { client: Arc<Port>, sync: Option<Arc<Slot>> }

#[derive(Default)]
struct State {
    ports: HashMap<usize, Arc<Port>>,
    conns: HashMap<u32, PendingConn>,
    replies: HashMap<u32, Arc<Slot>>,
    next_id: u32,
    seq: u32,
}

fn st() -> MutexGuard<'static, State> {
    static S: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State { next_id: 0x100, ..Default::default() }));
    lock(&S)
}

impl State {
    fn id(&mut self) -> u32 { self.next_id = self.next_id.wrapping_add(1).max(0x100); self.next_id }
    fn new_port(&mut self, kind: Kind, name: Vec<u16>, ctx: usize, flags: u32) -> Arc<Port> {
        let h = ev::create();
        let p = Arc::new(Port {
            h, own: ev::dup(h), kind, name, ctx, waitable: flags & WAITABLE_PORT != 0,
            q: Mutex::new(VecDeque::new()), cv: Condvar::new(),
            peer: Mutex::new(Weak::new()), conn: Mutex::new(Weak::new()),
        });
        if self.ports.insert(p.h, p.clone()).is_some() { trace(&format!("alpc: handle {:#x} reused by a new port", p.h)); }
        p
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

impl Port {
    fn push(&self, m: Msg) {
        let mut q = lock(&self.q);
        q.push_back(m);
        ev::set(self.own, true);
        self.cv.notify_all();
    }
}

unsafe fn deadline(t: *const i64) -> Option<Instant> {
    if t.is_null() { return None; }
    let v = *t;
    let d = if v < 0 { Duration::from_nanos((-(v as i128) * 100) as u64) } else { Duration::ZERO };
    Some(Instant::now() + d)
}

fn wait_slot(s: &Slot, dl: Option<Instant>) -> Option<Vec<u8>> {
    let mut g = lock(&s.v);
    loop {
        if let Some(v) = g.take() { return Some(v); }
        match dl {
            None => g = s.cv.wait(g).unwrap_or_else(|e| e.into_inner()),
            Some(dl) => {
                let now = Instant::now();
                if now >= dl { return None; }
                g = s.cv.wait_timeout(g, dl - now).unwrap_or_else(|e| e.into_inner()).0;
            }
        }
    }
}

fn fill(s: &Slot, v: Vec<u8>) { *lock(&s.v) = Some(v); s.cv.notify_all(); }

unsafe fn read_msg(m: *const PortMessage) -> Vec<u8> {
    let n = HDR + (*m).data_len as usize;
    std::slice::from_raw_parts(m as *const u8, n).to_vec()
}

fn set_hdr(b: &mut [u8], ty: u16, id: u32) {
    let (pid, tid) = ev::ids();
    let dl = (b.len() - HDR) as u16;
    let h = unsafe { &mut *(b.as_mut_ptr() as *mut PortMessage) };
    h.data_len = dl;
    h.total_len = dl + HDR as u16;
    h.ty = ty;
    h.data_info_off = 0;
    h.pid = pid;
    h.tid = tid;
    h.msg_id = id;
    h.callback = 0;
}

fn empty_msg(ty: u16, id: u32) -> Vec<u8> { let mut b = vec![0u8; HDR]; set_hdr(&mut b, ty, id); b }

unsafe fn put_msg(b: &[u8], out: *mut PortMessage, len: *mut usize) -> Ntstatus {
    if out.is_null() { return OK; }
    if !len.is_null() {
        if *len < b.len() { *len = b.len(); return BUFFER_TOO_SMALL; }
        *len = b.len();
    }
    std::ptr::copy_nonoverlapping(b.as_ptr(), out as *mut u8, b.len());
    OK
}

unsafe fn attr_ptr(a: *mut u32, flag: u32) -> *mut u8 {
    if a.is_null() || *a & flag == 0 { return std::ptr::null_mut(); }
    let mut off = 8;
    for (f, sz) in ATTR_SIZES {
        if f == flag { return (a as *mut u8).add(off); }
        if *a & f != 0 { off += sz; }
    }
    std::ptr::null_mut()
}

unsafe fn name_of(u: *const UnicodeString) -> Vec<u16> {
    if u.is_null() || (*u).buf.is_null() { return Vec::new(); }
    std::slice::from_raw_parts((*u).buf, (*u).len as usize / 2).to_vec()
}

unsafe fn port_flags(pa: *const c_void) -> u32 { if pa.is_null() { 0 } else { *(pa as *const u32) } }

fn lookup(h: *mut c_void) -> Option<Arc<Port>> { st().ports.get(&(h as usize)).cloned() }

#[no_mangle]
pub unsafe extern "system" fn AlpcInitializeMessageAttribute(flags: u32, buf: *mut u32, size: usize, req: *mut usize) -> Ntstatus {
    let need = 8 + ATTR_SIZES.iter().filter(|(f, _)| flags & f != 0).map(|(_, s)| s).sum::<usize>();
    if !req.is_null() { *req = need; }
    if buf.is_null() || size < need { return BUFFER_TOO_SMALL; }
    *buf = flags;
    *buf.add(1) = 0;
    OK
}

#[no_mangle]
pub unsafe extern "system" fn AlpcGetMessageAttribute(buf: *mut u32, flag: u32) -> *mut c_void { attr_ptr(buf, flag) as _ }

#[no_mangle]
pub unsafe extern "system" fn NtAlpcCreatePort(out: *mut *mut c_void, oa: *const ObjectAttributes, pa: *const c_void) -> Ntstatus {
    if out.is_null() { return INVALID_PARAMETER; }
    let name = if oa.is_null() { Vec::new() } else { name_of((*oa).name) };
    let p = st().new_port(Kind::Connection, name, 0, port_flags(pa));
    *out = p.h as _;
    OK
}

#[no_mangle]
pub unsafe extern "system" fn NtAlpcConnectPort(
    out: *mut *mut c_void, name: *const UnicodeString, _oa: *const c_void, pa: *const c_void, flags: u32,
    _sid: *const c_void, cmsg: *mut PortMessage, len: *mut usize, _oattr: *mut u32, _iattr: *mut u32, timeout: *const i64,
) -> Ntstatus {
    if out.is_null() { return INVALID_PARAMETER; }
    let want = name_of(name);
    let mut s = st();
    let Some(server) = s.ports.values().find(|p| p.kind == Kind::Connection && !want.is_empty() && p.name == want).cloned() else {
        return NAME_NOT_FOUND;
    };
    let client = s.new_port(Kind::Client, Vec::new(), 0, port_flags(pa));
    *lock(&client.conn) = Arc::downgrade(&server);
    let id = s.id();
    let mut req = if cmsg.is_null() { vec![0u8; HDR] } else { read_msg(cmsg) };
    set_hdr(&mut req, LPC_CONNECTION_REQUEST, id);
    let sync = (flags & SYNC_CONNECTION != 0).then(|| Arc::new(Slot::default()));
    s.conns.insert(id, PendingConn { client: client.clone(), sync: sync.clone() });
    drop(s);
    server.push(Msg { bytes: req, ctx: 0 });
    *out = client.h as _;
    let Some(slot) = sync else { return OK };
    let Some(reply) = wait_slot(&slot, deadline(timeout)) else {
        st().conns.remove(&id);
        return TIMEOUT;
    };
    let ty = (*(reply.as_ptr() as *const PortMessage)).ty;
    put_msg(&reply, cmsg, len);
    if ty == LPC_CONNECTION_REPLY { OK } else { CONNECTION_REFUSED }
}

#[no_mangle]
pub unsafe extern "system" fn NtAlpcAcceptConnectPort(
    out: *mut *mut c_void, conn: *mut c_void, _flags: u32, _oa: *const c_void, pa: *const c_void, ctx: *mut c_void,
    req: *mut PortMessage, _attrs: *mut u32, accept: u8,
) -> Ntstatus {
    if req.is_null() { return INVALID_PARAMETER; }
    let id = (*req).msg_id;
    let mut s = st();
    let Some(pc) = s.conns.remove(&id) else { return PORT_DISCONNECTED };
    let mut reply = read_msg(req);
    let ty = if accept != 0 { LPC_CONNECTION_REPLY } else { LPC_CONNECTION_REFUSED };
    set_hdr(&mut reply, ty, id);
    if accept != 0 {
        let sp = s.new_port(Kind::ServerComm, Vec::new(), ctx as usize, port_flags(pa));
        *lock(&sp.peer) = Arc::downgrade(&pc.client);
        *lock(&sp.conn) = s.ports.get(&(conn as usize)).map(Arc::downgrade).unwrap_or_default();
        *lock(&pc.client.peer) = Arc::downgrade(&sp);
        if !out.is_null() { *out = sp.h as _; }
    } else if !out.is_null() {
        *out = std::ptr::null_mut();
    }
    drop(s);
    match pc.sync {
        Some(slot) => fill(&slot, reply),
        None => pc.client.push(Msg { bytes: reply, ctx: 0 }),
    }
    OK
}

#[no_mangle]
pub unsafe extern "system" fn NtAlpcSendWaitReceivePort(
    port: *mut c_void, flags: u32, smsg: *mut PortMessage, _sattr: *mut u32,
    rmsg: *mut PortMessage, rlen: *mut usize, rattr: *mut u32, timeout: *const i64,
) -> Ntstatus {
    let Some(p) = lookup(port) else { return INVALID_HANDLE };
    if !smsg.is_null() {
        let id = (*smsg).msg_id;
        let mut bytes = read_msg(smsg);
        if id != 0 {
            set_hdr(&mut bytes, LPC_REPLY, id);
            if let Some(slot) = st().replies.remove(&id) { fill(&slot, bytes); }
            if rmsg.is_null() { return OK; }
        } else {
            let (target, ctx) = match p.kind {
                Kind::Client => (lock(&p.conn).upgrade(), lock(&p.peer).upgrade().map_or(0, |sp| sp.ctx)),
                Kind::ServerComm => (lock(&p.peer).upgrade(), 0),
                Kind::Connection => return OK,
            };
            if p.kind == Kind::Client && lock(&p.peer).upgrade().is_none() { return PORT_DISCONNECTED; }
            let Some(target) = target else { return PORT_DISCONNECTED };
            let sync = flags & MSGFLG_SYNC_REQUEST != 0;
            let (slot, nid) = {
                let mut s = st();
                let nid = s.id();
                let slot = sync.then(|| { let sl = Arc::new(Slot::default()); s.replies.insert(nid, sl.clone()); sl });
                (slot, nid)
            };
            set_hdr(&mut bytes, if sync { LPC_REQUEST | LPC_CONTINUATION_REQUIRED } else { LPC_DATAGRAM }, nid);
            (*smsg).msg_id = 0;
            target.push(Msg { bytes, ctx });
            if let Some(slot) = slot {
                let Some(reply) = wait_slot(&slot, deadline(timeout)) else {
                    st().replies.remove(&nid);
                    return TIMEOUT;
                };
                return put_msg(&reply, rmsg, rlen);
            }
        }
    }
    if rmsg.is_null() { return OK; }
    let dl = deadline(timeout);
    let mut q = lock(&p.q);
    loop {
        if let Some(m) = q.front() {
            if !rlen.is_null() && *rlen < m.bytes.len() { *rlen = m.bytes.len(); return BUFFER_TOO_SMALL; }
            let m = q.pop_front().unwrap();
            if q.is_empty() { ev::set(p.own, false); }
            drop(q);
            put_msg(&m.bytes, rmsg, rlen);
            let c = attr_ptr(rattr, ATTR_CONTEXT) as *mut ContextAttr;
            if !c.is_null() {
                let mut s = st();
                s.seq = s.seq.wrapping_add(1);
                *c = ContextAttr { port_context: m.ctx, message_context: 0, sequence: s.seq, message_id: (*rmsg).msg_id, callback_id: 0 };
                *rattr.add(1) |= ATTR_CONTEXT;
            }
            return OK;
        }
        match dl {
            // CoreMessaging reads until it is told so that nothing is left; waiting here for the next message stopped the program's
            // window for good as soon as its port had got a first one.
            None if p.waitable => return UNSUCCESSFUL,
            None => q = p.cv.wait(q).unwrap_or_else(|e| e.into_inner()),
            Some(dl) => {
                let now = Instant::now();
                if now >= dl { return TIMEOUT; }
                q = p.cv.wait_timeout(q, dl - now).unwrap_or_else(|e| e.into_inner()).0;
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "system" fn NtAlpcDisconnectPort(port: *mut c_void, _flags: u32) -> Ntstatus {
    let Some(p) = lookup(port) else { return INVALID_HANDLE };
    let peer = std::mem::take(&mut *lock(&p.peer)).upgrade();
    if let Some(peer) = peer {
        *lock(&peer.peer) = Weak::new();
        peer.push(Msg { bytes: empty_msg(LPC_PORT_CLOSED, 0), ctx: p.ctx });
    }
    OK
}

#[no_mangle]
pub unsafe extern "system" fn NtAlpcImpersonateClientOfPort(_port: *mut c_void, _msg: *mut c_void, _flags: u32) -> Ntstatus {
    ev::impersonate_self();
    OK
}

#[no_mangle]
pub unsafe extern "system" fn NtAlpcQueryInformation(_port: *mut c_void, _class: u32, buf: *mut u8, len: u32, ret: *mut u32) -> Ntstatus {
    if !buf.is_null() { std::ptr::write_bytes(buf, 0, len as usize); }
    if !ret.is_null() { *ret = len; }
    OK
}

#[cfg(test)]
#[path = "alpc_tests.rs"]
mod tests;
