/* Заголовочный файл unistd.h для пользовательских C-программ CubeOS */
/* Редактировал: CubeDev */
#ifndef _CUBE_UNISTD_H
#define _CUBE_UNISTD_H

#include <stddef.h>
#include <sys/types.h>

#define STDIN_FILENO  0
#define STDOUT_FILENO 1
#define STDERR_FILENO 2

#define SEEK_SET 0
#define SEEK_CUR 1
#define SEEK_END 2

#define F_OK 0
#define R_OK 4
#define W_OK 2
#define X_OK 1

#define _POSIX_VERSION  200809L
#define _POSIX2_VERSION 200809L
#define _XOPEN_VERSION  700

#define _SC_ARG_MAX      0
#define _SC_CHILD_MAX    1
#define _SC_CLK_TCK      2
#define _SC_NGROUPS_MAX  3
#define _SC_OPEN_MAX     4
#define _SC_STREAM_MAX   5
#define _SC_TZNAME_MAX   6
#define _SC_JOB_CONTROL  7
#define _SC_SAVED_IDS    8
#define _SC_VERSION      9
#define _SC_LINE_MAX    13
#define _SC_PAGESIZE    30
#define _SC_PAGE_SIZE   _SC_PAGESIZE
#define _SC_NPROCESSORS_CONF 83
#define _SC_NPROCESSORS_ONLN 84
#define _SC_PHYS_PAGES  85
#define _SC_AVPHYS_PAGES 86

#define _PC_LINK_MAX      0
#define _PC_MAX_CANON     1
#define _PC_MAX_INPUT     2
#define _PC_NAME_MAX      3
#define _PC_PATH_MAX      4
#define _PC_PIPE_BUF      5
#define _PC_CHOWN_RESTRICTED 6
#define _PC_NO_TRUNC      7
#define _PC_VDISABLE      8

#define _CS_PATH 0

#define F_LOCK   1
#define F_ULOCK  2
#define F_TLOCK  3
#define F_TEST   4

ssize_t read(int fd, void *buf, size_t count);
ssize_t write(int fd, const void *buf, size_t count);
ssize_t pread(int fd, void *buf, size_t count, off_t offset);
ssize_t pwrite(int fd, const void *buf, size_t count, off_t offset);
int close(int fd);
off_t lseek(int fd, off_t offset, int whence);
int fsync(int fd);
int fdatasync(int fd);
void sync(void);
int truncate(const char *path, off_t length);
int ftruncate(int fd, off_t length);
int lockf(int fd, int cmd, off_t len);
int posix_fadvise(int fd, off_t offset, off_t len, int advice);
int posix_fallocate(int fd, off_t offset, off_t len);

char *getcwd(char *buf, size_t size);
int chdir(const char *path);
int fchdir(int fd);
int chroot(const char *path);
int setuid(uid_t uid);
int seteuid(uid_t euid);
int setgid(gid_t gid);
int setegid(gid_t egid);
int setreuid(uid_t ruid, uid_t euid);
int setregid(gid_t rgid, gid_t egid);
int unlink(const char *path);

int pipe(int pipefd[2]);
int dup(int oldfd);
int dup2(int oldfd, int newfd);

pid_t getpid(void);
pid_t getppid(void);
pid_t fork(void);
static inline pid_t vfork(void) { return fork(); }
int execv(const char *path, char *const argv[]);
int execve(const char *pathname, char *const argv[], char *const envp[]);
int execvp(const char *file, char *const argv[]);
int execl(const char *path, const char *arg, ...);
int execlp(const char *file, const char *arg, ...);
int execle(const char *path, const char *arg, ...);
int tcsetpgrp(int fd, pid_t pgrp);
pid_t tcgetpgrp(int fd);
pid_t getpgrp(void);
int setpgid(pid_t pid, pid_t pgid);
int setsid(void);
pid_t waitpid(pid_t pid, int *status, int options);

unsigned int sleep(unsigned int seconds);
int usleep(useconds_t usec);
int pause(void);
void _exit(int status) __attribute__((noreturn));

extern char *optarg;
extern int optind, opterr, optopt;
int getopt(int argc, char *const argv[], const char *optstring);
int isatty(int fd);
int ttyname_r(int fd, char *buf, size_t buflen);
char *ttyname(int fd);
int chown(const char *pathname, uid_t owner, gid_t group);
int fchown(int fd, uid_t owner, gid_t group);
static inline int lchown(const char *pathname, uid_t owner, gid_t group) {
    return chown(pathname, owner, group);
}
int link(const char *oldpath, const char *newpath);
int symlink(const char *target, const char *linkpath);
ssize_t readlink(const char *pathname, char *buf, size_t bufsiz);
unsigned int alarm(unsigned int seconds);
uid_t getuid(void);
uid_t geteuid(void);
gid_t getgid(void);
gid_t getegid(void);
int getgroups(int size, gid_t list[]);
int rmdir(const char *pathname);
int access(const char *pathname, int mode);

char *getlogin(void);
int getlogin_r(char *buf, size_t bufsize);
int gethostname(char *name, size_t len);
int sethostname(const char *name, size_t len);
long getpagesize(void);
int getdtablesize(void);
long sysconf(int name);
long pathconf(const char *path, int name);
long fpathconf(int fd, int name);
size_t confstr(int name, char *buf, size_t len);
int nice(int inc);
void swab(const void *from, void *to, ssize_t n);
int brk(void *addr);
void *sbrk(intptr_t increment);

#endif
