/* Заголовочный файл poll.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_POLL_H
#define _CUBE_POLL_H

#define POLLIN  0x0001
#define POLLPRI 0x0002
#define POLLOUT 0x0004
#define POLLERR 0x0008
#define POLLHUP 0x0010
#define POLLNVAL 0x0020

typedef unsigned long nfds_t;

struct pollfd {
    int fd;
    short events;
    short revents;
};

int poll(struct pollfd *fds, nfds_t nfds, int timeout);

#endif
