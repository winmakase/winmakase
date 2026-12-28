// rig-monitors make | set <bits>: makes the device the driver is for, or says which of its three monitors are to be there. Prints what Windows answered and how long it took.
#include <windows.h>
#include <swdevice.h>
#include <cfgmgr32.h>
#include <winioctl.h>
#include <cstdio>
#include <cstdlib>
#include <cwchar>
#include "monitors.h"
static bool path(wchar_t* to, ULONG size) { *to = 0; return CM_Get_Device_Interface_ListW((GUID*)&GUID_RIG_MONITORS, nullptr, to, size, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) == CR_SUCCESS && *to; }
struct Made { HANDLE done; HRESULT hr; };
int wmain(int n, wchar_t** a) {
  wchar_t p[1024]; LARGE_INTEGER f, t, u; QueryPerformanceFrequency(&f);
  if (n == 2 && !wcscmp(a[1], L"make")) {
    Made made = { CreateEventW(nullptr, TRUE, FALSE, nullptr), E_FAIL }; HANDLE come = CreateEventW(nullptr, TRUE, FALSE, nullptr); HCMNOTIFICATION note = nullptr; CM_NOTIFY_FILTER filter = {}; filter.cbSize = sizeof(filter); filter.FilterType = CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE; filter.u.DeviceInterface.ClassGuid = GUID_RIG_MONITORS;
    CM_Register_Notification(&filter, come, [](HCMNOTIFICATION, PVOID e, CM_NOTIFY_ACTION what, PCM_NOTIFY_EVENT_DATA, DWORD) -> DWORD { if (what == CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL) SetEvent((HANDLE)e); return ERROR_SUCCESS; }, &note);
    SW_DEVICE_CREATE_INFO i = {}; i.cbSize = sizeof(i); i.pszInstanceId = L"RigMonitors"; i.pszzHardwareIds = L"RigMonitors\0"; i.pszzCompatibleIds = L"RigMonitors\0"; i.pszDeviceDescription = L"Rig monitors"; i.CapabilityFlags = SWDeviceCapabilitiesRemovable | SWDeviceCapabilitiesSilentInstall | SWDeviceCapabilitiesDriverRequired; HSWDEVICE d = nullptr;
    HRESULT hr = SwDeviceCreate(L"RigMonitors", L"HTREE\\ROOT\\0", &i, 0, nullptr, [](HSWDEVICE, HRESULT hr, PVOID m, PCWSTR) { ((Made*)m)->hr = hr; SetEvent(((Made*)m)->done); }, &made, &d);
    if (FAILED(hr)) { printf("SwDeviceCreate 0x%08lx\n", hr); return 1; }
    WaitForSingleObject(made.done, 30000); if (FAILED(made.hr)) { printf("the device was not made: 0x%08lx\n", made.hr); return 1; } hr = SwDeviceSetLifetime(d, SWDeviceLifetimeParentPresent); // it stays when this program ends
    if (!path(p, 1024)) WaitForSingleObject(come, 60000); bool there = path(p, 1024); printf("%s, lifetime 0x%08lx\n", there ? "the driver answers" : "no driver answers", hr); SwDeviceClose(d); return there ? 0 : 1;
  }
  if (n == 3 && !wcscmp(a[1], L"set")) {
    if (!path(p, 1024)) { printf("no driver answers\n"); return 1; } HANDLE h = CreateFileW(p, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, nullptr, OPEN_EXISTING, 0, nullptr); if (h == INVALID_HANDLE_VALUE) { printf("cannot open it: %lu\n", GetLastError()); return 1; }
    DWORD want = wcstoul(a[2], nullptr, 10), back = 0; QueryPerformanceCounter(&t); BOOL ok = DeviceIoControl(h, IOCTL_RIG_MONITORS, &want, sizeof(want), nullptr, 0, &back, nullptr); DWORD e = ok ? 0 : GetLastError(); QueryPerformanceCounter(&u);
    SYSTEMTIME s; GetLocalTime(&s); printf("%02d:%02d:%02d.%03d set %lu: %lu, in %.1f ms\n", s.wHour, s.wMinute, s.wSecond, s.wMilliseconds, want, e, (u.QuadPart - t.QuadPart) * 1000.0 / f.QuadPart); return ok ? 0 : 1;
  }
  printf("rig-monitors make | set <0 to 7>\n"); return 2;
}
