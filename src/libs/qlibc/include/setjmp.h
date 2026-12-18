/* Заголовочный файл setjmp.h для CubeOS libc (x86_64) */
/* Редактировал: CubeDev */
#ifndef _CUBE_SETJMP_H
#define _CUBE_SETJMP_H

#include <stdint.h>

typedef uint64_t jmp_buf[8];
typedef uint64_t sigjmp_buf[9];

int setjmp(jmp_buf env);
void longjmp(jmp_buf env, int val) __attribute__((noreturn));
#define sigsetjmp(env, savesigs) setjmp(env)
#define siglongjmp(env, val) longjmp(env, val)

#endif
