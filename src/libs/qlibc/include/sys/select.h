/* Заголовочный файл sys/select.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_SYS_SELECT_H
#define _CUBE_SYS_SELECT_H

#include <sys/types.h>
#include <sys/time.h>
#include <signal.h>

#define FD_SETSIZE 64

typedef struct {
    unsigned long __fds_bits[(FD_SETSIZE + 63) / 64];
} fd_set;

#define FD_ZERO(set) do { for (unsigned i = 0; i < sizeof(fd_set) / sizeof(unsigned long); i++) ((set)->__fds_bits[i] = 0); } while (0)
#define FD_SET(fd, set) ((set)->__fds_bits[(fd) / 64] |= (1UL << ((fd) % 64)))
#define FD_CLR(fd, set) ((set)->__fds_bits[(fd) / 64] &= ~(1UL << ((fd) % 64)))
#define FD_ISSET(fd, set) (((set)->__fds_bits[(fd) / 64] & (1UL << ((fd) % 64))) != 0)

int select(int nfds, fd_set *readfds, fd_set *writefds,
           fd_set *exceptfds, struct timeval *timeout);
int pselect(int nfds, fd_set *readfds, fd_set *writefds,
            fd_set *exceptfds, const struct timespec *timeout,
            const sigset_t *sigmask);

#endif
