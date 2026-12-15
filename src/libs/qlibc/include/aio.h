/* Заголовочный файл aio.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_AIO_H
#define _CUBE_AIO_H

#include <stddef.h>
#include <sys/types.h>
#include <time.h>
#include <signal.h>

struct aiocb {
    int aio_fildes;
    off_t aio_offset;
    volatile void *aio_buf;
    size_t aio_nbytes;
    int aio_reqprio;
    struct sigevent aio_sigevent;
    int aio_lio_opcode;
};

#define LIO_READ  0
#define LIO_WRITE 1
#define LIO_NOP   2
#define LIO_WAIT  0
#define LIO_NOWAIT 1

#define AIO_CANCELED    0
#define AIO_NOTCANCELED 1
#define AIO_ALLDONE     2

int aio_read(struct aiocb *aiocbp);
int aio_write(struct aiocb *aiocbp);
int aio_error(const struct aiocb *aiocbp);
ssize_t aio_return(struct aiocb *aiocbp);
int aio_cancel(int fd, struct aiocb *aiocbp);
int aio_fsync(int op, struct aiocb *aiocbp);
int aio_suspend(const struct aiocb *const list[], int nent,
                const struct timespec *timeout);
int lio_listio(int mode, struct aiocb *const list[], int nent,
               struct sigevent *sig);

#endif
