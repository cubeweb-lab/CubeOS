/* Заголовочный файл semaphore.h для CubeOS libc */
/* Редактировал: CubeDev */
#ifndef _CUBE_SEMAPHORE_H
#define _CUBE_SEMAPHORE_H

#include <stdint.h>
#include <time.h>

typedef struct {
    volatile uint32_t __value;
} sem_t;

#define SEM_FAILED ((sem_t *)0)

int sem_init(sem_t *sem, int pshared, unsigned int value);
int sem_destroy(sem_t *sem);
int sem_wait(sem_t *sem);
int sem_trywait(sem_t *sem);
int sem_timedwait(sem_t *sem, const struct timespec *abs_timeout);
int sem_post(sem_t *sem);
int sem_getvalue(sem_t *sem, int *sval);
sem_t *sem_open(const char *name, int oflag, ...);
int sem_close(sem_t *sem);
int sem_unlink(const char *name);

#endif
