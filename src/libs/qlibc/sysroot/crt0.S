// Точка входа _start для C-программ в CubeOS (Ring 3).
// Извлекает argc/argv со стека, вызывает main(argc, argv) и передаёт код возврата в exit().
// Редактировал: CubeDev

.global _start
.extern main
.extern exit

.section .text
_start:
    movq (%rsp), %rdi
    leaq 8(%rsp), %rsi
    andq $-16, %rsp
    call main
    movq %rax, %rdi
    call exit
1:
    jmp 1b
