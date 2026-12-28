// Three monitors that are not there, for the rig's test machines alone: Windows takes them for real ones, and all of them come or go in one step, as at a KVM switch.
// Made from Microsoft's sample "IndirectDisplay" (Windows-driver-samples, commit d5569c08aa28), Copyright (c) 2015 Microsoft, Microsoft Public License: see LICENSE beside it.
#define NOMINMAX
#include <windows.h>
#include <bugcodes.h>
#include <wudfwdm.h>
#include <wdf.h>
#include <iddcx.h>
#include <dxgi1_5.h>
#include <d3d11_2.h>
#include <avrt.h>
#include <wrl.h>
#include <memory>
#include <vector>
#include "monitors.h"
using namespace Microsoft::WRL;

struct Mode { DWORD w, h, hz; };
static const Mode MODES[] = { { 1920, 1080, 60 }, { 2560, 1440, 60 }, { 1600, 900, 60 }, { 1280, 720, 60 } }; // the first is the one a monitor asks for

// A monitor's own description, 128 bytes: maker "RIG", a serial number and a name of its own, so Windows knows each again when it comes back.
struct Edid { BYTE b[128]; };
static Edid edidOf(unsigned n) {
  Edid e = {}; BYTE* b = e.b;
  static const BYTE head[] = { 0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0 }; memcpy(b, head, 8);
  const WORD maker = (WORD)((('R' - 64) << 10) | (('I' - 64) << 5) | ('G' - 64)); b[8] = (BYTE)(maker >> 8); b[9] = (BYTE)maker;
  b[10] = (BYTE)(1 + n); b[11] = 0x10; b[12] = (BYTE)(1 + n); b[16] = 1; b[17] = 36; b[18] = 1; b[19] = 4; // product, serial number, made in 2026, EDID 1.4
  b[20] = 0xa5; b[21] = 60; b[22] = 34; b[23] = 0x78; b[24] = 0x02; // digital, 60 by 34 cm, gamma 2.2, the first timing is the one it likes
  static const BYTE colour[] = { 0xee, 0x91, 0xa3, 0x54, 0x4c, 0x99, 0x26, 0x0f, 0x50, 0x54 }; memcpy(b + 25, colour, 10);
  for (int i = 38; i < 54; i++) b[i] = 1;
  static const BYTE timing[] = { 0x02, 0x3a, 0x80, 0x18, 0x71, 0x38, 0x2d, 0x40, 0x58, 0x2c, 0x45, 0x00, 0x58, 0x54, 0x21, 0x00, 0x00, 0x1e }; memcpy(b + 54, timing, 18); // 1920x1080 at 60
  static const char* const names[] = { "RIG LEFT", "RIG MIDDLE", "RIG RIGHT" };
  auto text = [&](int at, BYTE kind, const char* s) { b[at + 3] = kind; size_t l = strlen(s); for (int i = 0; i < 13; i++) b[at + 5 + i] = (BYTE)(i < (int)l ? s[i] : i == (int)l ? 0x0a : 0x20); };
  const char serial[] = { 'R', 'I', 'G', '0', (char)('1' + n), 0 }; text(72, 0xfc, names[n]); text(90, 0xff, serial); b[108 + 3] = 0x10;
  BYTE sum = 0; for (int i = 0; i < 127; i++) sum = (BYTE)(sum + b[i]); b[127] = (BYTE)(0 - sum); return e;
}
static const Edid EDIDS[RIG_MONITORS] = { edidOf(0), edidOf(1), edidOf(2) };

static void signal(DISPLAYCONFIG_VIDEO_SIGNAL_INFO& s, const Mode& m, bool monitor) {
  s.totalSize.cx = s.activeSize.cx = m.w; s.totalSize.cy = s.activeSize.cy = m.h; s.AdditionalSignalInfo.vSyncFreqDivider = monitor ? 0 : 1; s.AdditionalSignalInfo.videoStandard = 255;
  s.vSyncFreq = { m.hz, 1 }; s.hSyncFreq = { m.hz * m.h, 1 }; s.scanLineOrdering = DISPLAYCONFIG_SCANLINE_ORDERING_PROGRESSIVE; s.pixelRate = (UINT64)m.hz * m.w * m.h;
}

