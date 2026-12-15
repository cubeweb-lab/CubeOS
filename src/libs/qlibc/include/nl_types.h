/* Заголовочный файл nl_types.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_NL_TYPES_H
#define _CUBE_NL_TYPES_H

#include <stdint.h>

typedef uint32_t nl_catd;
typedef uint32_t nl_item;

#define NL_SETD 1
#define NL_CAT_LOCALE 1

nl_catd catopen(const char *name, int oflag);
char *catgets(nl_catd catalog, int set_number, int message_number, const char *message);
int catclose(nl_catd catalog);

#endif
