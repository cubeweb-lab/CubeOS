// Тригонометрические и обратные тригонометрические функции для f64 и f32.
// Используют редукцию аргумента по модулю PI/2 и разложения в степенные ряды.
// Редактировал: CubeDev

use crate::basic::{fabs, floor};
use crate::consts::{FRAC_PI_2, FRAC_PI_4, PI};
use crate::exp::sqrt;

/// Части PI/2 для точной редукции аргумента по схеме Коди-Уэйта
const PIO2_1: f64 = 1.57079632673412561417e+00;
const PIO2_1T: f64 = 6.07710050650619224932e-11;
const PIO2_2: f64 = 6.07710050630396597660e-11;
const PIO2_2T: f64 = 2.02226624879595063154e-21;

/// Порог tan(PI/8) = sqrt(2) - 1 для редукции арктангенса
const TAN_PI_8: f64 = 0.41421356237309503;


/// Вспомогательное вычисление sin(r) на интервале [-PI/4, PI/4]
#[inline]
fn kernel_sin(r: f64) -> f64 {
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;

    for i in 1..=9 {
        let denom = ((2 * i) * (2 * i + 1)) as f64;
        term = -term * r2 / denom;
        sum += term;
    }

    sum
}


/// Вспомогательное вычисление cos(r) на интервале [-PI/4, PI/4]
#[inline]
fn kernel_cos(r: f64) -> f64 {
    let r2 = r * r;
    let mut term = 1.0;
    let mut sum = 1.0;

    for i in 1..=9 {
        let denom = ((2 * i - 1) * (2 * i)) as f64;
        term = -term * r2 / denom;
        sum += term;
    }

    sum
}


/// Редуцирует угол `x` к интервалу [-PI/4, PI/4] и возвращает (остаток, номер квадранта mod 4)
#[inline]
fn reduce_angle(x: f64) -> (f64, i64) {
    let n_float = floor(x / FRAC_PI_2 + 0.5);
    let n = n_float as i64;

    // Трёхуровневое вычитание n * (PI/2) для сохранения точности на больших углах
    let r = ((x - n_float * PIO2_1) - n_float * PIO2_2) - n_float * PIO2_2T;
    let _ = PIO2_1T;

    (r, n.rem_euclid(4))
}


/// Одновременное вычисление (sin(x), cos(x)) для f64
pub fn sincos(x: f64) -> (f64, f64) {
    if x.is_nan() || x.is_infinite() {
        return (f64::NAN, f64::NAN);
    }

    if x == 0.0 {
        return (x, 1.0);
    }

    let (r, quadrant) = reduce_angle(x);
    let s = kernel_sin(r);
    let c = kernel_cos(r);

    match quadrant {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}


/// Одновременное вычисление (sin(x), cos(x)) для f32
#[inline]
pub fn sincosf(x: f32) -> (f32, f32) {
    let (s, c) = sincos(x as f64);
    (s as f32, c as f32)
}


/// Вычисляет синус sin(x) для f64
#[inline]
pub fn sin(x: f64) -> f64 {
    sincos(x).0
}


/// Вычисляет синус sin(x) для f32
#[inline]
pub fn sinf(x: f32) -> f32 {
    sincos(x as f64).0 as f32
}


/// Вычисляет косинус cos(x) для f64
#[inline]
pub fn cos(x: f64) -> f64 {
    sincos(x).1
}


/// Вычисляет косинус cos(x) для f32
#[inline]
pub fn cosf(x: f32) -> f32 {
    sincos(x as f64).1 as f32
}


/// Вычисляет тангенс tan(x) для f64
#[inline]
pub fn tan(x: f64) -> f64 {
    let (s, c) = sincos(x);
    s / c
}


/// Вычисляет тангенс tan(x) для f32
#[inline]
pub fn tanf(x: f32) -> f32 {
    tan(x as f64) as f32
}


/// Вычисляет арктангенс atan(x) для f64
pub fn atan(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }

    if x.is_infinite() {
        return if x > 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 };
    }

    if x == 0.0 {
        return x;
    }

    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let mut v = fabs(x);

    // Приводим аргумент к диапазону [0, tan(PI/8)] через тождества арктангенса
    let mut base = 0.0;
    let mut invert = false;

    if v > 1.0 {
        v = 1.0 / v;
        invert = true;
    }

    if v > TAN_PI_8 {
        v = (v - 1.0) / (v + 1.0);
        base = FRAC_PI_4;
    }

    // На [-0.4142, 0.4142] ряд Тейлора сходится к полной точности f64
    let v2 = v * v;
    let mut power = v;
    let mut sum = v;

    for i in 1..=16 {
        power = -power * v2;
        sum += power / ((2 * i + 1) as f64);
    }

    let mut result = base + sum;
    if invert {
        result = FRAC_PI_2 - result;
    }

    sign * result
}


/// Вычисляет арктангенс atan(x) для f32
#[inline]
pub fn atanf(x: f32) -> f32 {
    atan(x as f64) as f32
}


/// Вычисляет арктангенс atan2(y, x) с учётом квадранта для f64
pub fn atan2(y: f64, x: f64) -> f64 {
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }

    if x > 0.0 {
        return atan(y / x);
    }

    if x < 0.0 {
        if y >= 0.0 {
            return atan(y / x) + PI;
        }
        return atan(y / x) - PI;
    }

    // Случай x == 0.0
    if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}


/// Вычисляет арктангенс atan2(y, x) для f32
#[inline]
pub fn atan2f(y: f32, x: f32) -> f32 {
    atan2(y as f64, x as f64) as f32
}


/// Вычисляет арксинус asin(x) для f64
pub fn asin(x: f64) -> f64 {
    if x.is_nan() || fabs(x) > 1.0 {
        return f64::NAN;
    }

    if x == 1.0 {
        return FRAC_PI_2;
    }

    if x == -1.0 {
        return -FRAC_PI_2;
    }

    atan2(x, sqrt(1.0 - x * x))
}


/// Вычисляет арксинус asin(x) для f32
#[inline]
pub fn asinf(x: f32) -> f32 {
    asin(x as f64) as f32
}


/// Вычисляет арккосинус acos(x) для f64
pub fn acos(x: f64) -> f64 {
    if x.is_nan() || fabs(x) > 1.0 {
        return f64::NAN;
    }

    if x == 1.0 {
        return 0.0;
    }

    if x == -1.0 {
        return PI;
    }

    atan2(sqrt(1.0 - x * x), x)
}


/// Вычисляет арккосинус acos(x) для f32
#[inline]
pub fn acosf(x: f32) -> f32 {
    acos(x as f64) as f32
}