// Takes each picture that Windows draws for a monitor and lets it go again. A monitor whose pictures nobody takes stands still.
class Taker {
public:
  Taker(IDDCX_SWAPCHAIN chain, LUID adapter, HANDLE next) : chain(chain), adapter(adapter), next(next) { stop = CreateEventW(nullptr, TRUE, FALSE, nullptr); thread = CreateThread(nullptr, 0, [](void* p) -> DWORD { ((Taker*)p)->run(); return 0; }, this, 0, nullptr); }
  ~Taker() { SetEvent(stop); if (thread) { WaitForSingleObject(thread, INFINITE); CloseHandle(thread); } CloseHandle(stop); }
private:
  void run() { DWORD task = 0; HANDLE mm = AvSetMmThreadCharacteristicsW(L"Distribution", &task); take(); WdfObjectDelete((WDFOBJECT)chain); if (mm) AvRevertMmThreadCharacteristics(mm); }
  void take() {
    ComPtr<IDXGIFactory5> factory; ComPtr<IDXGIAdapter1> on; ComPtr<ID3D11Device> device; ComPtr<ID3D11DeviceContext> context; ComPtr<IDXGIDevice> dxgi;
    if (FAILED(CreateDXGIFactory2(0, IID_PPV_ARGS(&factory))) || FAILED(factory->EnumAdapterByLuid(adapter, IID_PPV_ARGS(&on)))) return;
    if (FAILED(D3D11CreateDevice(on.Get(), D3D_DRIVER_TYPE_UNKNOWN, nullptr, D3D11_CREATE_DEVICE_BGRA_SUPPORT, nullptr, 0, D3D11_SDK_VERSION, &device, nullptr, &context)) || FAILED(device.As(&dxgi))) return;
    IDARG_IN_SWAPCHAINSETDEVICE set = {}; set.pDevice = dxgi.Get(); if (FAILED(IddCxSwapChainSetDevice(chain, &set))) return;
    for (;;) {
      IDARG_OUT_RELEASEANDACQUIREBUFFER got = {}; HRESULT hr = IddCxSwapChainReleaseAndAcquireBuffer(chain, &got);
      if (hr == E_PENDING) { HANDLE both[] = { next, stop }; DWORD w = WaitForMultipleObjects(2, both, FALSE, 16); if (w == WAIT_OBJECT_0 || w == WAIT_TIMEOUT) continue; return; }
      if (FAILED(hr)) return;
      ComPtr<IDXGIResource> picture; picture.Attach(got.MetaData.pSurface); picture.Reset(); if (FAILED(IddCxSwapChainFinishedProcessingFrame(chain))) return;
    }
  }
  IDDCX_SWAPCHAIN chain; LUID adapter; HANDLE next, stop, thread;
};

struct Monitor { Taker* taker; }; WDF_DECLARE_CONTEXT_TYPE(Monitor);
struct Rig { IDDCX_ADAPTER adapter; bool ready; SRWLOCK lock; IDDCX_MONITOR there[RIG_MONITORS]; }; WDF_DECLARE_CONTEXT_TYPE(Rig);
struct Up { Rig* rig; }; WDF_DECLARE_CONTEXT_TYPE(Up);

static NTSTATUS come(Rig* rig, unsigned n) {
  WDF_OBJECT_ATTRIBUTES attr; WDF_OBJECT_ATTRIBUTES_INIT_CONTEXT_TYPE(&attr, Monitor);
  attr.EvtCleanupCallback = [](WDFOBJECT o) { Monitor* m = WdfObjectGet_Monitor(o); delete m->taker; m->taker = nullptr; };
  IDDCX_MONITOR_INFO info = {}; info.Size = sizeof(info); info.MonitorType = DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI; info.ConnectorIndex = n; info.MonitorDescription.Size = sizeof(info.MonitorDescription);
  info.MonitorDescription.Type = IDDCX_MONITOR_DESCRIPTION_TYPE_EDID; info.MonitorDescription.DataSize = 128; info.MonitorDescription.pData = (void*)EDIDS[n].b;
  info.MonitorContainerId = GUID_RIG_MONITORS; info.MonitorContainerId.Data1 += 1 + n; // the same one each time it comes
  IDARG_IN_MONITORCREATE in = {}; in.ObjectAttributes = &attr; in.pMonitorInfo = &info; IDARG_OUT_MONITORCREATE out = {}; NTSTATUS s = IddCxMonitorCreate(rig->adapter, &in, &out); if (!NT_SUCCESS(s)) return s;
  IDARG_OUT_MONITORARRIVAL arrival = {}; s = IddCxMonitorArrival(out.MonitorObject, &arrival); if (!NT_SUCCESS(s)) { WdfObjectDelete(out.MonitorObject); return s; }
  rig->there[n] = out.MonitorObject; return s;
}

