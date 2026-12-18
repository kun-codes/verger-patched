/* stacks.exe NAME...: prints, for every running process with one of these image names, each thread's stack as module+offset.
 * start.sh runs it when a start stalls or a window stops answering, and puts the result next to the kept log.
 * A Wine program: it reads the other process through Wine, so it also works where Linux lets only a parent look into a
 * process (ptrace_scope 1). */
#include <windows.h>
#include <tlhelp32.h>
#include <dbghelp.h>
#include <psapi.h>
#include <stdio.h>
#include <string.h>

static struct { DWORD64 base, size; char name[64]; } mods[512];
static int nmods;

static void load_modules(HANDLE p)
{
    HMODULE h[512]; DWORD need = 0; int i;
    nmods = 0;
    if (!EnumProcessModulesEx(p, h, sizeof(h), &need, LIST_MODULES_ALL)) return;
    for (i = 0; i < (int)(need / sizeof(h[0])) && i < 512; i++)
    {
        MODULEINFO mi; char path[MAX_PATH] = ""; const char *b;
        if (!GetModuleInformation(p, h[i], &mi, sizeof(mi))) continue;
        GetModuleFileNameExA(p, h[i], path, sizeof(path));
        b = strrchr(path, '\\'); b = b ? b + 1 : path;
        mods[nmods].base = (DWORD64)(ULONG_PTR)mi.lpBaseOfDll; mods[nmods].size = mi.SizeOfImage;
        lstrcpynA(mods[nmods].name, b, sizeof(mods[nmods].name)); nmods++;
    }
}

static void where(HANDLE p, DWORD64 a, char *out, int n)
{
    char buf[sizeof(SYMBOL_INFO) + 256]; SYMBOL_INFO *si = (SYMBOL_INFO *)buf; DWORD64 d = 0; int i;
    for (i = 0; i < nmods; i++) if (a >= mods[i].base && a < mods[i].base + mods[i].size) break;
    if (i == nmods) { snprintf(out, n, "%012llx", (unsigned long long)a); return; }
    si->SizeOfStruct = sizeof(SYMBOL_INFO); si->MaxNameLen = 255;
    if (SymFromAddr(p, a, &d, si) && d < 0x4000)
        snprintf(out, n, "%s+%llx (%s+%llx)", mods[i].name, (unsigned long long)(a - mods[i].base), si->Name, (unsigned long long)d);
    else snprintf(out, n, "%s+%llx", mods[i].name, (unsigned long long)(a - mods[i].base));
}

static void dump(DWORD pid, const char *name)
{
    HANDLE p = OpenProcess(PROCESS_ALL_ACCESS, FALSE, pid), snap; THREADENTRY32 te; char w[400];
    printf("=== %s pid %04lx\n", name, pid);
    if (!p) { printf("cannot open: %lu\n", GetLastError()); return; }
    SymSetOptions(SYMOPT_DEFERRED_LOADS | SYMOPT_UNDNAME);
    SymInitialize(p, NULL, TRUE);
    load_modules(p);
    snap = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0); te.dwSize = sizeof(te);
    if (Thread32First(snap, &te)) do
    {
        HANDLE t; CONTEXT c; STACKFRAME64 f; int i;
        if (te.th32OwnerProcessID != pid) continue;
        if (!(t = OpenThread(THREAD_ALL_ACCESS, FALSE, te.th32ThreadID))) { printf("thread %04lx: cannot open\n", te.th32ThreadID); continue; }
        SuspendThread(t);
        memset(&c, 0, sizeof(c)); c.ContextFlags = CONTEXT_FULL;
        if (GetThreadContext(t, &c))
        {
            memset(&f, 0, sizeof(f));
            f.AddrPC.Offset = c.Rip; f.AddrPC.Mode = AddrModeFlat; f.AddrFrame.Offset = c.Rbp; f.AddrFrame.Mode = AddrModeFlat;
            f.AddrStack.Offset = c.Rsp; f.AddrStack.Mode = AddrModeFlat;
            printf("thread %04lx\n", te.th32ThreadID);
            for (i = 0; i < 48 && StackWalk64(IMAGE_FILE_MACHINE_AMD64, p, t, &f, &c, NULL, SymFunctionTableAccess64, SymGetModuleBase64, NULL); i++)
            {
                if (!f.AddrPC.Offset) break;
                where(p, f.AddrPC.Offset, w, sizeof(w)); printf("  %2d %s\n", i, w);
            }
        }
        else printf("thread %04lx: no context (%lu)\n", te.th32ThreadID, GetLastError());
        ResumeThread(t); CloseHandle(t);
    } while (Thread32Next(snap, &te));
    CloseHandle(snap); SymCleanup(p); CloseHandle(p);
}

int main(int argc, char **argv)
{
    HANDLE snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0); PROCESSENTRY32 pe; int i;
    pe.dwSize = sizeof(pe);
    if (Process32First(snap, &pe)) do
        for (i = 1; i < argc; i++) if (!lstrcmpiA(pe.szExeFile, argv[i])) dump(pe.th32ProcessID, pe.szExeFile);
    while (Process32Next(snap, &pe));
    fflush(stdout);
    return 0;
}
