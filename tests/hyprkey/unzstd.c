/* Decompresses zstd from stdin to stdout with the library Ubuntu already has: WSL
 * has no zstd program and no headers, and Arch's bootstrap is a .tar.zst.
 */
#include <stdio.h>
#include <stddef.h>

typedef struct { const void *data; size_t size, pos; } In;
typedef struct { void *data; size_t size, pos; } Out;
void *ZSTD_createDStream(void);
size_t ZSTD_decompressStream(void *stream, Out *out, In *in);
unsigned ZSTD_isError(size_t code);
const char *ZSTD_getErrorName(size_t code);

int main(void) {
    static char given[1 << 20], made[1 << 20];
    void *stream = ZSTD_createDStream();
    size_t count, left = 0;
    while ((count = fread(given, 1, sizeof given, stdin))) {
        In in = {given, count, 0};
        Out out;
        do {
            out = (Out){made, sizeof made, 0};
            left = ZSTD_decompressStream(stream, &out, &in);
            if (ZSTD_isError(left))
                return fprintf(stderr, "unzstd: %s\n", ZSTD_getErrorName(left)), 1;
            if (fwrite(made, 1, out.pos, stdout) != out.pos)
                return perror("unzstd"), 1;
        } while (in.pos < in.size || out.pos == sizeof made);
    }
    if (left)
        return fprintf(stderr, "unzstd: the input ends early\n"), 1;
    return fflush(stdout) ? 1 : 0;
}