static EVT_IDD_CX_DEVICE_IO_CONTROL OnAsked; _Use_decl_annotations_
static void OnAsked(WDFDEVICE device, WDFREQUEST request, size_t, size_t in, ULONG code) {
  Rig* rig = WdfObjectGet_Rig(device); NTSTATUS s = STATUS_INVALID_DEVICE_REQUEST; DWORD* want = nullptr;
  if (code == IOCTL_RIG_MONITORS && in >= sizeof(DWORD) && NT_SUCCESS(s = WdfRequestRetrieveInputBuffer(request, sizeof(DWORD), (void**)&want, nullptr))) {
    AcquireSRWLockExclusive(&rig->lock); s = rig->ready ? STATUS_SUCCESS : STATUS_DEVICE_NOT_READY;
    if (rig->ready) {
      for (unsigned n = 0; n < RIG_MONITORS; n++) if (rig->there[n] && !(*want >> n & 1)) { NTSTATUS gone = IddCxMonitorDeparture(rig->there[n]); rig->there[n] = nullptr; if (!NT_SUCCESS(gone)) s = gone; }
      for (unsigned n = 0; n < RIG_MONITORS; n++) if (!rig->there[n] && (*want >> n & 1)) { NTSTATUS here = come(rig, n); if (!NT_SUCCESS(here)) s = here; }
    }
    ReleaseSRWLockExclusive(&rig->lock);
  }
  WdfRequestComplete(request, s);
}

static EVT_IDD_CX_ADAPTER_INIT_FINISHED OnReady; _Use_decl_annotations_
static NTSTATUS OnReady(IDDCX_ADAPTER adapter, const IDARG_IN_ADAPTER_INIT_FINISHED* in) { Rig* rig = WdfObjectGet_Up(adapter)->rig; AcquireSRWLockExclusive(&rig->lock); rig->ready = NT_SUCCESS(in->AdapterInitStatus); ReleaseSRWLockExclusive(&rig->lock); return STATUS_SUCCESS; }
static EVT_IDD_CX_ADAPTER_COMMIT_MODES OnModes; _Use_decl_annotations_
static NTSTATUS OnModes(IDDCX_ADAPTER, const IDARG_IN_COMMITMODES*) { return STATUS_SUCCESS; }

static EVT_IDD_CX_PARSE_MONITOR_DESCRIPTION OnParse; _Use_decl_annotations_
static NTSTATUS OnParse(const IDARG_IN_PARSEMONITORDESCRIPTION* in, IDARG_OUT_PARSEMONITORDESCRIPTION* out) {
  out->MonitorModeBufferOutputCount = ARRAYSIZE(MODES); if (in->MonitorModeBufferInputCount < ARRAYSIZE(MODES)) return in->MonitorModeBufferInputCount ? STATUS_BUFFER_TOO_SMALL : STATUS_SUCCESS;
  for (unsigned i = 0; i < ARRAYSIZE(MODES); i++) { IDDCX_MONITOR_MODE m = {}; m.Size = sizeof(m); m.Origin = IDDCX_MONITOR_MODE_ORIGIN_MONITORDESCRIPTOR; signal(m.MonitorVideoSignalInfo, MODES[i], true); in->pMonitorModes[i] = m; }
  out->PreferredMonitorModeIdx = 0; return STATUS_SUCCESS;
}
static EVT_IDD_CX_MONITOR_GET_DEFAULT_DESCRIPTION_MODES OnDefault; _Use_decl_annotations_
static NTSTATUS OnDefault(IDDCX_MONITOR, const IDARG_IN_GETDEFAULTDESCRIPTIONMODES*, IDARG_OUT_GETDEFAULTDESCRIPTIONMODES*) { return STATUS_NOT_IMPLEMENTED; } // each of ours has a description
static EVT_IDD_CX_MONITOR_QUERY_TARGET_MODES OnTargets; _Use_decl_annotations_
static NTSTATUS OnTargets(IDDCX_MONITOR, const IDARG_IN_QUERYTARGETMODES* in, IDARG_OUT_QUERYTARGETMODES* out) {
  out->TargetModeBufferOutputCount = ARRAYSIZE(MODES); if (in->TargetModeBufferInputCount < ARRAYSIZE(MODES)) return STATUS_SUCCESS;
  for (unsigned i = 0; i < ARRAYSIZE(MODES); i++) { IDDCX_TARGET_MODE m = {}; m.Size = sizeof(m); signal(m.TargetVideoSignalInfo.targetVideoSignalInfo, MODES[i], false); in->pTargetModes[i] = m; } return STATUS_SUCCESS;
}
static EVT_IDD_CX_MONITOR_ASSIGN_SWAPCHAIN OnChain; _Use_decl_annotations_
static NTSTATUS OnChain(IDDCX_MONITOR monitor, const IDARG_IN_SETSWAPCHAIN* in) { Monitor* m = WdfObjectGet_Monitor(monitor); delete m->taker; m->taker = new Taker(in->hSwapChain, in->RenderAdapterLuid, in->hNextSurfaceAvailable); return STATUS_SUCCESS; }
static EVT_IDD_CX_MONITOR_UNASSIGN_SWAPCHAIN OnNoChain; _Use_decl_annotations_
static NTSTATUS OnNoChain(IDDCX_MONITOR monitor) { Monitor* m = WdfObjectGet_Monitor(monitor); delete m->taker; m->taker = nullptr; return STATUS_SUCCESS; }

