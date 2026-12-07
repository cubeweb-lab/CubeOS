/* Заголовочный файл stdlib.h для пользовательских C-программ CubeOS */
/* Редактировал: CubeDev */
#ifndef _CUBE_STDLIB_H
#define _CUBE_STDLIB_H

#include <stddef.h>

int abs(int n);
long labs(long n);
int atoi(const char *nptr);
long atol(const char *nptr);
long strtol(const char *nptr, char **endptr, int base);

void *malloc(size_t size);
void free(void *ptr);
void *calloc(size_t nmemb, size_t size);
void *realloc(void *ptr, size_t size);

void exit(int status) __attribute__((noreturn));
void abort(void) __attribute__((noreturn));

#endif
