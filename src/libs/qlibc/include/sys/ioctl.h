/* Заголовочный файл sys/ioctl.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_SYS_IOCTL_H
#define _CUBE_SYS_IOCTL_H

#define TIOCGWINSZ 0x5413
int ioctl(int fd, unsigned long request, ...);

#endif
