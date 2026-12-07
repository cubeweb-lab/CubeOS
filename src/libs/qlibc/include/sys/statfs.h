/* Заголовочный файл sys/statfs.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_SYS_STATFS_H
#define _CUBE_SYS_STATFS_H

#include <sys/types.h>

struct statfs {
    uint64_t f_type;
    uint64_t f_bsize;
    uint64_t f_blocks;
    uint64_t f_bfree;
    uint64_t f_bavail;
    uint64_t f_files;
    uint64_t f_ffree;
    uint64_t f_namelen;
};

int statfs(const char *path, struct statfs *buf);

#endif
