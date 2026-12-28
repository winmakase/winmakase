/* A mouse for a Hyprland that has none. Each line on standard input is a move:
 * "to X Y" puts it there, "by X Y" moves it by so much, as a hand does. "click 0 0"
 * presses its left button and lets go, "down 272 0" and "up 272 0" do one of the two with
 * any button, and "wheel 1 0" turns the wheel towards the hand by a notch, -1 away from it.
 * The two numbers after the program's name are the width and height of all monitors.
 */
#include "mouse.h"
#include <linux/input-event-codes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <wayland-client.h>

static struct zwlr_virtual_pointer_manager_v1 *manager;

static void found(void *d, struct wl_registry *r, uint32_t name, const char *what, uint32_t version) {
    if (!strcmp(what, zwlr_virtual_pointer_manager_v1_interface.name))
        manager = wl_registry_bind(r, name, &zwlr_virtual_pointer_manager_v1_interface, 1);
}
static void lost(void *d, struct wl_registry *r, uint32_t name) {}
static const struct wl_registry_listener on_registry = {found, lost};

int main(int argc, char **argv) {
    struct wl_display *display = argc == 3 ? wl_display_connect(NULL) : NULL;
    if (!display)
        return fprintf(stderr, "pointer: no display\n"), 2;
    wl_registry_add_listener(wl_display_get_registry(display), &on_registry, NULL);
    wl_display_roundtrip(display);
    if (!manager)
        return fprintf(stderr, "pointer: Hyprland lacks a protocol\n"), 2;
    struct zwlr_virtual_pointer_v1 *mouse = zwlr_virtual_pointer_manager_v1_create_virtual_pointer(manager, NULL);
    wl_display_roundtrip(display);

    char how[8];
    int x, y;
    while (scanf("%7s %d %d", how, &x, &y) == 3) {
        struct timespec now;
        clock_gettime(CLOCK_MONOTONIC, &now);
        uint32_t ms = now.tv_sec * 1000 + now.tv_nsec / 1000000;
        if (!strcmp(how, "to"))
            zwlr_virtual_pointer_v1_motion_absolute(mouse, ms, x, y, atoi(argv[1]), atoi(argv[2]));
        else if (!strcmp(how, "by"))
            zwlr_virtual_pointer_v1_motion(mouse, ms, wl_fixed_from_int(x), wl_fixed_from_int(y));
        else if (!strcmp(how, "wheel")) {
            zwlr_virtual_pointer_v1_axis_source(mouse, WL_POINTER_AXIS_SOURCE_WHEEL);
            zwlr_virtual_pointer_v1_axis_discrete(mouse, ms, WL_POINTER_AXIS_VERTICAL_SCROLL, wl_fixed_from_int(15 * x), x);
        } else if (!strcmp(how, "down") || !strcmp(how, "up"))
            zwlr_virtual_pointer_v1_button(mouse, ms, x, how[0] == 'd');
        else {
            zwlr_virtual_pointer_v1_button(mouse, ms, BTN_LEFT, WL_POINTER_BUTTON_STATE_PRESSED);
            zwlr_virtual_pointer_v1_frame(mouse);
            zwlr_virtual_pointer_v1_button(mouse, ms, BTN_LEFT, WL_POINTER_BUTTON_STATE_RELEASED);
        }
        zwlr_virtual_pointer_v1_frame(mouse);
        wl_display_roundtrip(display);
    }
    wl_display_disconnect(display);
    return 0;
}
