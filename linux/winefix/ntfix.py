#!/usr/bin/python3 -I
"""ntfix.py <ntdll.dll of Wine 11.18> <out.dll> : repair RtlWaitOnAddress in a copy of the file. Refuses any other build.

Wine keeps every thread that waits on an address, a condition variable or an SRW lock in one of 256 lists; the list entry lives on the
stack of the waiting thread. RtlWakeAddressSingle/All mark an entry as taken (addr = NULL) and read its links after that, under the
list's lock. A thread whose wait runs out at that moment looks at the mark WITHOUT the lock, returns, and reuses its stack: the waker
then reads garbage and the list is broken. Any thread of the program can crash or hang on it later. race.c next to this file shows it.

    17004ac3b  cmp  qword [rsp+0x60], 0      entry.addr
    17004ac48  jne  take_the_lock
    17004ac4a  jmp  return                   <- becomes two NOPs: the waiter always takes the lock, so the waker is done with the entry
"""
import hashlib, struct, sys
SHA = 'd4c763300ec5e322e61f3b8a286a2ab1053931fc3ae97616e2cd84a91e032ebf'
RVA, CODE, OLD, NEW = 0x4ac3b, bytes.fromhex('48837c2460004c8b54244889c37508eb34'), b'\xeb\x34', b'\x90\x90'
src, out = sys.argv[1:3]
d = bytearray(open(src, 'rb').read())
if hashlib.sha256(d).hexdigest() != SHA: sys.exit('not the ntdll.dll this patch was made for; nothing written')
pe = struct.unpack_from('<I', d, 0x3c)[0]; st = pe + 24 + struct.unpack_from('<H', d, pe + 20)[0]
for i in range(struct.unpack_from('<H', d, pe + 6)[0]):
    vs, va, rs, ro = struct.unpack_from('<IIII', d, st + 40 * i + 8)
    if va <= RVA < va + rs: o = ro + RVA - va
if d[o:o + len(CODE)] != CODE: sys.exit('unexpected code; nothing written')
j = o + len(CODE) - 2
d[j:j + 2] = NEW
open(out, 'wb').write(d); print('written %s: 2 bytes changed' % out)
