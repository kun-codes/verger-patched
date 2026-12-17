/* Shows the fault that ntfix.py repairs. Build: x86_64-w64-mingw32-gcc -O2 -o race.exe race.c -lsynchronization -lntdll
 * Run it on two cores, so that threads are often interrupted: taskset -c 0,1 ./env.sh wine race.exe 8 8
 * Waiters with very short timeouts against constant wakes. A correct ntdll survives; a broken waiting list crashes or hangs. */
#include <windows.h>
#include <stdio.h>
#include <synchapi.h>
static __declspec(align(4096)) volatile LONG cells[4096]; static volatile LONG stop; static volatile LONG64 waits, timeouts, wakes;
LONG NTAPI RtlWaitOnAddress(const void *, const void *, SIZE_T, const LARGE_INTEGER *);
static __attribute__((noinline)) void reuse_stack(void) { volatile ULONG64 a[64]; for (int i = 0; i < 64; i++) a[i] = 0x1111000000000000ull + i; }
static DWORD WINAPI waiter(void *a)
{
    unsigned s = (unsigned)(ULONG_PTR)a * 7919 + 1; LONG zero = 0;
    while (!stop) {
        s = s * 1103515245 + 12345; volatile LONG *c = &cells[(s >> 16) % 4 * 4];
        LARGE_INTEGER t; t.QuadPart = -(LONGLONG)((s >> 20) % 600); BOOL r = RtlWaitOnAddress((void *)c, &zero, 4, &t) != 0x102; reuse_stack();
        InterlockedIncrement64(&waits); if (!r) InterlockedIncrement64(&timeouts);
    }
    return 0;
}
static DWORD WINAPI waker(void *a)
{
    unsigned s = (unsigned)(ULONG_PTR)a * 104729 + 3;
    while (!stop) { s = s * 1103515245 + 12345; void *c = (void *)&cells[(s >> 16) % 4 * 4]; if ((s >> 20) & 1) WakeByAddressAll(c); else WakeByAddressSingle(c); InterlockedIncrement64(&wakes); }
    return 0;
}
static LONG CALLBACK veh(EXCEPTION_POINTERS *e)
{
    if (e->ExceptionRecord->ExceptionCode != 0xc0000005) return 0;
    HMODULE m = GetModuleHandleA("ntdll.dll"); printf("CRASH at ntdll+%llx reading %llx after %lld waits, %lld wakes\n", (ULONG64)e->ExceptionRecord->ExceptionAddress - (ULONG64)m, (ULONG64)e->ExceptionRecord->ExceptionInformation[1], waits, wakes);
    fflush(stdout); TerminateProcess(GetCurrentProcess(), 5); return 0;
}
int main(int c, char **v)
{
    int sec = atoi(v[1]), n = c > 2 ? atoi(v[2]) : 8; HANDLE h[64]; int k = 0;
    AddVectoredExceptionHandler(1, veh);
    for (int i = 0; i < n; i++) h[k++] = CreateThread(0, 0, waiter, (void *)(ULONG_PTR)(i + 1), 0, 0);
    for (int i = 0; i < 3; i++) h[k++] = CreateThread(0, 0, waker, (void *)(ULONG_PTR)(i + 1), 0, 0);
    LONG64 last = -1;
    for (int i = 0; i < sec; i++) { Sleep(1000); if (waits == last) { printf("HANG: no wait has ended for 1 s (%lld waits, %lld wakes)\n", waits, wakes); fflush(stdout); TerminateProcess(GetCurrentProcess(), 6); } last = waits; }
    stop = 1; DWORD r = WaitForMultipleObjects(k, h, TRUE, 5000); printf("%s: %lld waits, %lld ended by the clock, %lld wakes\n", r == WAIT_TIMEOUT ? "THREADS STUCK" : "ok", waits, timeouts, wakes); fflush(stdout); TerminateProcess(GetCurrentProcess(), 0);
}
