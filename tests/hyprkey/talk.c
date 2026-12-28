/* Hyprland's two sockets, byte for byte, with nothing of hyprctl's in between.
 *
 *   talk raw DIR REQUEST    the reply as it is
 *   talk ask DIR REQUEST    the reply with "< " before every line. A reply that
 *                           ends in a newline ends in an empty "< " line.
 *   talk listen DIR         every event, as it comes
 */
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

int main(int argc, char **argv) {
    if (argc < 3 || chdir(argv[2]))
        return perror("talk"), 2;
    int listen = !strcmp(argv[1], "listen"), marks = !strcmp(argv[1], "ask");
    struct sockaddr_un to = {.sun_family = AF_UNIX};
    strcpy(to.sun_path, listen ? ".socket2.sock" : ".socket.sock");
    int s = socket(AF_UNIX, SOCK_STREAM, 0);
    if (connect(s, (struct sockaddr *)&to, sizeof to))
        return perror("talk: connect"), 2;
    if (!listen && write(s, argv[3], strlen(argv[3])) < 0)
        return perror("talk: write"), 2;

    char buffer[1 << 16];
    ssize_t count;
    int any = 0, fresh = marks;
    while ((count = read(s, buffer, sizeof buffer)) > 0) {
        any = 1;
        if (!marks) {
            fwrite(buffer, 1, count, stdout);
            fflush(stdout);
            continue;
        }
        for (ssize_t i = 0; i < count; i++) {
            if (fresh)
                fputs("< ", stdout);
            putchar(buffer[i]);
            fresh = buffer[i] == '\n';
        }
    }
    if (marks && any)
        puts(fresh ? "< " : "");
    return count < 0;
}
