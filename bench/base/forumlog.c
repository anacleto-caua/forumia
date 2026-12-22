/* Logs every call of `forum` without changing it. Two programs from one file:

   LAUNCHER  /usr/local/bin/forum: becomes the real binary, in the same
             process, with the library below loaded into it.
   (library) copies each read of stdin and write to stdout or stderr, as it
             happens, into a memory-mapped file, with arguments, folder, times
             and exit code. No extra process, system call or pipe per write:
             slowing writes down changes what `forum ... | head` prints.

   Without /dev/shm/bench-calls nothing is recorded. It is in memory because
   creating a file on the container's disk takes longer than a call of forum;
   recorder.py saves the files. record.py reads them. */

#define _GNU_SOURCE
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define CALLS "/dev/shm/bench-calls"
#define FORUM "/opt/bench/forum"
#define LIB "/opt/bench/forumlog.so"

#ifdef LAUNCHER
int main(int argc, char **argv) {
    (void)argc;
    if (access(CALLS, W_OK) == 0 && !getenv("LD_PRELOAD")) setenv("LD_PRELOAD", LIB, 1);
    execv(FORUM, argv);
    return 127;
}
#else
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/mman.h>
#include <sys/statvfs.h>
#include <sys/uio.h>
#include <time.h>

#define SIZE (16L << 20) /* sparse: only what is written takes space */

/* The file: "FLOG", 4 bytes free, used size (8), then records: total size (4),
   kind (1), fd (1), 2 free, time ns (8), result (8), errno (4), wanted (4), data. */
struct head { char magic[4]; uint32_t lost; _Atomic uint64_t used; };
struct rec { uint32_t size; uint8_t kind, fd; uint16_t free; uint64_t time; int64_t result; int32_t err; uint32_t wanted; };

static struct head *map;
static ssize_t (*real_read)(int, void *, size_t);
static ssize_t (*real_write)(int, const void *, size_t);
static ssize_t (*real_readv)(int, const struct iovec *, int);
static ssize_t (*real_writev)(int, const struct iovec *, int);

static uint64_t now(void) {
    struct timespec t;
    clock_gettime(CLOCK_REALTIME, &t);
    return t.tv_sec * 1000000000ull + t.tv_nsec;
}

static void put(int kind, int fd, int64_t result, int err, size_t wanted, const struct iovec *v, int n, size_t len) {
    if (!map) return;
    size_t size = (sizeof(struct rec) + len + 7) & ~7ul;
    uint64_t at = atomic_fetch_add(&map->used, size);
    if (at + size > SIZE) { map->lost = 1; return; }
    struct rec *r = (struct rec *)((char *)map + at);
    r->kind = kind, r->fd = fd, r->time = now(), r->result = result, r->err = err, r->wanted = wanted;
    char *to = (char *)(r + 1);
    for (int i = 0; i < n && len; i++) {
        size_t part = v[i].iov_len < len ? v[i].iov_len : len;
        memcpy(to, v[i].iov_base, part);
        to += part, len -= part;
    }
    atomic_thread_fence(memory_order_release);
    r->size = size;
}

static void text(int kind, int fd, const char *s, size_t len) {
    struct iovec v = {(void *)s, len};
    put(kind, fd, len, 0, len, &v, 1, len);
}

static void finished(int status, void *arg) {
    (void)arg;
    put('X', 0, status, 0, 0, NULL, 0, 0);
}

__attribute__((constructor)) static void start(int argc, char **argv) {
    unsetenv("LD_PRELOAD"); /* git, started by forum, runs bare */
    real_read = dlsym(RTLD_NEXT, "read"), real_write = dlsym(RTLD_NEXT, "write");
    real_readv = dlsym(RTLD_NEXT, "readv"), real_writev = dlsym(RTLD_NEXT, "writev");
    char path[4200], buf[4096];
    uint64_t t = now();
    snprintf(path, sizeof path, CALLS "/%llu-%d", (unsigned long long)t, getpid());
    struct statvfs space;
    if (statvfs(CALLS, &space) || space.f_bavail * space.f_frsize < 2 * SIZE) return; /* writing past the end would kill forum */
    int file = open(path, O_RDWR | O_CREAT | O_EXCL | O_CLOEXEC, 0644);
    if (file < 0 || ftruncate(file, SIZE)) return;
    void *m = mmap(NULL, SIZE, PROT_READ | PROT_WRITE, MAP_SHARED, file, 0);
    close(file);
    if (m == MAP_FAILED) return;
    map = m;
    atomic_store(&map->used, sizeof *map);
    memcpy(map->magic, "FLOG", 4);
    for (int i = 0; i < argc; i++) text('A', 0, argv[i], strlen(argv[i]));
    if (getcwd(buf, sizeof buf)) text('C', 0, buf, strlen(buf));
    for (int fd = 0; fd < 3; fd++) {
        char link[32];
        snprintf(link, sizeof link, "/proc/self/fd/%d", fd);
        ssize_t n = readlink(link, buf, sizeof buf);
        if (n > 0) text('F', fd, buf, n);
    }
    put('S', 0, getpid(), 0, getppid(), NULL, 0, 0);
    on_exit(finished, NULL);
}

static size_t total(const struct iovec *v, int n) {
    size_t sum = 0;
    for (int i = 0; i < n; i++) sum += v[i].iov_len;
    return sum;
}

#define LOGGED(call, kind, low, high, v, n, wanted) \
    ssize_t got = call;                             \
    if (fd >= low && fd <= high) {                  \
        int e = errno;                              \
        put(kind, fd, got, got < 0 ? e : 0, wanted, v, n, got > 0 ? got : 0); \
        errno = e;                                  \
    }                                               \
    return got;

ssize_t read(int fd, void *b, size_t n) {
    struct iovec v = {b, n};
    LOGGED(real_read(fd, b, n), 'R', 0, 0, &v, 1, n)
}
ssize_t write(int fd, const void *b, size_t n) {
    struct iovec v = {(void *)b, n};
    LOGGED(real_write(fd, b, n), 'W', 1, 2, &v, 1, n)
}
ssize_t readv(int fd, const struct iovec *v, int c) { LOGGED(real_readv(fd, v, c), 'R', 0, 0, v, c, total(v, c)) }
ssize_t writev(int fd, const struct iovec *v, int c) { LOGGED(real_writev(fd, v, c), 'W', 1, 2, v, c, total(v, c)) }
#endif
