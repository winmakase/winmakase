/* A window with nothing in it, for Hyprland to manage.
 *
 *   window CLASS TITLE       an ordinary window
 *   window --full CLASS TITLE
 *                            one that asks for the whole monitor before it is
 *                            there, as a game does
 *   window --layer NAME      a bar along the top, 26 high, as Omarchy's is
 *   window --surface NAME WISH SIZE
 *                            over the windows, as Omarchy's menu and panels
 *                            are. WISH says how it wants the keyboard: none,
 *                            exclusive or demand. SIZE is whole, the monitor's
 *                            as Omarchy's are, or corner, 200 by 100
 *
 * It closes when asked to, or when its standard input ends. A line on standard
 * input becomes a window's title, and a surface's new wish, but for these:
 *
 *   :word FILE       asks Hyprland for the word that lets a window come to the
 *                    front, by the last key or focus it had, and puts it there
 *   :bare FILE       the same, with nothing to show for it
 *   :front FILE      comes to the front with the word that is there
 *   :hold  :free     holds the mouse as a game does, and lets it go
 *   :full  :small    asks for the whole monitor, as a browser does for F11, and
 *                    for the size it had
 *
 * With KEYS_TO set, what the keyboard tells it goes into that file, a line each.
 */
#define _GNU_SOURCE
#include "activation.h"
#include "constraints.h"
#include "layer.h"
#include "xdg.h"
#include <fcntl.h>
#include <poll.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <wayland-client.h>

static struct wl_compositor *compositor;
static struct wl_shm *shm;
static struct xdg_wm_base *base;
static struct zwlr_layer_shell_v1 *layers;
static struct wl_surface *surface;
static struct wl_seat *seat_;
static struct xdg_activation_v1 *fronts;
static struct zwp_pointer_constraints_v1 *holds;
static struct xdg_toplevel *window;
static uint32_t serial_; /* of the last key or focus it had */
static int width = 640, height = 480, open_ = 1;
static const char *name_;
static int keys_to = -1;

static void draw(void) {
    size_t size = (size_t)width * height * 4;
    int fd = memfd_create("window", MFD_CLOEXEC);
    if (fd < 0 || ftruncate(fd, size))
        exit(3);
    struct wl_shm_pool *pool = wl_shm_create_pool(shm, fd, size);
    struct wl_buffer *buffer =
        wl_shm_pool_create_buffer(pool, 0, width, height, width * 4, WL_SHM_FORMAT_XRGB8888);
    wl_shm_pool_destroy(pool);
    close(fd);
    wl_surface_attach(surface, buffer, 0, 0);
    wl_surface_damage(surface, 0, 0, width, height);
    wl_surface_commit(surface);
}

static void ping(void *d, struct xdg_wm_base *b, uint32_t serial) { xdg_wm_base_pong(b, serial); }
static const struct xdg_wm_base_listener on_base = {ping};

static void placed(void *d, struct xdg_surface *s, uint32_t serial) {
    xdg_surface_ack_configure(s, serial);
    draw();
}
static const struct xdg_surface_listener on_surface = {placed};

static void sized(void *d, struct xdg_toplevel *t, int32_t w, int32_t h, struct wl_array *states) {
    if (w > 0 && h > 0)
        width = w, height = h;
}
static void closed(void *d, struct xdg_toplevel *t) { open_ = 0; }
static void bounds(void *d, struct xdg_toplevel *t, int32_t w, int32_t h) {}
static void can(void *d, struct xdg_toplevel *t, struct wl_array *what) {}
static const struct xdg_toplevel_listener on_window = {sized, closed, bounds, can};

static void bar_placed(void *d, struct zwlr_layer_surface_v1 *s, uint32_t serial, uint32_t w, uint32_t h) {
    zwlr_layer_surface_v1_ack_configure(s, serial);
    width = w, height = h;
    draw();
}
static void bar_closed(void *d, struct zwlr_layer_surface_v1 *s) { open_ = 0; }
static const struct zwlr_layer_surface_v1_listener on_bar = {bar_placed, bar_closed};

static int wish(const char *said) {
    if (!strcmp(said, "exclusive"))
        return ZWLR_LAYER_SURFACE_V1_KEYBOARD_INTERACTIVITY_EXCLUSIVE;
    if (!strcmp(said, "demand"))
        return ZWLR_LAYER_SURFACE_V1_KEYBOARD_INTERACTIVITY_ON_DEMAND;
    if (!strcmp(said, "none"))
        return ZWLR_LAYER_SURFACE_V1_KEYBOARD_INTERACTIVITY_NONE;
    fprintf(stderr, "window: no such wish: %s\n", said);
    exit(2);
}

