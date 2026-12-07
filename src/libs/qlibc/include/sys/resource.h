/* Заголовочный файл sys/resource.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_SYS_RESOURCE_H
#define _CUBE_SYS_RESOURCE_H

#include <sys/types.h>

#define RLIM_INFINITY ((rlim_t)-1)
#define RLIMIT_CPU     0
#define RLIMIT_FSIZE   1
#define RLIMIT_DATA    2
#define RLIMIT_STACK   3
#define RLIMIT_CORE    4
#define RLIMIT_RSS     5
#define RLIMIT_NPROC   6
#define RLIMIT_NOFILE  7
#define RLIMIT_MEMLOCK 8
#define RLIMIT_AS      9
#define RLIMIT_LOCKS   10

struct rlimit {
    rlim_t rlim_cur;
    rlim_t rlim_max;
};

int getrlimit(int resource, struct rlimit *rlim);
int setrlimit(int resource, const struct rlimit *rlim);

#endif
