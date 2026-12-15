/* Заголовочный файл ulimit.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_ULIMIT_H
#define _CUBE_ULIMIT_H

#define UL_GETFSIZE 1
#define UL_SETFSIZE 2

long ulimit(int cmd, ...);

#endif
