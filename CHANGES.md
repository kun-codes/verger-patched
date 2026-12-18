# What differs from Verger

Based on [AnnoyedDev/verger](https://github.com/AnnoyedDev/verger) at `67f136b` (12 December 2026).

## Crashes and freezes

| You saw | Cause | Repair |
| --- | --- | --- |
| The app freezes when you close it and does not open again | `Windows.Foundation.Deferral` was an empty stand-in, so the shutdown of the app's message queue never ended. Then, at process exit, the release of Direct2D made Wine wait for a drawing thread that was already gone. | `deferral.rs`, `d3d.rs`, `amshim.reg` |
| A start does nothing while an old copy hangs | The app allows one copy, and a new one ends silently. | `linux/start.sh` finds the old copy, waits for it, asks or replaces it |
| After a crash of the audio process there is no sound, and a new start ends in a spinner or "Something went wrong" | Wine starts its debugger for a crashed program. Here it hung and kept the dead process. Wine's background processes also still named the dead audio process, and the new copy of the app waited for it. When the app itself had crashed and was opened again within a second, the new copy took over the old audio process and stayed silent. | `linux/start.sh` runs the app without that debugger, replaces a crashed copy without asking, and starts a fresh Wine after a crash. The crash itself is not repaired, see the known gaps in the README. |
| After a crash the app says "You'll need to reopen Apple Music", and its only button, "Quit", just closes it | The dialog is the app's own. Nothing started the app again. | `linux/start.sh` stays while the app runs. When the app's process ends and its log holds a crash, it starts the app again; not after a normal close, a "Force quit", or a run of less than a minute, and not more than twice in ten minutes |
| A start stalls: no window, or one that does not answer (seen twice in a row on 18 December, right after a crash of the audio process) | Not known. In one of the two, eight threads waited for Wine's loader lock, held by a thread that logged nothing. It did not happen again in about 70 test starts. | `linux/start.sh`: a start that has not built the pages of its window after 20 seconds and has no window on the screen that answers (`linux/alive.c shown`), in two probes, is stopped and repeated once; that takes 25 to 55 seconds. Before that it writes where every thread stands (`linux/stacks.c`) next to the kept log |
| After a crash nothing says where it happened, and the log is gone two starts later | The shim wrote exceptions only with `AMSHIM_TRACE`. `apple-music.sh` keeps the logs of the last two starts. | `diag.rs` writes module, offset, address and stack of an exception of a fatal kind in every start, also of one that the app catches itself (within ten minutes each fault address once, six addresses at most; Wine's own "Unhandled" line names the one that ends a process in any case). `linux/start.sh` copies the log of a start that crashed, waited for a lock or never came up to `logs/kept/`, newest ten |
| The app opens, but no window appears | The app stores its window's state also while the window is minimised (state 2, place -32000). When it ended in that state, the next start opened minimised. | `settingsfile.rs` (`shown`): such a stored state is read as "normal" and its place is left to the app |
| The app freezes while its window is minimised or covered (NVIDIA, GNOME, Wayland) | NVIDIA's EGL waits for a frame signal that GNOME does not send for hidden windows. | `linux/start.sh` sets `__GL_SYNC_TO_VBLANK=0` |
| The app ends when the moving cover background should appear | Wine's Direct2D cannot create the app's "Mesh" effect, and the app uses the missing effect without a check. | `d2dmesh.rs` paints the cover, blurred and rotating. The wave of the original is missing. |
| The app ends during a track change, with an assertion in `rpc_transport.c` | Wine reads the result of a pipe transfer without checking that the transfer is over. Why the wait ends early is not known. | `linux/winefix/rpcfix.*` patches your copy of Wine's `rpcrt4.dll` and refuses any other build |
| The app ends when the mini player draws its blurred background | Wine's `Windows.Foundation.Uri` lacks the escape functions, and the app calls them without a check. | `uriescape.rs`, `uri.rs` |
| The music stops for good while the window still works; "Play" ends in "Connecting…"; the app's audio process keeps a CPU core busy; after about 150 songs no program on the computer has sound any more | Apple's audio library forgets to release one object per song. On Windows that is harmless, in Wine it keeps the sound stream open. Each leftover stream goes on setting an event that was closed long ago, a hundred times a second, and wakes whatever has got that event's number since. It also holds six files in PipeWire, which can open 1024. | `audio.rs` gives the library an object that lets go of the stream. 22 songs: 23 open streams before, 2 after. |
| Random crash or hang, seen once when the main window came back after the mini player | A fault in Wine 11.18's `RtlWaitOnAddress`. When a thread's wait runs out at the moment another thread wakes it, the list of waiting threads breaks. | `linux/winefix/ntfix.py` changes two bytes of your copy of `ntdll.dll` and refuses any other build. `race.c` provokes the fault: 12 of 16 runs crashed or hung with the original file, 0 of 35 with the patched one. |
| The window ignores the mouse after the mini player was opened and closed often (8 to 84 times here); the music and the keyboard go on | The app's message system marks a thread "notification on its way" and waits for a message that Windows sends and Wine does not. What is left is a timer of its own, and when one tick of it is lost, the thread never takes waiting work again. | `missing.h` (`my_ScheduleDispatchNotification`) sends the message |
| Wake-ups get lost now and then | The stand-in for Windows' wait packets said "cancelled" for a wait whose signal had already been taken. | `missing.h`: the waits run on threads of their own, which know the answer |
| A song drops to a lower quality for about two minutes, and once it stopped in the middle when the quality went up again | A connection broke off during a download. The shim handed the loss to the player, or gave it a short file without an error. | `http.rs`, `missing_part` in `httpcore.rs`: the download goes on from the same byte, up to four times |
| Threads and open files grow, fastest with the mini player | Wait packets of the thread pool were never given back, and hidden windows of swap chains stayed. | `missing.h`, `dcomp.rs` |

## Picture

| You saw | Cause | Repair |
| --- | --- | --- |
| Blurred picture and a covered top row at fractional scaling | The app ran through XWayland, because Wine's Wayland driver cannot load with libwayland older than 1.23 (Ubuntu 24.04 has 1.22). | `linux/wlqueue.c` adds the one missing function; `linux/install.sh` turns the Wayland driver on and sets the scale |
| A white line around the window, and a rest of blur | Wine's own frame is light and 5 pixels wide, which is not a whole number of logical pixels at 150 %. | `linux/set-frame.sh` |
| Edges and text of scrolled lists run over the page title; a line stays where the side menu was | The app's compositor hands its clip rectangle to Direct2D through a private call, and the shim ignored it. | `d2d.rs` (`ctx_set_clip`), `geom.rs` (`scissor`) |
| The mini player and the full-screen player are empty or wrong | Transforms, clips, opacity and swap chains of composition visuals were not applied. | `dcomp.rs`, `d2d.rs`, `d3d.rs` |
| A maximised window reaches below the screen after it was minimised | The desktop gives a maximised window its size only once. Wine then works out a size of its own: the whole screen plus the frame. | `folders.rs` puts the window back where it was |
| After the window comes back from minimised, a click without moving the mouse hits the wrong place, for example "close" instead of "minimise" | Wine works out the pointer's place with the minimised window's size. | `folders.rs` drops clicks until the mouse moves. The close button can stay red until then. |
| The resize arrow stays inside the window | Cursor changes did not reach the window's thread. | `pointer.rs`, `missing.h` |

## New

- A quality display in the desktop's top bar (`stubs/quality.py`). The app's audio process logs the format of the stream it decodes, `logging.rs` sends that line to `mpris.py`, and the bar shows it.

## Smaller things

- The launcher has a "Force quit" action, which also works while the app is still starting.
