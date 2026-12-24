#!/usr/bin/python3 -I
"""wlfix.py <winewayland.so of Wine 11.18> <out.so> : three repairs of Wine's Wayland driver in a copy of the file. Refuses any
other build.

1. A deadlock. Two locks are taken in opposite order by two threads:
  - a thread that shows a picture (win32u client_surface_present) holds win32u's surfaces_lock and calls set_client_surface in the
    driver, which takes win_data_mutex;
  - the thread that reads the desktop's events holds win_data_mutex in wp_fractional_scale_handle_scale (a window gets its scale on a
    screen with a fractional scale) and calls win32u's update_client_surfaces, which takes surfaces_lock.
When both happen at once neither goes on: a start without a window, or a window that is dead for good, and soon every thread waits.

    wp_fractional_scale_handle_scale, before            after
      store the new scale                                 store the new scale
      update_client_surfaces(hwnd)                        (sub-surfaces: mark the state as processed)
      (sub-surfaces: mark the state as processed)         release win_data_mutex
      release win_data_mutex                              update_client_surfaces(hwnd)

update_client_surfaces needs only the window handle, so it can run after the release.

2. The same deadlock at a second place: WAYLAND_WindowPosChanged makes that call under win_data_mutex (once or twice locked) when a small
window changes between a window of its own and a part of another one, as a menu does that is activated.

    before                                              after
      take the old surface from the window                take the old surface from the window
      update_client_surfaces(hwnd)                        release win_data_mutex, as often as it is held
      destroy the old surface                             update_client_surfaces(hwnd)
      go on: make the new one                             take win_data_mutex, destroy the old surface
                                                          look up the window and the one it belongs to again (another thread may
                                                          have closed that one meanwhile); go on from where the role is chosen

3. The place of each screen. The driver lists a screen's modes without its place. Wine takes a list with a single mode, which is what
GNOME sends, for the whole truth, so that every screen lies at 0,0 and a window is never found on the second one. After: such a list is
the current mode, which has the place.

The new code stands in the unused bytes behind the first segment, which is made longer by them.
"""
import hashlib, struct, sys
SHA = '655f48714070198b0148629953a966883e9095a6b6c542c1278d4662b6c35bc5'
def call(at, to, op=b'\xe8'): return op + (to - at - 5).to_bytes(4, 'little', signed=True)

AT = 0x12bd0   # file offset and address are the same in this segment
OLD = bytes.fromhex('4c89b2e8000000' '4889df' '4889442408' '48891424' 'e8584bffff' '488b1424' '488b442408' '837a3002' '7511'
                    '48b90100000001000000' '48898aa4000000' '4889c7' 'e8404d0000')
UPDATE, RELEASE = 0x7740, 0x17950   # update_client_surfaces@plt, wayland_win_data_release
n = bytes.fromhex('4c89b2e8000000' '837a3002' '7511' '48b90100000001000000' '48898aa4000000' '4889c7')
n += call(AT + len(n), RELEASE)
n += bytes.fromhex('4889df')
n += call(AT + len(n), UPDATE)
NEW = n + b'\x90' * (len(OLD) - len(n))

CAVE, SEG_END, SEG_MAX = 0x27470, 0x27468, 0x27d70
MODES_AT = 0x80d6   # wayland_add_device_modes: add_modes(&current, count, modes, param)
MODES_OLD = bytes.fromhex('4889d9' '4c89ea' 'ff5518')   # mov rcx,rbx ; mov rdx,r13 ; call [rbp+0x18]
MODES_NEW = call(MODES_AT, CAVE) + b'\x0f\x1f\x40\x00'
code = bytes.fromhex(
    '4889d9' '4c89ea'      # as before
    '83fe01' '480f44d7'    # cmp  esi,1 ; cmove rdx,rdi   one mode: the current one
    'ff6518')              # jmp  [rbp+0x18]
code += b'\xcc' * (-len(code) % 16)