static void tell(const char *what, uint32_t key) {
    char line[256];
    int size = key ? snprintf(line, sizeof line, "%s %s %u\n", name_, what, key)
                   : snprintf(line, sizeof line, "%s %s\n", name_, what);
    if (write(keys_to, line, size) != size)
        exit(3);
}
static void keymap(void *d, struct wl_keyboard *k, uint32_t format, int fd, uint32_t size) { close(fd); }
static void enter(void *d, struct wl_keyboard *k, uint32_t serial, struct wl_surface *s, struct wl_array *down) {
    serial_ = serial;
    tell("has it", 0);
}
static void leave(void *d, struct wl_keyboard *k, uint32_t serial, struct wl_surface *s) { tell("loses it", 0); }
static void pressed(void *d, struct wl_keyboard *k, uint32_t serial, uint32_t time, uint32_t key, uint32_t down) {
    serial_ = serial;
    if (down)
        tell("hears", key);
}
static void held(void *d, struct wl_keyboard *k, uint32_t serial, uint32_t a, uint32_t b, uint32_t c, uint32_t e) {}
static void repeat(void *d, struct wl_keyboard *k, int32_t rate, int32_t delay) {}
static const struct wl_keyboard_listener on_keyboard = {keymap, enter, leave, pressed, held, repeat};

static void able(void *d, struct wl_seat *seat, uint32_t what) {
    static struct wl_keyboard *keyboard;
    if (!keyboard && (what & WL_SEAT_CAPABILITY_KEYBOARD))
        wl_keyboard_add_listener(keyboard = wl_seat_get_keyboard(seat), &on_keyboard, NULL);
}
static void named(void *d, struct wl_seat *seat, const char *name) {}
static const struct wl_seat_listener on_seat = {able, named};

static char word_to[200];
static void word(void *d, struct xdg_activation_token_v1 *t, const char *said) {
    FILE *file = fopen(word_to, "w");
    if (!file || fputs(said, file) < 0 || fclose(file))
        exit(3);
    xdg_activation_token_v1_destroy(t);
}
static const struct xdg_activation_token_v1_listener on_word = {word};

static void locked(void *d, struct zwp_locked_pointer_v1 *l) { tell("holds the mouse", 0); }
static void unlocked(void *d, struct zwp_locked_pointer_v1 *l) { tell("has lost the mouse", 0); }
static const struct zwp_locked_pointer_v1_listener on_hold = {locked, unlocked};

static void obey(const char *line) {
    static struct wl_pointer *mouse;
    static struct zwp_locked_pointer_v1 *hold;
    char file[200] = "", said[256] = "";
    sscanf(line, "%*s %199s", file);
    if (!strncmp(line, ":word ", 6) || !strncmp(line, ":bare ", 6)) {
        struct xdg_activation_token_v1 *ask = xdg_activation_v1_get_activation_token(fronts);
        xdg_activation_token_v1_add_listener(ask, &on_word, NULL);
        strcpy(word_to, file);
        if (line[1] == 'w')
            xdg_activation_token_v1_set_serial(ask, serial_, seat_);
        xdg_activation_token_v1_commit(ask);
    } else if (!strncmp(line, ":front ", 7)) {
        FILE *from = fopen(file, "r");
        if (!from || !fgets(said, sizeof said, from))
            exit(3);
        fclose(from);
        xdg_activation_v1_activate(fronts, said, surface);
    } else if (!strcmp(line, ":hold") && !hold) {
        if (!mouse)
            mouse = wl_seat_get_pointer(seat_);
        hold = zwp_pointer_constraints_v1_lock_pointer(holds, surface, mouse, NULL,
                                                       ZWP_POINTER_CONSTRAINTS_V1_LIFETIME_PERSISTENT);
        zwp_locked_pointer_v1_add_listener(hold, &on_hold, NULL);
    } else if (!strcmp(line, ":free") && hold) {
        zwp_locked_pointer_v1_destroy(hold);
        hold = NULL;
    } else if (!strcmp(line, ":full") && window) {
        xdg_toplevel_set_fullscreen(window, NULL);
    } else if (!strcmp(line, ":small") && window) {
        xdg_toplevel_unset_fullscreen(window);
    } else {
        fprintf(stderr, "window: what is %s\n", line);
        exit(2);
    }
}

static void found(void *d, struct wl_registry *r, uint32_t name, const char *what, uint32_t version) {
    if (!strcmp(what, wl_compositor_interface.name))
        compositor = wl_registry_bind(r, name, &wl_compositor_interface, 4);
    else if (!strcmp(what, wl_shm_interface.name))
        shm = wl_registry_bind(r, name, &wl_shm_interface, 1);
    else if (!strcmp(what, xdg_wm_base_interface.name))
        base = wl_registry_bind(r, name, &xdg_wm_base_interface, 5);
    else if (!strcmp(what, zwlr_layer_shell_v1_interface.name))
        layers = wl_registry_bind(r, name, &zwlr_layer_shell_v1_interface, 4);
    else if (!strcmp(what, xdg_activation_v1_interface.name))
        fronts = wl_registry_bind(r, name, &xdg_activation_v1_interface, 1);
    else if (!strcmp(what, zwp_pointer_constraints_v1_interface.name))
        holds = wl_registry_bind(r, name, &zwp_pointer_constraints_v1_interface, 1);
    else if (keys_to >= 0 && !strcmp(what, wl_seat_interface.name))
        wl_seat_add_listener(seat_ = wl_registry_bind(r, name, &wl_seat_interface, 1), &on_seat, NULL);
}
static void lost(void *d, struct wl_registry *r, uint32_t name) {}
static const struct wl_registry_listener on_registry = {found, lost};

