/* Заголовочный файл utime.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_UTIME_H
#define _CUBE_UTIME_H

#include <sys/types.h>

struct utimbuf {
    time_t actime;
    time_t modtime;
};

int utime(const char *filename, const struct utimbuf *times);

#endif
