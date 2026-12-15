/* Заголовочный файл langinfo.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_LANGINFO_H
#define _CUBE_LANGINFO_H

#include <nl_types.h>

#define CODESET     0
#define D_T_FMT     1
#define D_FMT       2
#define T_FMT       3
#define T_FMT_AMPM  4
#define AM_STR      5
#define PM_STR      6
#define DAY_1       7
#define DAY_7      13
#define ABDAY_1    14
#define ABDAY_7    20
#define MON_1      21
#define MON_12     32
#define ABMON_1    33
#define ABMON_12   44
#define RADIXCHAR  50
#define THOUSEP    51
#define YESEXPR    52
#define NOEXPR     53
#define CRNCYSTR   54

char *nl_langinfo(nl_item item);

#endif
