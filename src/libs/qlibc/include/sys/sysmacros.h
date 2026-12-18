/* Заголовочный файл sys/sysmacros.h и sys/param.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_SYS_SYSMACROS_H
#define _CUBE_SYS_SYSMACROS_H

#define major(dev) (((unsigned int)(dev) >> 8) & 0xff)
#define minor(dev) ((unsigned int)(dev) & 0xff)
#define makedev(maj, min) ((((unsigned int)(maj) & 0xff) << 8) | ((unsigned int)(min) & 0xff))

#endif
