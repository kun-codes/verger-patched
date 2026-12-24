#!/usr/bin/python3 -I
"""wlfix.py <winewayland.so of Wine 11.18> <out.so> : two repairs of Wine's Wayland driver in a copy of the file. Refuses any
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
Not patched: WAYLAND_WindowPosChanged makes the same call under the same lock when a window changes between a window of its own and a
part of another one.

2. The place of each screen. The driver lists a screen's modes without its place. Wine takes a list with a single mode, which is what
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

def patched(d):
    d = bytearray(d)
    if hashlib.sha256(d).hexdigest() != SHA: sys.exit('not the winewayland.so this patch was made for; nothing written')
    ph = struct.unpack_from('<Q', d, 32)[0]
    kind, flags, off, va, pa, fsz, msz, align = struct.unpack_from('<IIQQQQQQ', d, ph)
    if d[AT:AT + len(OLD)] != OLD or d[MODES_AT:MODES_AT + 9] != MODES_OLD or (kind, flags, off, va, fsz, msz) != (1, 5, 0, 0, SEG_END, SEG_END) \
            or any(d[SEG_END:SEG_MAX]) or CAVE + len(code) > SEG_MAX:
        sys.exit('unexpected code; nothing written')
    d[AT:AT + len(OLD)] = NEW
    d[MODES_AT:MODES_AT + 9] = MODES_NEW
    d[CAVE:CAVE + len(code)] = code
    struct.pack_into('<QQ', d, ph + 32, CAVE + len(code), CAVE + len(code))
    return bytes(d)

if __name__ == '__main__':
    src, out = sys.argv[1:3]
    a = open(src, 'rb').read(); b = patched(a)
    open(out, 'wb').write(b); print('written %s: %d bytes changed' % (out, sum(x != y for x, y in zip(a, b))))
