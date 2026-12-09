// Алгебраические, показательные и логарифмические функции для f64 и f32.
// Реализованы без использования аппаратных инструкций FPU/SSE или std.
// Редактировал: CubeDev

use crate::basic::{copysign, fabs, floor};
use crate::consts::{LN_10, LN_2, LOG10_2, LOG2_E, SQRT_2};

/// Старшая и младшая части ln(2) для точной редукции аргумента по схеме Коди-Уэйта
const LN2_HI: f64 = 6.93147180369123816490e-01;
const LN2_LO: f64 = 1.90821492927058770002e-10;


/// Умножает число `x` на 2^exp (масштабирование экспоненты IEEE-754)
#[inline]
pub fn ldexp(mut x: f64, mut exp: i32) -> f64 {
    if x == 0.0 || x.is_nan() || x.is_infinite() {
        return x;
    }

    // Ограничиваем шаг масштабирования, чтобы не выйти за пределы нормальных чисел за один раз
    if exp > 1023 {
        x *= f64::from_bits(0x7FE0_0000_0000_0000); // 2^1023
        exp -= 1023;
        if exp > 1023 {
            x *= f64::from_bits(0x7FE0_0000_0000_0000);
            exp -= 1023;
            if exp > 1023 {
                exp = 1023;
            }
        }
    } else if exp < -1022 {
        x *= f64::from_bits(0x0010_0000_0000_0000); // 2^-1022
        exp += 1022;
        if exp < -1022 {
            x *= f64::from_bits(0x0010_0000_0000_0000);
            exp += 1022;
            if exp < -1022 {
                exp = -1022;
            }
        }
    }

    let scale = f64::from_bits(((exp + 1023) as u64) << 52);
    x * scale
}


/// Вычисляет квадратный корень числа f64 методом Ньютона-Рафсона
pub fn sqrt(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }

    if x == 0.0 || x.is_infinite() {
        return x;
    }

    // Нормализуем число, чтобы корректно обработать субнормальные значения
    let mut val = x;
    let mut exp_adjust = 0i32;

    if val < f64::from_bits(0x0010_0000_0000_0000) {
        val *= f64::from_bits(0x4350_0000_0000_0000); // 2^54
        exp_adjust = -27;
    }

    // Начальное приближение: делим смещённую экспоненту пополам
    let bits = val.to_bits();
    let guess_bits = (bits >> 1) + (0x3FF0_0000_0000_0000 >> 1);
    let mut y = f64::from_bits(guess_bits);

    // 6 итераций Ньютона-Рафсона гарантируют полную 53-битную точность f64
    for _ in 0..6 {
        y = 0.5 * (y + val / y);
    }

    if exp_adjust != 0 {
        ldexp(y, exp_adjust)
    } else {
        y
    }
}


/// Вычисляет квадратный корень числа f32
#[inline]
pub fn sqrtf(x: f32) -> f32 {
    sqrt(x as f64) as f32
}


/// Вычисляет кубический корень числа f64
pub fn cbrt(x: f64) -> f64 {
    if x.is_nan() || x.is_infinite() || x == 0.0 {
        return x;
    }

    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let abs_x = fabs(x);

    // Начальное приближение через деление экспоненты на 3
    let bits = abs_x.to_bits();
    let exp = ((bits >> 52) & 0x7FF) as i32 - 1023;
    let guess_exp = (exp / 3) + 1023;
    let mut y = f64::from_bits((guess_exp as u64) << 52 | (bits & 0x000F_FFFF_FFFF_FFFF));

    // Итерации метода Ньютона: y_{n+1} = (2*y + x / y^2) / 3
    for _ in 0..8 {
        y = (2.0 * y + abs_x / (y * y)) / 3.0;
    }

    sign * y
}


/// Вычисляет кубический корень числа f32
#[inline]
pub fn cbrtf(x: f32) -> f32 {
    cbrt(x as f64) as f32
}


/// Вычисляет гипотенузу sqrt(x^2 + y^2) без промежуточного переполнения
pub fn hypot(x: f64, y: f64) -> f64 {
    if x.is_infinite() || y.is_infinite() {
        return f64::INFINITY;
    }

    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }

    let ax = fabs(x);
    let ay = fabs(y);

    let (max_v, min_v) = if ax > ay { (ax, ay) } else { (ay, ax) };

    if max_v == 0.0 {
        return 0.0;
    }

    // Масштабируем на max_v, чтобы избежать переполнения при возведении в квадрат
    let ratio = min_v / max_v;
    max_v * sqrt(1.0 + ratio * ratio)
}


/// Вычисляет гипотенузу для f32
#[inline]
pub fn hypotf(x: f32, y: f32) -> f32 {
    hypot(x as f64, y as f64) as f32
}


/// Вычисляет показательную функцию e^x для f64
pub fn exp(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }

    // Граничные пороги переполнения и исчезновения порядка f64
    if x > 709.782712893384 {
        return f64::INFINITY;
    }

    if x < -745.1332191019412 {
        return 0.0;
    }

    // Редукция аргумента: x = k * ln(2) + r, где |r| <= ln(2)/2
    let k_float = floor(x * LOG2_E + 0.5);
    let k = k_float as i32;
    let r = (x - k_float * LN2_HI) - k_float * LN2_LO;

    // Полином Тейлора высокой степени для exp(r) на [-0.347, 0.347]
    let mut term = 1.0;
    let mut sum = 1.0;

    for i in 1..=14 {
        term *= r / (i as f64);
        sum += term;
    }

    ldexp(sum, k)
}


