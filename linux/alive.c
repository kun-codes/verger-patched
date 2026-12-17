/* Exit code 0: the Apple Music window exists and answers. 1: no window. 2: a window that does not answer.
 * Used by start.sh before it stops a copy that looks hung. */
#include <windows.h>
int main(void)
{
    DWORD_PTR r;
    HWND h = FindWindowA("WinUIDesktopWin32WindowClass", NULL);
    if (!h) return 1;
    return SendMessageTimeoutA(h, WM_NULL, 0, 0, SMTO_ABORTIFHUNG, 8000, &r) ? 0 : 2;
}
