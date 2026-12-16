/* Заголовочный файл spawn.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_SPAWN_H
#define _CUBE_SPAWN_H

#include <sys/types.h>
#include <signal.h>

#define POSIX_SPAWN_MAX_ACTIONS 16

typedef struct {
    int type;              /* 0 = close, 1 = dup2, 2 = open */
    int fd;
    int newfd;
    char path[256];
    int oflag;
    mode_t mode;
} posix_spawn_file_action_t;

typedef struct {
    int __flags;
    sigset_t __sigmask;
    sigset_t __sigdefault;
    pid_t __pgroup;
} posix_spawnattr_t;

typedef struct {
    int __count;
    posix_spawn_file_action_t __actions[POSIX_SPAWN_MAX_ACTIONS];
} posix_spawn_file_actions_t;

#define POSIX_SPAWN_RESETIDS 0x01
#define POSIX_SPAWN_SETPGROUP 0x02
#define POSIX_SPAWN_SETSIGDEF 0x04
#define POSIX_SPAWN_SETSIGMASK 0x08

int posix_spawn(pid_t *pid, const char *path,
                const posix_spawn_file_actions_t *file_actions,
                const posix_spawnattr_t *attrp,
                char *const argv[], char *const envp[]);
int posix_spawnp(pid_t *pid, const char *file,
                 const posix_spawn_file_actions_t *file_actions,
                 const posix_spawnattr_t *attrp,
                 char *const argv[], char *const envp[]);
int posix_spawnattr_init(posix_spawnattr_t *attr);
int posix_spawnattr_destroy(posix_spawnattr_t *attr);
int posix_spawn_file_actions_init(posix_spawn_file_actions_t *file_actions);
int posix_spawn_file_actions_destroy(posix_spawn_file_actions_t *file_actions);
int posix_spawn_file_actions_addclose(posix_spawn_file_actions_t *file_actions, int fd);
int posix_spawn_file_actions_adddup2(posix_spawn_file_actions_t *file_actions, int fd, int newfd);
int posix_spawn_file_actions_addopen(posix_spawn_file_actions_t *file_actions,
                                     int fd, const char *path, int oflag, mode_t mode);

#endif