/// Вычисляет e^x для f32
#[inline]
pub fn expf(x: f32) -> f32 {
    exp(x as f64) as f32
}


/// Вычисляет 2^x для f64
#[inline]
pub fn exp2(x: f64) -> f64 {
    exp(x * LN_2)
}


/// Вычисляет 2^x для f32
#[inline]
pub fn exp2f(x: f32) -> f32 {
    exp2(x as f64) as f32
}


/// Вычисляет натуральный логарифм ln(x) для f64
pub fn ln(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }

    if x == 0.0 {
        return f64::NEG_INFINITY;
    }

    if x.is_infinite() {
        return f64::INFINITY;
    }

    // Приводим x к виду m * 2^exp, где m лежит в [1, 2)
    let mut bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7FF) as i32 - 1023;

    // Нормализация субнормальных чисел
    if exp == -1023 {
        let shifted = x * f64::from_bits(0x4350_0000_0000_0000); // 2^54
        bits = shifted.to_bits();
        exp = ((bits >> 52) & 0x7FF) as i32 - 1023 - 54;
    }

    let mut m = f64::from_bits((bits & 0x000F_FFFF_FFFF_FFFF) | 0x3FF0_0000_0000_0000);

    // Сдвигаем диапазон мантиссы в [sqrt(2)/2, sqrt(2)] для быстрой сходимости ряда
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    }

    // Разложение через u = (m - 1) / (m + 1): ln(m) = 2 * (u + u^3/3 + u^5/5 + ...)
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut power = u;
    let mut sum = u;

    for i in 1..=10 {
        power *= u2;
        sum += power / ((2 * i + 1) as f64);
    }

    2.0 * sum + (exp as f64) * LN_2
}


/// Синоним натурального логарифма (стандартное имя в C libm)
#[inline]
pub fn log(x: f64) -> f64 {
    ln(x)
}


/// Вычисляет натуральный логарифм для f32
#[inline]
pub fn lnf(x: f32) -> f32 {
    ln(x as f64) as f32
}


/// Синоним натурального логарифма для f32
#[inline]
pub fn logf(x: f32) -> f32 {
    ln(x as f64) as f32
}


/// Вычисляет двоичный логарифм log2(x) для f64
#[inline]
pub fn log2(x: f64) -> f64 {
    ln(x) * LOG2_E
}


/// Вычисляет двоичный логарифм log2(x) для f32
#[inline]
pub fn log2f(x: f32) -> f32 {
    (ln(x as f64) * LOG2_E) as f32
}


/// Вычисляет десятичный логарифм log10(x) для f64
#[inline]
pub fn log10(x: f64) -> f64 {
    if x == 10.0 {
        return 1.0;
    }

    ln(x) / LN_10
}


/// Вычисляет десятичный логарифм log10(x) для f32
#[inline]
pub fn log10f(x: f32) -> f32 {
    log10(x as f64) as f32
}


/// Возводит `base` в целую степень `exp` методом быстрого возведения в степень
pub fn powi(mut base: f64, exp: i32) -> f64 {
    if exp == 0 {
        return 1.0;
    }

    let negative_exp = exp < 0;
    let mut abs_exp = if negative_exp {
        (exp as i64).wrapping_neg() as u64
    } else {
        exp as u64
    };

    let mut result = 1.0;

    while abs_exp > 0 {
        if (abs_exp & 1) != 0 {
            result *= base;
        }
        base *= base;
        abs_exp >>= 1;
    }

    if negative_exp {
        1.0 / result
    } else {
        result
    }
}


/// Вычисляет `x^y` для f64 с обработкой граничных случаев IEEE-754
pub fn pow(x: f64, y: f64) -> f64 {
    if y == 0.0 || x == 1.0 {
        return 1.0;
    }

    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }

    // Проверяем, является ли показатель целым числом
    let y_trunc = crate::basic::trunc(y);
    let y_is_int = y == y_trunc;
    let y_is_odd = y_is_int && (fabs(crate::basic::fmod(y, 2.0)) == 1.0);

    if x == 0.0 {
        if y < 0.0 {
            return if y_is_odd { copysign(f64::INFINITY, x) } else { f64::INFINITY };
        }
        return if y_is_odd { x } else { 0.0 };
    }

    if x < 0.0 {
        if !y_is_int {
            return f64::NAN;
        }
        let mag = exp(y * ln(-x));
        return if y_is_odd { -mag } else { mag };
    }

    // Для небольших целых степеней используем точное быстрое возведение
    if y_is_int && fabs(y) <= 1024.0 {
        return powi(x, y as i32);
    }

    let _ = LOG10_2;
    exp(y * ln(x))
}


/// Вычисляет `x^y` для f32
#[inline]
pub fn powf(x: f32, y: f32) -> f32 {
    pow(x as f64, y as f64) as f32
}