int main(int argc, char **argv) {
    /* The recorder's lines to its other windows came along. Those would not end with it. */
    close_range(3, ~0U, 0);
    int is_surface = argc == 5 && !strcmp(argv[1], "--surface");
    int is_bar = argc == 3 && !strcmp(argv[1], "--layer");
    int is_full = argc == 4 && !strcmp(argv[1], "--full");
    struct wl_display *display = argc == 3 || is_surface || is_full ? wl_display_connect(NULL) : NULL;
    if (!display)
        return fprintf(stderr, "window: no display\n"), 2;
    name_ = is_bar || is_surface || is_full ? argv[2] : argv[1];
    if (getenv("KEYS_TO") && (keys_to = open(getenv("KEYS_TO"), O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0600)) < 0)
        return fprintf(stderr, "window: no KEYS_TO\n"), 2;
    wl_registry_add_listener(wl_display_get_registry(display), &on_registry, NULL);
    wl_display_roundtrip(display);
    if (!compositor || !shm || !base || !layers || !fronts || !holds)
        return fprintf(stderr, "window: Hyprland lacks a protocol\n"), 2;
    xdg_wm_base_add_listener(base, &on_base, NULL);
    surface = wl_compositor_create_surface(compositor);

    struct zwlr_layer_surface_v1 *bar = NULL;
    if (is_bar || is_surface) {
        bar = zwlr_layer_shell_v1_get_layer_surface(
            layers, surface, NULL, is_bar ? ZWLR_LAYER_SHELL_V1_LAYER_TOP : ZWLR_LAYER_SHELL_V1_LAYER_OVERLAY, argv[2]);
        zwlr_layer_surface_v1_add_listener(bar, &on_bar, NULL);
    }
    if (is_surface) {
        uint32_t edges = ZWLR_LAYER_SURFACE_V1_ANCHOR_BOTTOM | ZWLR_LAYER_SURFACE_V1_ANCHOR_RIGHT;
        if (!strcmp(argv[4], "corner"))
            zwlr_layer_surface_v1_set_size(bar, 200, 100);
        else
            edges |= ZWLR_LAYER_SURFACE_V1_ANCHOR_TOP | ZWLR_LAYER_SURFACE_V1_ANCHOR_LEFT;
        zwlr_layer_surface_v1_set_anchor(bar, edges);
        zwlr_layer_surface_v1_set_exclusive_zone(bar, -1);
        zwlr_layer_surface_v1_set_keyboard_interactivity(bar, wish(argv[3]));
    } else if (is_bar) {
        zwlr_layer_surface_v1_set_size(bar, 0, 26);
        zwlr_layer_surface_v1_set_anchor(bar, ZWLR_LAYER_SURFACE_V1_ANCHOR_TOP |
                                                  ZWLR_LAYER_SURFACE_V1_ANCHOR_LEFT |
                                                  ZWLR_LAYER_SURFACE_V1_ANCHOR_RIGHT);
        zwlr_layer_surface_v1_set_exclusive_zone(bar, 26);
    } else {
        struct xdg_surface *role = xdg_wm_base_get_xdg_surface(base, surface);
        xdg_surface_add_listener(role, &on_surface, NULL);
        window = xdg_surface_get_toplevel(role);
        xdg_toplevel_add_listener(window, &on_window, NULL);
        xdg_toplevel_set_app_id(window, name_);
        xdg_toplevel_set_title(window, argv[argc - 1]);
        if (is_full)
            xdg_toplevel_set_fullscreen(window, NULL);
    }
    wl_surface_commit(surface);

    struct pollfd wait[2] = {{wl_display_get_fd(display), POLLIN, 0}, {0, POLLIN, 0}};
    while (open_) {
        wl_display_dispatch_pending(display);
        wl_display_flush(display);
        if (!open_ || poll(wait, 2, -1) < 0)
            break;
        if (wait[1].revents) {
            char line[256];
            ssize_t count = read(0, line, sizeof line - 1);
            if (count <= 0)
                break;
            line[count] = 0;
            line[strcspn(line, "\n")] = 0;
            if (line[0] == ':')
                obey(line);
            else if (window)
                xdg_toplevel_set_title(window, line);
            else if (is_surface) {
                zwlr_layer_surface_v1_set_keyboard_interactivity(bar, wish(line));
                wl_surface_commit(surface);
            }
        }
        if (wait[0].revents && wl_display_dispatch(display) < 0)
            break;
    }
    /* Leaving destroys everything in order, as an app that quits does. */
    wl_display_disconnect(display);
    return 0;
}
