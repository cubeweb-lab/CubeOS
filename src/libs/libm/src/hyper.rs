// Гиперболические функции (sinh, cosh, tanh) для чисел f64 и f32.
// Вычисляются через экспоненту с защитой от переполнения на больших аргументах.
// Редактировал: CubeDev

use crate::basic::{copysign, fabs};
use crate::exp::exp;


/// Вычисляет гиперболический синус sinh(x) для f64
pub fn sinh(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 || x.is_infinite() {
        return x;
    }

    let abs_x = fabs(x);

    // Для больших |x| используем приближение 0.5 * exp(|x|), чтобы избежать exp(-|x|) и лишнего переполнения
    if abs_x > 22.0 {
        let half_exp = 0.5 * exp(abs_x);
        return copysign(half_exp, x);
    }

    // Для очень малых |x| предотвращаем потерю точности при вычитании близких чисел
    if abs_x < 1e-8 {
        return x;
    }

    let e_pos = exp(abs_x);
    let result = 0.5 * (e_pos - 1.0 / e_pos);
    copysign(result, x)
}


/// Вычисляет гиперболический синус sinh(x) для f32
#[inline]
pub fn sinhf(x: f32) -> f32 {
    sinh(x as f64) as f32
}


/// Вычисляет гиперболический косинус cosh(x) для f64
pub fn cosh(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }

    if x.is_infinite() {
        return f64::INFINITY;
    }

    let abs_x = fabs(x);

    if abs_x > 22.0 {
        return 0.5 * exp(abs_x);
    }

    let e_pos = exp(abs_x);
    0.5 * (e_pos + 1.0 / e_pos)
}


/// Вычисляет гиперболический косинус cosh(x) для f32
#[inline]
pub fn coshf(x: f32) -> f32 {
    cosh(x as f64) as f32
}


/// Вычисляет гиперболический тангенс tanh(x) для f64
pub fn tanh(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 {
        return x;
    }

    let abs_x = fabs(x);

    // При |x| > 22 значение tanh(x) с точностью f64 равно +-1.0
    if abs_x > 22.0 {
        return copysign(1.0, x);
    }

    if abs_x < 1e-8 {
        return x;
    }

    // tanh(x) = (e^(2x) - 1) / (e^(2x) + 1)
    let e2x = exp(2.0 * abs_x);
    let result = (e2x - 1.0) / (e2x + 1.0);
    copysign(result, x)
}


/// Вычисляет гиперболический тангенс tanh(x) для f32
#[inline]
pub fn tanhf(x: f32) -> f32 {
    tanh(x as f64) as f32
}
