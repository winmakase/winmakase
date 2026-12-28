/* Hyprland's headless backend has no graphics node of its own and will not start
 * without one from another backend: a real screen's, or a parent Wayland
 * session's. This gives it vgem, the kernel's node with no graphics card behind
 * it. Loaded with LD_PRELOAD, it replaces two functions of libaquamarine 0.16.0,
 * both of which only return -1. Hyprland and its libraries stay as Arch built them.
 */
#include <fcntl.h>

static int node(void) {
    static int fd = -1;
    if (fd < 0)
        fd = open("/dev/dri/card0", O_RDWR | O_CLOEXEC);
    return fd;
}

int _ZN10Aquamarine16CHeadlessBackend5drmFDEv(void *self) { return node(); }
int _ZN10Aquamarine16CHeadlessBackend15drmRenderNodeFDEv(void *self) { return node(); }
