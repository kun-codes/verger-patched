#!/usr/bin/python3 -I
"""rpcfix.py <rpcrt4.dll of Wine 11.18> <out.dll> : add rpcfix.c to a copy of the file. Refuses any other build."""
import hashlib, os, struct, subprocess, sys, tempfile
SHA = 'c387fdd74080cae7ff5fce1ec7eedbdd1f7e0890e11eea8a4d619bc4efc3367f'
BASE, TEXT = 0x180000000, 0x5ca00
OLD = {'np_write': (0x504d0, bytes.fromhex('5756534883ec70')), 'np_read': (0x50130, bytes.fromhex('415657565348 83ec78'.replace(' ', ''))),
       'np_wait_for_incoming_data': (0x50370, bytes.fromhex('56534883ec78'))}
src, out = sys.argv[1:3]
here = os.path.dirname(os.path.abspath(__file__))
d = bytearray(open(src, 'rb').read())
if hashlib.sha256(d).hexdigest() != SHA: sys.exit('not the rpcrt4.dll this patch was made for; nothing written')
pe = struct.unpack_from('<I', d, 0x3c)[0]; opt = pe + 24
nsec = struct.unpack_from('<H', d, pe + 6)[0]; st = opt + struct.unpack_from('<H', d, pe + 20)[0]
sec = {}
for i in range(nsec):
    o = st + 40 * i; n = bytes(d[o:o+8]).rstrip(b'\0').decode(); vs, va, rs, ro = struct.unpack_from('<IIII', d, o + 8); sec[n] = (o, vs, va, rs, ro)
def off(rva):
    for o, vs, va, rs, ro in sec.values():
        if rs and va <= rva < va + rs: return ro + rva - va
    sys.exit('address outside the file')
# import slots
imp = {}; p = off(struct.unpack_from('<I', d, opt + 112 + 8)[0])
while True:
    olt, _, _, name, iat = struct.unpack_from('<IIIII', d, p); p += 20
    if not name: break
    i = 0
    while True:
        t = struct.unpack_from('<Q', d, off(olt) + 8 * i)[0]
        if not t: break
        if not t >> 63:
            q = off(t) + 2; imp[bytes(d[q:d.index(0, q)]).decode()] = iat + 8 * i
        i += 1
exd_rva, exd_size = struct.unpack_from('<II', d, opt + 112 + 3 * 8)
_, xvs, xva, xrs, _ = sec['.xdata']; xnew = (xva + xvs + 15) & ~15
with tempfile.TemporaryDirectory() as tmp:
    obj, exe, lds = (os.path.join(tmp, x) for x in ('n.o', 'n.exe', 'n.ld'))
    subprocess.run(['x86_64-w64-mingw32-gcc', '-O2', '-Wall', '-Wno-attributes', '-ffreestanding', '-fno-stack-protector', '-fno-ident', '-c', os.path.join(here, 'rpcfix.c'), '-o', obj], check=True)
    open(lds, 'w').write('SECTIONS { .text 0x%x : { *(.text) *(.text.*) *(.rdata) *(.rdata$*) } .pdata 0x%x : { *(.pdata) *(.pdata*) } .xdata 0x%x : { *(.xdata) *(.xdata*) } /DISCARD/ : { *(.comment) *(.drectve) } }'
                         % (BASE + TEXT, BASE + exd_rva + exd_size, BASE + xnew))
    need = ['NtReadFile', 'NtWriteFile', 'NtCancelIoFileEx', 'WaitForSingleObject', 'CreateEventW', 'CloseHandle', 'Sleep', 'GetModuleHandleW', 'GetProcAddress']
    subprocess.run(['x86_64-w64-mingw32-ld', '--image-base', hex(BASE), '--section-alignment', '16', '--file-alignment', '16', '-T', lds, '-e', 'np_write', '-o', exe, obj]
                   + ['--defsym=__imp_%s=0x%x' % (n, BASE + imp[n]) for n in need if n in imp], check=True, stderr=subprocess.DEVNULL)
    blob = {}
    for s in ('.text', '.pdata', '.xdata'):
        f = os.path.join(tmp, 'b'); subprocess.run(['x86_64-w64-mingw32-objcopy', '-O', 'binary', '-j', s, exe, f], check=True); blob[s] = open(f, 'rb').read()
    syms = {l.split()[2]: int(l.split()[0], 16) - BASE for l in subprocess.run(['x86_64-w64-mingw32-nm', exe], check=True, capture_output=True, text=True).stdout.splitlines()}
def put(rva, data, limit, name):
    o = off(rva)
    if rva + len(data) > limit or any(d[o:o+len(data)]): sys.exit('no free space for ' + name)
    d[o:o+len(data)] = data
blob['.pdata'] = blob['.pdata'].rstrip(b'\0'); blob['.pdata'] += b'\0' * (-len(blob['.pdata']) % 12)
put(TEXT, blob['.text'], sec['.text'][2] + sec['.text'][3], 'code')
put(exd_rva + exd_size, blob['.pdata'], sec['.pdata'][2] + sec['.pdata'][3], 'unwind table')
put(xnew, blob['.xdata'], xva + xrs, 'unwind data')
struct.pack_into('<I', d, opt + 112 + 3 * 8 + 4, exd_size + len(blob['.pdata']))
for n, end in (('.text', TEXT + len(blob['.text'])), ('.pdata', exd_rva + exd_size + len(blob['.pdata'])), ('.xdata', xnew + len(blob['.xdata']))):
    o, vs, va, rs, ro = sec[n]; struct.pack_into('<I', d, o + 8, max(vs, end - va))
for n, (rva, want) in OLD.items():
    o = off(rva)
    if d[o:o+len(want)] != want: sys.exit('unexpected code at ' + n)
    d[o:o+5] = b'\xe9' + struct.pack('<i', syms[n] - (rva + 5))
# header checksum
c = opt + 64; d[c:c+4] = b'\0' * 4; t = 0
for i in range(0, len(d) - 1, 2): t += d[i] | d[i+1] << 8; t = (t & 0xffff) + (t >> 16)
struct.pack_into('<I', d, c, ((t & 0xffff) + (t >> 16)) + len(d))
open(out, 'wb').write(d); print('written %s: %d bytes of code, %d unwind entries' % (out, len(blob['.text']), len(blob['.pdata']) // 12))
