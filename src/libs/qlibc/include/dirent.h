/* Заголовочный файл dirent.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_DIRENT_H
#define _CUBE_DIRENT_H

#include <sys/types.h>

#define DT_UNKNOWN 0
#define DT_DIR     4
#define DT_REG     8

struct dirent {
    uint64_t d_ino;
    uint64_t d_off;
    uint16_t d_reclen;
    uint8_t  d_type;
    char     d_name[256];
};

typedef struct DIR {
    int fd;
    size_t pos;
    size_t len;
    char buf[2048];
} DIR;

DIR *opendir(const char *name);
struct dirent *readdir(DIR *dirp);
int closedir(DIR *dirp);

#endif
