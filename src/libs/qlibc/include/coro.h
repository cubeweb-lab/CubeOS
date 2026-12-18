/* заголовок для кооперативных корутин */
/* Редактировал: CubeDev */
#ifndef _CUBE_CORO_H
#define _CUBE_CORO_H

#include <stddef.h>

typedef struct coro coro_t;
typedef void (*coro_entry_t)(void *arg);

#define CORO_STACK_SIZE 65536
#define CORO_STATUS_NEW       0
#define CORO_STATUS_RUNNING   1
#define CORO_STATUS_SUSPENDED 2
#define CORO_STATUS_FINISHED  3

coro_t *coro_create(coro_entry_t entry, void *arg, size_t stack_size);
int coro_resume(coro_t *co);
void coro_yield(void);
void coro_destroy(coro_t *co);
unsigned int coro_status(const coro_t *co);

#endif
