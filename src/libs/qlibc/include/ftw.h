/* Заголовочный файл ftw.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_FTW_H
#define _CUBE_FTW_H

#include <sys/stat.h>

#define FTW_F   0
#define FTW_D   1
#define FTW_DNR 2
#define FTW_NS  3
#define FTW_SL  4

#define FTW_PHYS  0x01
#define FTW_MOUNT 0x02
#define FTW_DEPTH 0x04
#define FTW_CHDIR 0x08

struct FTW {
    int base;
    int level;
};

int ftw(const char *dirpath,
        int (*fn)(const char *fpath, const struct stat *sb, int typeflag),
        int nopenfd);
int nftw(const char *dirpath,
         int (*fn)(const char *fpath, const struct stat *sb, int typeflag,
                   struct FTW *ftwbuf),
         int nopenfd, int flags);

#endif
