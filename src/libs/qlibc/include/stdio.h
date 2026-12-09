/* Заголовочный файл stdio.h для пользовательских C-программ CubeOS */
/* Редактировал: CubeDev */
#ifndef _CUBE_STDIO_H
#define _CUBE_STDIO_H

#include <stdarg.h>
#include <stddef.h>

#define EOF (-1)

typedef struct FILE {
    int fd;
    int error;
    int eof;
} FILE;

extern FILE *stdin;
extern FILE *stdout;
extern FILE *stderr;

int putchar(int c);
int puts(const char *s);
int getchar(void);
int fgetc(FILE *stream);
int fputc(int c, FILE *stream);
int fputs(const char *s, FILE *stream);
char *fgets(char *s, int size, FILE *stream);
long getline(char **lineptr, size_t *n, FILE *stream);
int fflush(FILE *stream);
int feof(FILE *stream);
int ferror(FILE *stream);
void clearerr(FILE *stream);
int fileno(FILE *stream);
static inline int putchar_unlocked(int c) { return putchar(c); }
static inline int fputc_unlocked(int c, FILE *s) { return fputc(c, s); }
static inline int putc_unlocked(int c, FILE *s) { return fputc(c, s); }
static inline int getchar_unlocked(void) { return getchar(); }
static inline int getc_unlocked(FILE *s) { return fgetc(s); }
static inline int fputs_unlocked(const char *str, FILE *s) { return fputs(str, s); }
static inline char *fgets_unlocked(char *str, int sz, FILE *s) { return fgets(str, sz, s); }
static inline int fflush_unlocked(FILE *s) { return fflush(s); }
static inline int feof_unlocked(FILE *s) { return feof(s); }
static inline int ferror_unlocked(FILE *s) { return ferror(s); }
static inline void clearerr_unlocked(FILE *s) { clearerr(s); }
static inline int fileno_unlocked(FILE *s) { return fileno(s); }
int vsnprintf(char *buf, size_t size, const char *fmt, va_list ap);
int snprintf(char *buf, size_t size, const char *fmt, ...);
int vsprintf(char *buf, const char *fmt, va_list ap);
int sprintf(char *buf, const char *fmt, ...);
int vasprintf(char **strp, const char *fmt, va_list ap);
int asprintf(char **strp, const char *fmt, ...);
int printf(const char *fmt, ...);
int vprintf(const char *fmt, va_list ap);
int fprintf(FILE *stream, const char *fmt, ...);
int vfprintf(FILE *stream, const char *fmt, va_list ap);
int dprintf(int fd, const char *fmt, ...);
int sscanf(const char *str, const char *fmt, ...);
void perror(const char *s);
int rename(const char *oldpath, const char *newpath);

FILE *fopen(const char *path, const char *mode);
FILE *fdopen(int fd, const char *mode);
FILE *freopen(const char *path, const char *mode, FILE *stream);
size_t fread(void *ptr, size_t size, size_t nmemb, FILE *stream);
size_t fwrite(const void *ptr, size_t size, size_t nmemb, FILE *stream);
int fseek(FILE *stream, long offset, int whence);
static inline int fseeko(FILE *stream, long offset, int whence) { return fseek(stream, offset, whence); }
long ftell(FILE *stream);
static inline long ftello(FILE *stream) { return ftell(stream); }
int fclose(FILE *stream);

#endif
