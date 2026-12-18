# cube_syscall

`cube_syscall` is the `#![no_std]` user-space syscall ABI crate for
[CubeOS](https://github.com/cubeweb-lab/CubeOS).

It provides:

- syscall numbers in `cube_syscall::consts` (`SYS_READ`, `SYS_WRITE`, ...);
- raw `syscall0` through `syscall6` helpers in `cube_syscall::syscall`;
- typed wrappers such as `read`, `write`, `open`, `close`, `mmap`, `pipe`,
  `fork`, `execve`, `waitpid` and the driver/framebuffer calls;
- `cube_syscall::fb` with the `FbInfo`/`Framebuffer` helper types for the
  linear framebuffer syscalls;
- `cube_syscall::net` with the shared network ring-buffer layout.

## Usage

```rust
use cube_syscall as sys;

let n = sys::write(sys::STDOUT, b"hello from CubeOS\n");
```

The crate targets the CubeOS x86_64 syscall ABI and does not depend on `std`.

## License

GPL-3.0. See the repository [LICENSE](https://github.com/cubeweb-lab/CubeOS/blob/main/LICENSE)
and [NOTICE](https://github.com/cubeweb-lab/CubeOS/blob/main/NOTICE) files.
