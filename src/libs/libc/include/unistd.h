/* Заголовочный файл unistd.h для пользовательских C-программ CubeOS */
/* Редактировал: CubeDev */
#ifndef _CUBE_UNISTD_H
#define _CUBE_UNISTD_H

#include <stddef.h>

#define STDIN_FILENO  0
#define STDOUT_FILENO 1
#define STDERR_FILENO 2

#define SEEK_SET 0
#define SEEK_CUR 1
#define SEEK_END 2

long read(int fd, void *buf, size_t count);
long write(int fd, const void *buf, size_t count);
int close(int fd);
long lseek(int fd, long offset, int whence);

char *getcwd(char *buf, size_t size);
int chdir(const char *path);
int unlink(const char *path);

int pipe(int pipefd[2]);
int dup(int oldfd);
int dup2(int oldfd, int newfd);

int getpid(void);
int getppid(void);
int fork(void);
int execv(const char *path);
int waitpid(int pid, int *status, int options);

unsigned int sleep(unsigned int seconds);
int usleep(unsigned int usec);
void _exit(int status) __attribute__((noreturn));

#endif
