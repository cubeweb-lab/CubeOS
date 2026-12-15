/* Заголовочный файл sys/types.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_SYS_TYPES_H
#define _CUBE_SYS_TYPES_H

#include <stddef.h>
#include <stdint.h>

typedef int64_t  ssize_t;
typedef int64_t  off_t;
typedef int64_t  off64_t;
typedef int32_t  pid_t;
typedef uint32_t uid_t;
typedef uint32_t gid_t;
typedef uint32_t mode_t;
typedef uint64_t dev_t;
typedef uint64_t ino_t;
typedef uint32_t nlink_t;
typedef int64_t  time_t;
typedef int64_t  suseconds_t;
typedef uint32_t useconds_t;
typedef uint64_t blksize_t;
typedef uint64_t blkcnt_t;
typedef uint64_t rlim_t;
typedef uint64_t fsblkcnt_t;
typedef uint64_t fsfilcnt_t;
typedef int32_t  id_t;
typedef int32_t  key_t;
typedef int32_t  clockid_t;
typedef int32_t  timer_t;
typedef uint64_t pthread_t;
typedef uint32_t pthread_key_t;
typedef uint32_t pthread_once_t;

#endif
