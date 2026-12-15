// Реализация setjmp и longjmp для x86_64 SysV ABI.
// Сохраняет callee-saved регистры (rbx, rbp, r12-r15), rsp и адрес возврата.
// Редактировал: CubeDev

.global setjmp
.global longjmp
.global __cube_pthread_trampoline

.section .text

// Точка входа нового потока (clone выставляет RIP сюда, RSP = вершина стека).
// На стеке заранее лежит пара: [rsp] = start_routine, [rsp+8] = arg.
// Редактировал: CubeDev
__cube_pthread_trampoline:
    movq (%rsp), %r11
    movq 8(%rsp), %rdi
    andq $-16, %rsp
    call *%r11
    movl %eax, %edi
    call exit
    hlt

setjmp:
    movq %rbx, 0(%rdi)
    movq %rbp, 8(%rdi)
    movq %r12, 16(%rdi)
    movq %r13, 24(%rdi)
    movq %r14, 32(%rdi)
    movq %r15, 40(%rdi)
    leaq 8(%rsp), %rax
    movq %rax, 48(%rdi)
    movq (%rsp), %rax
    movq %rax, 56(%rdi)
    xorl %eax, %eax
    ret

longjmp:
    movl %esi, %eax
    testl %eax, %eax
    jnz 1f
    movl $1, %eax
1:
    movq 0(%rdi), %rbx
    movq 8(%rdi), %rbp
    movq 16(%rdi), %r12
    movq 24(%rdi), %r13
    movq 32(%rdi), %r14
    movq 40(%rdi), %r15
    movq 48(%rdi), %rsp
    movq 56(%rdi), %rcx
    jmp *%rcx
