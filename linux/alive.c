/* Exit code 0: the Apple Music window exists and answers. 1: no window. 2: a window that does not answer.
 * With the argument "shown" only a window on the screen counts: a minimised one does, one that the app has not shown yet
 * does not. Used by start.sh before it stops a copy that looks hung, and to tell whether a start has come up. */
#include <windows.h>

static int shown_only;
static HWND found;

static BOOL CALLBACK each(HWND h, LPARAM l)
{
    char c[64];
    if (!GetClassNameA(h, c, sizeof(c)) || lstrcmpA(c, "WinUIDesktopWin32WindowClass")) return TRUE;
    if (shown_only && !IsWindowVisible(h)) return TRUE;
    found = h;
    return FALSE;
}

int main(int argc, char **argv)
{
    DWORD_PTR r;
    shown_only = argc > 1 && !lstrcmpA(argv[1], "shown");
    EnumWindows(each, 0);
    if (!found) return 1;
    return SendMessageTimeoutA(found, WM_NULL, 0, 0, SMTO_ABORTIFHUNG, 8000, &r) ? 0 : 2;
}
