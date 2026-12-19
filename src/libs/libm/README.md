# cube_libm

`cube_libm` is the `#![no_std]` mathematical library used by
[CubeOS](https://github.com/cubeweb-lab/CubeOS). It provides basic operations,
roots, exponentials, logarithms, trigonometry and hyperbolic functions for
`f32` and `f64`.

It is consumed under the dependency name `libm` inside CubeOS:

```toml
[dependencies]
libm = { package = "cube_libm", version = "0.1.0" }
```

```rust
let value = libm::sqrt(2.0);
```

## License

GPL-3.0. See the repository [LICENSE](https://github.com/cubeweb-lab/CubeOS/blob/main/LICENSE)
and [NOTICE](https://github.com/cubeweb-lab/CubeOS/blob/main/NOTICE) files.
