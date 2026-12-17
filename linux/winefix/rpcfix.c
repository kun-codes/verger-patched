/* SPDX-License-Identifier: LGPL-2.1-or-later
 * This file follows Wine's dlls/rpcrt4/rpc_transport.c closely, Copyright the Wine project authors (https://www.winehq.org),
 * changed on 16 and 17 December 2026. Unlike the rest of this repository it is under the GNU Lesser General Public License,
 * version 2.1 or later: see COPYING.LIB next to it. It comes without any warranty.
 *
 * Replacement for three functions of Wine 11.18's rpc_transport.c (named-pipe transport, also used by ncalrpc).
 * Difference to Wine: the result block starts as "pending", and when the wait ends while the block still says "pending",
 * the code goes on waiting. Wine reads the block without a check and ends the process when its content makes no sense:
 *     err:msvcrt:_wassert (L"io_status.Information == count", ... rpc_transport.c, 424)
 * rpcfix.py puts the compiled code into the free space at the end of .text and redirects the three functions to it. */
#include <windows.h>
#include <winternl.h>

#define PENDING ((NTSTATUS)0x00000103)
#define OVERFLOW_ ((NTSTATUS)0x80000005)
#define CANCELLED ((NTSTATUS)0xC0000120)

typedef struct {                 /* RpcConnection_np, offsets taken from the disassembly of this build */
    BYTE common[0xe0];
    HANDLE pipe;                 /* 0xe0 */
    BYTE listen[0x10];
    IO_STATUS_BLOCK io;          /* 0xf8 */
    HANDLE event_cache;          /* 0x108 */
    volatile LONG read_closed;   /* 0x110 */
} CONN;
_Static_assert(__builtin_offsetof(CONN, pipe) == 0xe0 && __builtin_offsetof(CONN, io) == 0xf8 &&
               __builtin_offsetof(CONN, event_cache) == 0x108 && __builtin_offsetof(CONN, read_closed) == 0x110, "layout");

__declspec(dllimport) NTSTATUS NTAPI NtReadFile(HANDLE, HANDLE, PVOID, PVOID, IO_STATUS_BLOCK *, PVOID, ULONG, LARGE_INTEGER *, ULONG *);
__declspec(dllimport) NTSTATUS NTAPI NtWriteFile(HANDLE, HANDLE, PVOID, PVOID, IO_STATUS_BLOCK *, const void *, ULONG, LARGE_INTEGER *, ULONG *);
__declspec(dllimport) NTSTATUS NTAPI NtCancelIoFileEx(HANDLE, IO_STATUS_BLOCK *, IO_STATUS_BLOCK *);

/* One line in the log each time the repair was needed (Verger's log shows OutputDebugString). */
static __attribute__((noinline)) void note(const char *text)
{
    HMODULE k = GetModuleHandleW(L"kernel32.dll");
    void (WINAPI *out)(const char *) = k ? (void (WINAPI *)(const char *))GetProcAddress(k, "OutputDebugStringA") : NULL;
    if (out) out(text);
}

static HANDLE get_event(CONN *c)
{
    HANDLE e = InterlockedExchangePointer(&c->event_cache, NULL);
    return e ? e : CreateEventW(NULL, TRUE, FALSE, NULL);
}

static void put_event(CONN *c, HANDLE e)
{
    e = InterlockedExchangePointer(&c->event_cache, e);
    if (e) CloseHandle(e);
}

/* Returns the final status. The event is only a hint when to look; what counts is the block, which Wine fills before it sets
 * the event. An event that does not fit the block (set too early, or not set although the block is filled) is not trusted
 * any more: its handle may have been closed and given to somebody else. It is neither used nor closed again (*e = NULL). */
static __attribute__((noinline)) NTSTATUS finish(HANDLE *e, volatile IO_STATUS_BLOCK *io)
{
    unsigned int i;
    DWORD w;

    while ((w = WaitForSingleObject(*e, 1000)) == WAIT_TIMEOUT && io->Status == PENDING) ;
    if (w == WAIT_OBJECT_0 && io->Status != PENDING) return io->Status;
    *e = NULL;
    if (io->Status == PENDING) note("verger-rpcfix: pipe wait ended early, waiting again\n");
    for (i = 0; io->Status == PENDING; i++) Sleep(i < 200 ? 1 : 10);
    return io->Status;
}

int np_write(CONN *c, const void *buffer, unsigned int count)
{
    volatile IO_STATUS_BLOCK io;
    NTSTATUS status;
    HANDLE e = get_event(c);

    if (!e) return -1;
    io.Status = PENDING;
    io.Information = 0;
    status = NtWriteFile(c->pipe, e, NULL, NULL, (IO_STATUS_BLOCK *)&io, buffer, count, NULL, NULL);
    if (status == PENDING) status = finish(&e, &io);
    if (e) put_event(c, e);
    if (status) return -1;
    if (io.Information != count)
    {
        note("verger-rpcfix: pipe write of unexpected length\n");
        return -1;
    }
    return count;
}

static __attribute__((noinline)) int read_pipe(CONN *c, void *buffer, unsigned int count)
{
    volatile IO_STATUS_BLOCK *io = &c->io;
    NTSTATUS status;
    HANDLE e = get_event(c);

    if (!e) return -1;
    if (c->read_closed) status = CANCELLED;
    else
    {
        io->Status = PENDING;
        status = NtReadFile(c->pipe, e, NULL, NULL, &c->io, buffer, count, NULL, NULL);
    }
    if (status == PENDING)
    {
        if (c->read_closed) /* again, to avoid a race with close_read */
        {
            IO_STATUS_BLOCK tmp;
            NtCancelIoFileEx(c->pipe, &c->io, &tmp);
        }
        status = finish(&e, io);
    }
    if (e) put_event(c, e);
    return status && status != OVERFLOW_ ? -1 : (int)io->Information;
}

int np_read(CONN *c, void *buffer, unsigned int count) { return read_pipe(c, buffer, count); }
int np_wait_for_incoming_data(CONN *c) { return read_pipe(c, NULL, 0); }
