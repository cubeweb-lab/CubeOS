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
int fchdir(int fd);
int chroot(const char *path);
int setuid(unsigned int uid);
int seteuid(unsigned int euid);
int setgid(unsigned int gid);
int setegid(unsigned int egid);
int unlink(const char *path);

int pipe(int pipefd[2]);
int dup(int oldfd);
int dup2(int oldfd, int newfd);

int getpid(void);
int getppid(void);
int fork(void);
static inline int vfork(void) { return fork(); }
int execv(const char *path, char *const argv[]);
int execve(const char *pathname, char *const argv[], char *const envp[]);
int execvp(const char *file, char *const argv[]);
int tcsetpgrp(int fd, int pgrp);
int tcgetpgrp(int fd);
int getpgrp(void);
int setpgid(int pid, int pgid);
int setsid(void);
int waitpid(int pid, int *status, int options);

unsigned int sleep(unsigned int seconds);
int usleep(unsigned int usec);
void _exit(int status) __attribute__((noreturn));

extern char *optarg;
extern int optind, opterr, optopt;
int getopt(int argc, char *const argv[], const char *optstring);
int isatty(int fd);
int ttyname_r(int fd, char *buf, size_t buflen);
int chown(const char *pathname, unsigned int owner, unsigned int group);
static inline int lchown(const char *pathname, unsigned int owner, unsigned int group) {
    return chown(pathname, owner, group);
}
int link(const char *oldpath, const char *newpath);
int symlink(const char *target, const char *linkpath);
long readlink(const char *pathname, char *buf, size_t bufsiz);
unsigned int alarm(unsigned int seconds);
unsigned int getuid(void);
unsigned int geteuid(void);
unsigned int getgid(void);
unsigned int getegid(void);
int getgroups(int size, unsigned int list[]);
int rmdir(const char *pathname);
int access(const char *pathname, int mode);
#define F_OK 0
#define R_OK 4
#define W_OK 2
#define X_OK 1

#define _SC_CLK_TCK  2
#define _SC_PAGESIZE 30
long sysconf(int name);

#endif
