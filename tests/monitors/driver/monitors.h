// What the driver and the program that asks it have to agree on.
#pragma once
#include <guiddef.h>
// {6E1B9A52-7D0C-4B0A-9C55-6C2E0E0F5D17}
static const GUID GUID_RIG_MONITORS = { 0x6e1b9a52, 0x7d0c, 0x4b0a, { 0x9c, 0x55, 0x6c, 0x2e, 0x0e, 0x0f, 0x5d, 0x17 } };
constexpr unsigned RIG_MONITORS = 3;
// In: one DWORD, whose bits 0 to 2 say which monitors are to be there. Those that go leave in one go, before any other comes.
#define IOCTL_RIG_MONITORS CTL_CODE(FILE_DEVICE_VIDEO, 0x900, METHOD_BUFFERED, FILE_ANY_ACCESS)
