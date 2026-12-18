/* Заголовочный файл stdio.h для пользовательских C-программ CubeOS */
/* Редактировал: CubeDev */
#ifndef _CUBE_STDIO_H
#define _CUBE_STDIO_H

#include <stdarg.h>
#include <stddef.h>
#include <sys/types.h>

#define EOF (-1)
#define BUFSIZ 1024
#define FILENAME_MAX 256
#define L_tmpnam 32
#define TMP_MAX 238328

#define _IOFBF 0
#define _IOLBF 1
#define _IONBF 2

typedef struct FILE {
    int fd;
    int error;
    int eof;
    int ungetc;
    int owns_fd;
} FILE;

extern FILE *stdin;
extern FILE *stdout;
extern FILE *stderr;

int remove(const char *pathname);
int rename(const char *oldpath, const char *newpath);

FILE *fopen(const char *path, const char *mode);
FILE *fdopen(int fd, const char *mode);
FILE *freopen(const char *path, const char *mode, FILE *stream);
FILE *tmpfile(void);
char *tmpnam(char *s);
int fclose(FILE *stream);
int fflush(FILE *stream);
void setbuf(FILE *stream, char *buf);
int setvbuf(FILE *stream, char *buf, int mode, size_t size);

int fprintf(FILE *stream, const char *format, ...);
int printf(const char *format, ...);
int sprintf(char *str, const char *format, ...);
int snprintf(char *str, size_t size, const char *format, ...);
int vfprintf(FILE *stream, const char *format, va_list ap);
int vprintf(const char *format, va_list ap);
int vsprintf(char *str, const char *format, va_list ap);
int vsnprintf(char *str, size_t size, const char *format, va_list ap);
int dprintf(int fd, const char *format, ...);
int vdprintf(int fd, const char *format, va_list ap);
int asprintf(char **strp, const char *format, ...);
int vasprintf(char **strp, const char *format, va_list ap);

int fscanf(FILE *stream, const char *format, ...);
int scanf(const char *format, ...);
int sscanf(const char *str, const char *format, ...);
int vfscanf(FILE *stream, const char *format, va_list ap);
int vscanf(const char *format, va_list ap);
int vsscanf(const char *str, const char *format, va_list ap);

int fgetc(FILE *stream);
char *fgets(char *s, int size, FILE *stream);
int fputc(int c, FILE *stream);
int fputs(const char *s, FILE *stream);
int getc(FILE *stream);
int getchar(void);
int putc(int c, FILE *stream);
int putchar(int c);
int puts(const char *s);
int ungetc(int c, FILE *stream);
ssize_t getdelim(char **lineptr, size_t *n, int delim, FILE *stream);
ssize_t getline(char **lineptr, size_t *n, FILE *stream);
int getw(FILE *stream);
int putw(int w, FILE *stream);

size_t fread(void *ptr, size_t size, size_t nmemb, FILE *stream);
size_t fwrite(const void *ptr, size_t size, size_t nmemb, FILE *stream);
int fseek(FILE *stream, long offset, int whence);
int fseeko(FILE *stream, off_t offset, int whence);
long ftell(FILE *stream);
off_t ftello(FILE *stream);
void rewind(FILE *stream);
int fgetpos(FILE *stream, long *pos);
int fsetpos(FILE *stream, const long *pos);

int feof(FILE *stream);
int ferror(FILE *stream);
void clearerr(FILE *stream);
int fileno(FILE *stream);
void perror(const char *s);

FILE *popen(const char *command, const char *type);
int pclose(FILE *stream);

void flockfile(FILE *stream);
int ftrylockfile(FILE *stream);
void funlockfile(FILE *stream);

static inline int putchar_unlocked(int c) { return putchar(c); }
static inline int fputc_unlocked(int c, FILE *s) { return fputc(c, s); }
static inline int putc_unlocked(int c, FILE *s) { return putc(c, s); }
static inline int getchar_unlocked(void) { return getchar(); }
static inline int getc_unlocked(FILE *s) { return getc(s); }
static inline int fputs_unlocked(const char *str, FILE *s) { return fputs(str, s); }
static inline char *fgets_unlocked(char *str, int sz, FILE *s) { return fgets(str, sz, s); }
static inline int fflush_unlocked(FILE *s) { return fflush(s); }
static inline int feof_unlocked(FILE *s) { return feof(s); }
static inline int ferror_unlocked(FILE *s) { return ferror(s); }
static inline void clearerr_unlocked(FILE *s) { clearerr(s); }
static inline int fileno_unlocked(FILE *s) { return fileno(s); }

#endif
