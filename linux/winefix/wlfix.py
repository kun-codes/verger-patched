#!/usr/bin/python3 -I
"""wlfix.py <winewayland.so of Wine 11.18> <out.so> : repair a deadlock in Wine's Wayland driver in a copy of the file. Refuses any
other build.

Two locks are taken in opposite order by two threads:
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
"""
import hashlib, sys
SHA = '655f48714070198b0148629953a966883e9095a6b6c542c1278d4662b6c35bc5'
AT = 0x12bd0   # file offset and address are the same in this segment
OLD = bytes.fromhex('4c89b2e8000000' '4889df' '4889442408' '48891424' 'e8584bffff' '488b1424' '488b442408' '837a3002' '7511'
                    '48b90100000001000000' '48898aa4000000' '4889c7' 'e8404d0000')
def call(at, to): return b'\xe8' + (to - at - 5).to_bytes(4, 'little', signed=True)
UPDATE, RELEASE = 0x7740, 0x17950   # update_client_surfaces@plt, wayland_win_data_release
n = bytes.fromhex('4c89b2e8000000' '837a3002' '7511' '48b90100000001000000' '48898aa4000000' '4889c7')
n += call(AT + len(n), RELEASE)
n += bytes.fromhex('4889df')
n += call(AT + len(n), UPDATE)
NEW = n + b'\x90' * (len(OLD) - len(n))
src, out = sys.argv[1:3]
d = bytearray(open(src, 'rb').read())
if hashlib.sha256(d).hexdigest() != SHA: sys.exit('not the winewayland.so this patch was made for; nothing written')
if d[AT:AT + len(OLD)] != OLD: sys.exit('unexpected code; nothing written')
d[AT:AT + len(OLD)] = NEW
open(out, 'wb').write(d); print('written %s: %d bytes changed' % (out, sum(a != b for a, b in zip(OLD, NEW))))
