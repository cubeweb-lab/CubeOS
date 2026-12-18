/* Заголовочный файл sys/times.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_SYS_TIMES_H
#define _CUBE_SYS_TIMES_H

#include <sys/types.h>

typedef int64_t clock_t;

struct tms {
    clock_t tms_utime;
    clock_t tms_stime;
    clock_t tms_cutime;
    clock_t tms_cstime;
};

clock_t times(struct tms *buf);

#endif
