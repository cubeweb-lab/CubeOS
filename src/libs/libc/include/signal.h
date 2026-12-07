/* Заголовочный файл signal.h для пользовательских C-программ CubeOS */
/* Редактировал: CubeDev */
#ifndef _CUBE_SIGNAL_H
#define _CUBE_SIGNAL_H

#include <stdint.h>

#define SIGHUP  1
#define SIGINT  2
#define SIGQUIT 3
#define SIGILL  4
#define SIGABRT 6
#define SIGKILL 9
#define SIGSEGV 11
#define SIGPIPE 13
#define SIGTERM 15
#define SIGCHLD 17
#define SIGSTOP 19

#define SIG_BLOCK   0
#define SIG_UNBLOCK 1
#define SIG_SETMASK 2

int kill(int pid, int sig);
long signal(int sig, uintptr_t handler);
int sigprocmask(int how, const uint64_t *set, uint64_t *oldset);

#endif