ROLE_AT, ROLE_CHOICE, END = 0x18e28, 0x185ca, 0x1879d   # in WAYLAND_WindowPosChanged: the change; where the role is chosen; release and return
ROLE_OLD = bytes.fromhex('49c7463000000000' '498b7e20' 'e807e9feff' '4c89ff' 'e83fb3ffff' '4d8b7e30' 'e9e8fcffff')
ROLE_NEW = call(ROLE_AT, CAVE + len(code), b'\xe9') + b'\xcc' * (len(ROLE_OLD) - 5)
GET, LOCK, DESTROY = 0x178d0, 0x7aa0, 0x14180   # wayland_win_data_get, pthread_mutex_lock@plt, wayland_surface_destroy
# r14: the window's data, rbx: that of the window it belongs to or 0, r15: the old surface, [rsp+8]: win_data_mutex, [rsp+0x28]: the other
# window's surface; r12, r13 and rbp are set anew from ROLE_CHOICE on
def add(h, to=None, op=b'\xe8'):
    global code
    code += bytes.fromhex(h)
    if to is not None: code += call(CAVE + len(code), to, op)
add('49c7463000000000')                        # mov  qword [r14+0x30],0
add('4d8b6620' '31ed' '4885db' '740c')         # mov  r12,[r14+0x20] ; xor ebp,ebp ; test rbx,rbx ; jz +12
add('488b6b20' '4889df', RELEASE)              # mov  rbp,[rbx+0x20] ; mov rdi,rbx
add('4c89f7', RELEASE)                         # mov  rdi,r14
add('4c89e7', UPDATE)                          # mov  rdi,r12
add('488b7c2408', LOCK)                        # mov  rdi,[rsp+8]
add('4c89ff', DESTROY)                         # mov  rdi,r15
add('31db' '48895c2428')                       # xor  ebx,ebx ; mov [rsp+0x28],rbx
add('4c89e7', GET)                             # mov  rdi,r12
add('4989c6' '4885c0' '7505', END, b'\xe9')    # mov  r14,rax ; test rax,rax ; jnz +5 ; jmp END   the window itself is gone
add('4c89f7', RELEASE)                         # mov  rdi,r14   held twice since GET
add('4885ed' '7419')                           # test rbp,rbp ; jz +25
add('4889ef', GET)                             # mov  rdi,rbp
add('4889c3' '4885c0' '7409')                  # mov  rbx,rax ; test rax,rax ; jz +9
add('488b4030' '4889442428')                   # mov  rax,[rax+0x30] ; mov [rsp+0x28],rax
add('', ROLE_CHOICE, b'\xe9')

def patched(d):
    d = bytearray(d)
    if hashlib.sha256(d).hexdigest() != SHA: sys.exit('not the winewayland.so this patch was made for; nothing written')
    ph = struct.unpack_from('<Q', d, 32)[0]
    kind, flags, off, va, pa, fsz, msz, align = struct.unpack_from('<IIQQQQQQ', d, ph)
    if d[AT:AT + len(OLD)] != OLD or d[MODES_AT:MODES_AT + 9] != MODES_OLD or d[ROLE_AT:ROLE_AT + len(ROLE_OLD)] != ROLE_OLD or (kind, flags, off, va, fsz, msz) != (1, 5, 0, 0, SEG_END, SEG_END) \
            or any(d[SEG_END:SEG_MAX]) or CAVE + len(code) > SEG_MAX:
        sys.exit('unexpected code; nothing written')
    d[AT:AT + len(OLD)] = NEW
    d[MODES_AT:MODES_AT + 9] = MODES_NEW
    d[ROLE_AT:ROLE_AT + len(ROLE_OLD)] = ROLE_NEW
    d[CAVE:CAVE + len(code)] = code
    struct.pack_into('<QQ', d, ph + 32, CAVE + len(code), CAVE + len(code))
    return bytes(d)

if __name__ == '__main__':
    src, out = sys.argv[1:3]
    a = open(src, 'rb').read(); b = patched(a)
    open(out, 'wb').write(b); print('written %s: %d bytes changed' % (out, sum(x != y for x, y in zip(a, b))))
