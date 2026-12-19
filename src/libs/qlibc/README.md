# qlibc

`qlibc` is a `#![no_std]` POSIX-oriented C library subset for
[CubeOS](https://github.com/cubeweb-lab/CubeOS), created by
[@qvkap](https://github.com/qvkap).

It is usable in two ways:

- as a Rust `rlib` (`qlibc::stdlib`, `qlibc::string`, `qlibc::stdio`,
  `qlibc::unistd`, `qlibc::time`, `qlibc::signal`, `qlibc::pthread`,
  `qlibc::net`, `qlibc::regex`, ...), and
- as a C sysroot under `include/` and `sysroot/` (headers, `crt0.S`,
  `stdio_fmt.c`, `posix_ext.c`) for freestanding Ring 3 programs.

The crate depends on [`cube_syscall`](https://crates.io/crates/cube_syscall)
for the CubeOS syscall ABI and re-exports [`cube_libm`](https://crates.io/crates/cube_libm)
under the local dependency name `libm`.

## C sysroot and `ioctl`

The C sysroot implements the terminal `ioctl` requests supported by CubeOS in
`sysroot/posix_ext.c`, with matching request constants in `include/sys/ioctl.h`:
`TCGETS`, `TCSETS`, `TCSETSW`, `TCSETSF`, `TCFLSH`, `TIOCGWINSZ`, `TIOCSWINSZ`,
`FIONREAD`, `FIONBIO`, `TIOCGPGRP`, `TIOCSPGRP`, `TIOCNOTTY`, `TIOCSCTTY`,
`TCSBRK` and `TCXONC`.

```c
#include <sys/ioctl.h>

struct winsize ws;
ioctl(0, TIOCGWINSZ, &ws);
```

## Usage

```rust
let value = qlibc::stdlib::strtol(ptr, core::ptr::null_mut(), 10);
```

With the `standalone` feature the crate provides a panic handler that exits
the process through `cube_syscall::exit(134)`.

## Status

`qlibc` is part of the CubeOS source tree. It is prepared for publication
together with `cube_syscall` and `cube_libm`; those crates must be uploaded
first because they are its dependencies.

## License

GPL-3.0. See the repository [LICENSE](https://github.com/cubeweb-lab/CubeOS/blob/main/LICENSE)
and [NOTICE](https://github.com/cubeweb-lab/CubeOS/blob/main/NOTICE) files.
