/* Заголовочный файл wordexp.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_WORDEXP_H
#define _CUBE_WORDEXP_H

#include <stddef.h>

typedef struct {
    size_t we_wordc;
    char **we_wordv;
    size_t we_offs;
} wordexp_t;

#define WRDE_APPEND 0x01
#define WRDE_DOOFFS 0x02
#define WRDE_NOCMD  0x04
#define WRDE_REUSE  0x08
#define WRDE_SHOWERR 0x10
#define WRDE_UNDEF  0x20

#define WRDE_NOSYS   -1
#define WRDE_NOSPACE 1
#define WRDE_BADCHAR 2
#define WRDE_BADVAL  3
#define WRDE_CMDSUB  4
#define WRDE_SYNTAX  5

int wordexp(const char *words, wordexp_t *pwordexp, int flags);
void wordfree(wordexp_t *pwordexp);

#endif
