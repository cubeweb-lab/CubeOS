/* Заголовочный файл sys/wait.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_SYS_WAIT_H
#define _CUBE_SYS_WAIT_H

#include <sys/types.h>

#define WNOHANG   1
#define WUNTRACED 2
#define WSTOPPED  WUNTRACED
#define WCONTINUED 8
#define WEXITED    4
#define WNOWAIT    0x01000000

#define WIFEXITED(status)   (((status) & 0x7f) == 0)
#define WEXITSTATUS(status) (((status) & 0xff00) >> 8)
#define WIFSIGNALED(status) (((signed char)(((status) & 0x7f) + 1) >> 1) > 0)
#define WTERMSIG(status)    ((status) & 0x7f)
#define WIFSTOPPED(status)  (((status) & 0xff) == 0x7f)
#define WSTOPSIG(status)    WEXITSTATUS(status)
#define WIFCONTINUED(status) ((status) == 0xffff)
#define WCOREDUMP(status)   ((status) & 0x80)

typedef enum {
    P_ALL  = 0,
    P_PID  = 1,
    P_PGID = 2
} idtype_t;

typedef struct {
    int   si_signo;
    int   si_code;
    int   si_status;
    pid_t si_pid;
    uid_t si_uid;
} siginfo_t;

pid_t wait(int *wstatus);
pid_t waitpid(pid_t pid, int *wstatus, int options);
int waitid(idtype_t idtype, id_t id, siginfo_t *infop, int options);

#endif
