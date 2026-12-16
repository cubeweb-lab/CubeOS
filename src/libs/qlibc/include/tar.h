/* Заголовочный файл tar.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_TAR_H
#define _CUBE_TAR_H

#define TMAGIC   "ustar"
#define TVERSION "00"
#define TMAGLEN  6
#define TVERSLEN 2

#define REGTYPE  '0'
#define AREGTYPE '\0'
#define LNKTYPE  '1'
#define SYMTYPE  '2'
#define CHRTYPE  '3'
#define BLKTYPE  '4'
#define DIRTYPE  '5'
#define FIFOTYPE '6'
#define CONTTYPE '7'

#endif
