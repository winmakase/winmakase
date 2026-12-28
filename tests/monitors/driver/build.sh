#!/bin/bash
# Builds the driver and the program that asks it, with this PC's compiler and SDK and the unpacked driver kit. Installs nothing.
set -e
cd "$(dirname "$0")"; mkdir -p out
VC='C:/Program Files/Microsoft Visual Studio/18/Professional/VC/Tools/MSVC/14.51.36231'; K='C:/Program Files (x86)/Windows Kits/10'; W="${WINMAKASE_LAB:-$(git config winmakase.lab)}/builders/rig/virtual-monitors/wdk/x/c"; V=10.0.26100.0
export INCLUDE="$VC/include;$W/Include/wdf/umdf/2.25;$W/Include/$V/um/iddcx/1.4;$W/Include/$V/um;$W/Include/$V/shared;$K/Include/$V/um;$K/Include/$V/shared;$K/Include/$V/winrt;$K/Include/$V/ucrt"
export LIB="$VC/lib/x64;$W/Lib/wdf/umdf/x64/2.25;$W/Lib/$V/um/x64/iddcx/1.4;$W/Lib/$V/um/x64;$K/Lib/$V/um/x64;$K/Lib/$V/ucrt/x64"
export MSYS2_ARG_CONV_EXCL='*' MSYS_NO_PATHCONV=1; C="$VC/bin/Hostx64/x64/cl.exe"; D='/nologo /std:c++17 /EHsc /O2 /W3 /MT /DUNICODE /D_UNICODE /D_WIN64 /D_AMD64_ /DAMD64 /D_WIN32_WINNT=0x0A00 /DWINVER=0x0A00'
"$C" $D /DUMDF_DRIVER /DUMDF_USING_NTSTATUS /DUMDF_VERSION_MAJOR=2 /DUMDF_VERSION_MINOR=25 /DUMDF_MINIMUM_VERSION_REQUIRED=25 /DIDDCX_VERSION_MAJOR=1 /DIDDCX_VERSION_MINOR=4 /DIDDCX_MINIMUM_VERSION_REQUIRED=4 /LD monitors.cpp /Fo:out/ /Fe:out/rig-monitors.dll /link /NOLOGO WdfDriverStubUm.lib IddCxStub.lib OneCoreUAP.lib avrt.lib d3d11.lib dxgi.lib ntdll.lib
"$C" $D ask.cpp /Fo:out/ /Fe:out/rig-monitors.exe /link /NOLOGO swdevice.lib cfgmgr32.lib onecoreuap.lib
"$VC/bin/Hostx64/x64/dumpbin.exe" /nologo /exports out/rig-monitors.dll | grep FxDriverEntryUm
# The package, with its catalogue: Windows takes a driver only by that. It is signed in the test machine.
mkdir -p pkg; cp out/rig-monitors.dll out/rig-monitors.exe rig-monitors.inf LICENSE pkg/; "$W/bin/$V/x86/Inf2Cat.exe" "/driver:$(cygpath -w "$PWD/pkg")" /os:10_GE_X64 | tail -n 2
