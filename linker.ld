ENTRY(start)
SECTIONS {
    . = 1M;
    .multiboot ALIGN(8) : { KEEP(*(.multiboot)) }
    .boot ALIGN(4K) : { *(.boot) }
    .text ALIGN(4K) : { *(.text .text.*) }
    .rodata ALIGN(4K) : { *(.rodata .rodata.*) }
    .data ALIGN(4K) : { *(.data .data.*) }
    .bss ALIGN(4K) : { *(COMMON) *(.bss .bss.*) }
    .program_buf ALIGN(4K) : { KEEP(*(.program_buf)) }
    .kernel_stack ALIGN(4K) : { KEEP(*(.kernel_stack)) }
    . = ALIGN(4K);
    /* стек загрузчика остаётся ниже user base 0x400000 */
    . += 0x20000;
    _kernel_end = .;
    _stack_top = _kernel_end;
}
