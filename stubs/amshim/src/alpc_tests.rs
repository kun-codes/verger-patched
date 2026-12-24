use super::*;
use std::ptr::{null, null_mut};

#[repr(C)]
struct Buf { h: PortMessage, data: [u8; 64] }

fn buf(data: &[u8]) -> Buf {
    let mut b = Buf { h: PortMessage::default(), data: [0; 64] };
    b.data[..data.len()].copy_from_slice(data);
    b.h.data_len = data.len() as u16;
    b.h.total_len = (HDR + data.len()) as u16;
    b
}

fn ustr(s: &[u16]) -> UnicodeString { UnicodeString { len: (s.len() * 2) as u16, max: (s.len() * 2) as u16, buf: s.as_ptr() } }

unsafe fn recv(port: *mut c_void, ctx_out: Option<&mut usize>) -> (Buf, Ntstatus) {
    let mut b = buf(&[]);
    let mut len = std::mem::size_of::<Buf>();
    let mut attrs = [0u64; 16];
    let a = attrs.as_mut_ptr() as *mut u32;
    let mut need = 0;
    assert_eq!(AlpcInitializeMessageAttribute(ATTR_CONTEXT, a, 128, &mut need), OK);
    let zero = 0i64;
    let st = NtAlpcSendWaitReceivePort(port, 0, null_mut(), null_mut(), &mut b.h, &mut len, a, &zero);
    if let Some(c) = ctx_out { *c = (*(AlpcGetMessageAttribute(a, ATTR_CONTEXT) as *const ContextAttr)).port_context; }
    (b, st)
}

#[test]
fn full_conversation() {
    unsafe {
        let name: Vec<u16> = "\\RPC Control\\test".encode_utf16().collect();
        let us = ustr(&name);
        let oa = ObjectAttributes { length: 48, root: null_mut(), name: &us };
        let mut server = null_mut();
        assert_eq!(NtAlpcCreatePort(&mut server, &oa, null()), OK);

        let mut c = buf(&[7; 24]);
        let mut client = null_mut();
        let st = NtAlpcConnectPort(&mut client, &us, null(), null(), 0, null(), &mut c.h, null_mut(), null_mut(), null_mut(), null());
        assert_eq!(st, OK);
        assert_eq!(recv(client, None).1, TIMEOUT, "no reply before accept");

        let (mut req, st) = recv(server, None);
        assert_eq!(st, OK);
        assert_eq!(req.h.ty, LPC_CONNECTION_REQUEST);
        assert_eq!(req.h.data_len, 24);
        req.data[12] = 1;
        let mut comm = null_mut();
        assert_eq!(NtAlpcAcceptConnectPort(&mut comm, server, 0, null(), null(), 0xC0FFEE as _, &mut req.h, null_mut(), 1), OK);
        let (rep, _) = recv(client, None);
        assert_eq!(rep.h.ty, LPC_CONNECTION_REPLY);
        assert_eq!(rep.data[12], 1);

        let srv = server as usize;
        let t = std::thread::spawn(move || {
            let mut ctx = 0;
            let (got, st) = loop {
                let r = recv(srv as _, Some(&mut ctx));
                if r.1 != TIMEOUT { break r; }
            };
            assert_eq!(st, OK);
            assert_eq!(got.h.ty, LPC_REQUEST | LPC_CONTINUATION_REQUIRED);
            assert_eq!(ctx, 0xC0FFEE, "server sees the accept context");
            let mut r = buf(&[9, 9]);
            r.h.msg_id = got.h.msg_id;
            assert_eq!(NtAlpcSendWaitReceivePort(srv as _, 0x10000, &mut r.h, null_mut(), null_mut(), null_mut(), null_mut(), null()), OK);
        });
        let mut q = buf(&[1, 2, 3]);
        let mut a = buf(&[]);
        let mut alen = std::mem::size_of::<Buf>();
        let st = NtAlpcSendWaitReceivePort(client, 0x20000, &mut q.h, null_mut(), &mut a.h, &mut alen, null_mut(), null());
        t.join().unwrap();
        assert_eq!(st, OK);
        assert_eq!(a.h.ty, LPC_REPLY);
        assert_eq!(&a.data[..2], &[9, 9]);

        let mut d = buf(&[5]);
        assert_eq!(NtAlpcSendWaitReceivePort(comm, 0x10000, &mut d.h, null_mut(), null_mut(), null_mut(), null_mut(), null()), OK);
        let (got, _) = recv(client, None);
        assert_eq!((got.h.ty, got.data[0]), (LPC_DATAGRAM, 5));

        let mut d = buf(&[1; 30]);
        NtAlpcSendWaitReceivePort(comm, 0, &mut d.h, null_mut(), null_mut(), null_mut(), null_mut(), null());
        let mut small = buf(&[]);
        let mut len = HDR + 4;
        assert_eq!(NtAlpcSendWaitReceivePort(client, 0, null_mut(), null_mut(), &mut small.h, &mut len, null_mut(), null()), BUFFER_TOO_SMALL);
        assert_eq!(len, HDR + 30);
        assert_eq!(recv(client, None).0.h.data_len, 30);

        let mut q = buf(&[1]);
        let ms = -10_000i64 * 20;
        assert_eq!(NtAlpcSendWaitReceivePort(client, 0x20000, &mut q.h, null_mut(), &mut a.h, &mut alen, null_mut(), &ms), TIMEOUT);

        recv(server, None);
        assert_eq!(NtAlpcDisconnectPort(comm, 0), OK);
        assert_eq!(recv(client, None).0.h.ty, LPC_PORT_CLOSED);

        let other: Vec<u16> = "nope".encode_utf16().collect();
        let mut h = null_mut();
        assert_eq!(NtAlpcConnectPort(&mut h, &ustr(&other), null(), null(), 0x20000, null(), null_mut(), null_mut(), null_mut(), null_mut(), null()), NAME_NOT_FOUND);
    }
}

