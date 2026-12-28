/* A US keyboard for a Hyprland that has none. Each line on standard input is a
 * chord: the modifier mask Hyprland uses (64 Super, 1 Shift, 4 Ctrl, 8 Alt), then
 * a key's Linux number (3 is the key marked 2, which X11 and Omarchy call code:11).
 */
#define _GNU_SOURCE
#include "keys.h"
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#include <wayland-client.h>

static const char map[] =
    "xkb_keymap {\n"
    "xkb_keycodes { include \"evdev+aliases(qwerty)\" };\n"
    "xkb_types { include \"complete\" };\n"
    "xkb_compatibility { include \"complete\" };\n"
    "xkb_symbols { include \"pc+us+inet(evdev)\" };\n"
    "};\n";
static struct wl_display *display;
static struct wl_seat *seat;
static struct zwp_virtual_keyboard_manager_v1 *manager;
static struct zwp_virtual_keyboard_v1 *board;

static void found(void *d, struct wl_registry *r, uint32_t name, const char *what, uint32_t version) {
    if (!strcmp(what, wl_seat_interface.name))
        seat = wl_registry_bind(r, name, &wl_seat_interface, 1);
    else if (!strcmp(what, zwp_virtual_keyboard_manager_v1_interface.name))
        manager = wl_registry_bind(r, name, &zwp_virtual_keyboard_manager_v1_interface, 1);
}
static void lost(void *d, struct wl_registry *r, uint32_t name) {}
static const struct wl_registry_listener on_registry = {found, lost};

static void key(unsigned code, int down, unsigned held) {
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    zwp_virtual_keyboard_v1_key(board, now.tv_sec * 1000 + now.tv_nsec / 1000000, code, down);
    zwp_virtual_keyboard_v1_modifiers(board, held, 0, 0, 0);
    wl_display_roundtrip(display);
    usleep(15000);
}

int main(void) {
    display = wl_display_connect(NULL);
    if (!display)
        return fprintf(stderr, "keyboard: no display\n"), 2;
    wl_registry_add_listener(wl_display_get_registry(display), &on_registry, NULL);
    wl_display_roundtrip(display);
    if (!seat || !manager)
        return fprintf(stderr, "keyboard: Hyprland lacks a protocol\n"), 2;
    board = zwp_virtual_keyboard_manager_v1_create_virtual_keyboard(manager, seat);
    int fd = memfd_create("keymap", MFD_CLOEXEC);
    if (write(fd, map, sizeof map) != sizeof map)
        return 3;
    zwp_virtual_keyboard_v1_keymap(board, WL_KEYBOARD_KEYMAP_FORMAT_XKB_V1, fd, sizeof map);
    wl_display_roundtrip(display);

    static const struct { unsigned mask, code; } modifiers[] = {{64, 125}, {4, 29}, {8, 56}, {1, 42}};
    unsigned mask, code;
    while (scanf("%u %u", &mask, &code) == 2) {
        static unsigned stays; /* "64 0" holds Super down, and "0 0" lets go. */
        for (int i = 0; !code && i < 4; i++)
            if ((mask ^ stays) & modifiers[i].mask)
                key(modifiers[i].code, !!(mask & modifiers[i].mask), stays ^= modifiers[i].mask);
        if (!code)
            continue;
        unsigned held = 0;
        for (int i = 0; i < 4; i++)
            if (mask & modifiers[i].mask)
                key(modifiers[i].code, 1, held |= modifiers[i].mask);
        key(code, 1, held);
        key(code, 0, held);
        for (int i = 3; i >= 0; i--)
            if (mask & modifiers[i].mask)
                key(modifiers[i].code, 0, held &= ~modifiers[i].mask);
    }
    wl_display_disconnect(display);
    return 0;
}
