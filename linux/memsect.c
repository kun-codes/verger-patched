/* Preloaded into wineserver only (see the start script). Wine keeps memory that programs share, for example the drawing surfaces
 * of the app's windows, in deleted files in /tmp/.wine-<uid>. Where /tmp is a disk (Ubuntu), every redraw goes to that disk: about
 * 44 MB each time, and the first touch of each page waits for the file system. With this library those files are memory files.
 * Everything else that wineserver opens is left alone. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <fcntl.h>
#include <stdarg.h>
#include <string.h>
#include <sys/mman.h>
#ifndef MFD_EXEC
#define MFD_EXEC 0x0010U
#endif
int open(const char *path, int flags, ...)
{
    static int (*real)(const char *, int, ...);
    mode_t mode = 0;
    if (flags & O_CREAT || (flags & O_TMPFILE) == O_TMPFILE) { va_list l; va_start(l, flags); mode = va_arg(l, mode_t); va_end(l); }
    if ((flags & O_CREAT) && (flags & O_EXCL) && !strncmp(path, "tmpmap-", 7)) {
        int fd = memfd_create(path, MFD_CLOEXEC | MFD_EXEC);
        if (fd < 0) fd = memfd_create(path, MFD_CLOEXEC);   /* a kernel before 6.3 does not know MFD_EXEC */
        if (fd >= 0) return fd;                              /* else a file in /tmp, as without this library */
    }
    if (!real) real = dlsym(RTLD_NEXT, "open");
    return real(path, flags, mode);
}
