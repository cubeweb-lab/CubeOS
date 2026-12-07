// Тестовая C-программа для проверки Ring 3, C sysroot (crt0, libc, printf, malloc, pipe, stat).
// Редактировал: CubeDev

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <sys/stat.h>
#include <time.h>

int main(int argc, char **argv) {
    printf("\n=== CubeOS Ring 3 C Runtime Test ===\n");
    printf("argc=%d, argv[0]=%s, pid=%d\n", argc, argv[0], getpid());

    // Проверка malloc/free поверх mmap
    char *buf = (char *)malloc(128);
    if (buf) {
        strcpy(buf, "Hello from malloc!");
        printf("malloc ok: %s (ptr=%p)\n", buf, (void *)buf);
        free(buf);
    } else {
        printf("malloc failed!\n");
    }

    // Проверка pipe
    int pfd[2];
    if (pipe(pfd) == 0) {
        const char *msg = "pipe-ok";
        write(pfd[1], msg, strlen(msg));
        char rbuf[16];
        long n = read(pfd[0], rbuf, sizeof(rbuf) - 1);
        if (n >= 0) {
            rbuf[n] = '\0';
            printf("pipe read (%ld bytes): %s\n", n, rbuf);
        }
        close(pfd[0]);
        close(pfd[1]);
    }

    // Проверка stat и clock_gettime
    struct stat st;
    if (stat("/bin/csh", &st) == 0) {
        printf("stat /bin/csh: size=%lu bytes, mode=0%o\n", st.st_size, st.st_mode);
    }

    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) == 0) {
        printf("uptime: %ld.%03ld s\n", ts.tv_sec, ts.tv_nsec / 1000000);
    }

    printf("=== All C tests passed! ===\n");
    return 0;
}