static EVT_WDF_DEVICE_D0_ENTRY OnPower; _Use_decl_annotations_
static NTSTATUS OnPower(WDFDEVICE device, WDF_POWER_DEVICE_STATE) {
  Rig* rig = WdfObjectGet_Rig(device); if (rig->adapter) return STATUS_SUCCESS;
  IDDCX_ENDPOINT_VERSION version = {}; version.Size = sizeof(version); version.MajorVer = 1; IDDCX_ADAPTER_CAPS caps = {}; caps.Size = sizeof(caps); caps.MaxMonitorsSupported = RIG_MONITORS;
  auto& d = caps.EndPointDiagnostics; d.Size = sizeof(d); d.GammaSupport = IDDCX_FEATURE_IMPLEMENTATION_NONE; d.TransmissionType = IDDCX_TRANSMISSION_TYPE_WIRED_OTHER; d.pEndPointFriendlyName = L"Rig monitors"; d.pEndPointManufacturerName = L"Winmakase rig"; d.pEndPointModelName = L"Rig monitors"; d.pFirmwareVersion = d.pHardwareVersion = &version;
  WDF_OBJECT_ATTRIBUTES attr; WDF_OBJECT_ATTRIBUTES_INIT_CONTEXT_TYPE(&attr, Up); IDARG_IN_ADAPTER_INIT in = {}; in.WdfDevice = device; in.pCaps = &caps; in.ObjectAttributes = &attr; IDARG_OUT_ADAPTER_INIT out = {};
  AcquireSRWLockExclusive(&rig->lock); NTSTATUS s = IddCxAdapterInitAsync(&in, &out); if (NT_SUCCESS(s)) { rig->adapter = out.AdapterObject; WdfObjectGet_Up(out.AdapterObject)->rig = rig; } ReleaseSRWLockExclusive(&rig->lock); return s;
}

static EVT_WDF_DRIVER_DEVICE_ADD OnDevice; _Use_decl_annotations_
static NTSTATUS OnDevice(WDFDRIVER, PWDFDEVICE_INIT init) {
  WDF_PNPPOWER_EVENT_CALLBACKS power; WDF_PNPPOWER_EVENT_CALLBACKS_INIT(&power); power.EvtDeviceD0Entry = OnPower; WdfDeviceInitSetPnpPowerEventCallbacks(init, &power);
  IDD_CX_CLIENT_CONFIG c; IDD_CX_CLIENT_CONFIG_INIT(&c); c.EvtIddCxDeviceIoControl = OnAsked; c.EvtIddCxAdapterInitFinished = OnReady; c.EvtIddCxAdapterCommitModes = OnModes; c.EvtIddCxParseMonitorDescription = OnParse;
  c.EvtIddCxMonitorGetDefaultDescriptionModes = OnDefault; c.EvtIddCxMonitorQueryTargetModes = OnTargets; c.EvtIddCxMonitorAssignSwapChain = OnChain; c.EvtIddCxMonitorUnassignSwapChain = OnNoChain;
  NTSTATUS s = IddCxDeviceInitConfig(init, &c); if (!NT_SUCCESS(s)) return s;
  WDF_OBJECT_ATTRIBUTES attr; WDF_OBJECT_ATTRIBUTES_INIT_CONTEXT_TYPE(&attr, Rig); WDFDEVICE device; s = WdfDeviceCreate(&init, &attr, &device); if (!NT_SUCCESS(s)) return s;
  InitializeSRWLock(&WdfObjectGet_Rig(device)->lock); s = WdfDeviceCreateDeviceInterface(device, &GUID_RIG_MONITORS, nullptr); if (!NT_SUCCESS(s)) return s; return IddCxDeviceInitialize(device);
}
extern "C" DRIVER_INITIALIZE DriverEntry; _Use_decl_annotations_
extern "C" NTSTATUS DriverEntry(PDRIVER_OBJECT driver, PUNICODE_STRING path) { WDF_DRIVER_CONFIG c; WDF_DRIVER_CONFIG_INIT(&c, OnDevice); return WdfDriverCreate(driver, path, WDF_NO_OBJECT_ATTRIBUTES, &c, WDF_NO_HANDLE); }
