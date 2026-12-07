/* Заголовочный файл sys/param.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_SYS_PARAM_H
#define _CUBE_SYS_PARAM_H

#define MAXPATHLEN 256
#define PATH_MAX   256
#ifndef MIN
#define MIN(a, b) (((a) < (b)) ? (a) : (b))
#endif
#ifndef MAX
#define MAX(a, b) (((a) > (b)) ? (a) : (b))
#endif

#endif
