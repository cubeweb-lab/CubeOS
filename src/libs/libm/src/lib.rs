// Математическая библиотека libm для CubeOS (#![no_std]).
// Предоставляет базовые операции, корни, экспоненты, логарифмы, тригонометрию и гиперболические функции.
// Редактировал: CubeDev

#![no_std]

pub mod basic;
pub mod consts;
pub mod exp;
pub mod hyper;
pub mod trig;

pub use basic::{
    ceil, ceilf, copysign, copysignf, fabs, fabsf, floor, floorf, fmax, fmaxf, fmin, fminf, fmod,
    fmodf, round, roundf, trunc, truncf,
};

pub use exp::{
    cbrt, cbrtf, exp, exp2, exp2f, expf, hypot, hypotf, ldexp, ln, lnf, log, log10, log10f,
    log2, log2f, logf, pow, powf, powi, sqrt, sqrtf,
};

pub use hyper::{cosh, coshf, sinh, sinhf, tanh, tanhf};

pub use trig::{
    acos, acosf, asin, asinf, atan, atan2, atan2f, atanf, cos, cosf, sin, sincos, sincosf, sinf,
    tan, tanf,
};
