/* Заголовочный файл sys/uio.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_SYS_UIO_H
#define _CUBE_SYS_UIO_H

#include <sys/types.h>

#define IOV_MAX 1024

struct iovec {
    void  *iov_base;
    size_t iov_len;
};

ssize_t readv(int fd, const struct iovec *iov, int iovcnt);
ssize_t writev(int fd, const struct iovec *iov, int iovcnt);
ssize_t preadv(int fd, const struct iovec *iov, int iovcnt, off_t offset);
ssize_t pwritev(int fd, const struct iovec *iov, int iovcnt, off_t offset);

#endif