#[test]
fn signals_through_private_handle() {
    let p = st().new_port(Kind::Connection, Vec::new(), 0, 0);
    p.push(Msg { bytes: empty_msg(LPC_DATAGRAM, 0), ctx: 0 });
    let last = ev::LAST_SET.with(|c| c.get());
    assert_eq!(last, p.own);
    assert_ne!(last, p.h);
}

#[test]
fn a_waitable_port_says_that_it_is_empty() {
    unsafe {
        let name: Vec<u16> = "\\RPC Control\\waitable".encode_utf16().collect();
        let us = ustr(&name);
        let oa = ObjectAttributes { length: 48, root: null_mut(), name: &us };
        let flags = [0x70000u32; 18];
        let pa = flags.as_ptr() as *const c_void;
        let (mut server, mut client, mut comm) = (null_mut(), null_mut(), null_mut());
        assert_eq!(NtAlpcCreatePort(&mut server, &oa, pa), OK);
        let read = |port| {   // as CoreMessaging does: without a time limit
            let mut b = buf(&[]);
            let mut len = std::mem::size_of::<Buf>();
            (NtAlpcSendWaitReceivePort(port, 0, null_mut(), null_mut(), &mut b.h, &mut len, null_mut(), null()), b)
        };
        assert_eq!(read(server).0, UNSUCCESSFUL);
        let mut c = buf(&[7; 24]);
        assert_eq!(NtAlpcConnectPort(&mut client, &us, null(), pa, 0, null(), &mut c.h, null_mut(), null_mut(), null_mut(), null()), OK);
        let (st, mut req) = read(server);
        assert_eq!((st, req.h.ty), (OK, LPC_CONNECTION_REQUEST));
        assert_eq!(NtAlpcAcceptConnectPort(&mut comm, server, 0, null(), null(), null_mut(), &mut req.h, null_mut(), 1), OK);
        assert_eq!(read(client).1.h.ty, LPC_CONNECTION_REPLY);
        assert_eq!(read(client).0, UNSUCCESSFUL);
        for i in 1..=2 { assert_eq!(NtAlpcSendWaitReceivePort(comm, 0x10000, &mut buf(&[i]).h, null_mut(), null_mut(), null_mut(), null_mut(), null()), OK); }
        assert_eq!([read(client).1.data[0], read(client).1.data[0]], [1, 2]);
        assert_eq!(read(client).0, UNSUCCESSFUL);
    }
}
