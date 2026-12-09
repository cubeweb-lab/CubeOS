// Базовые операции с числами с плавающей точкой на уровне битов IEEE-754.
// Включает модуль, знак, округление (floor, ceil, trunc, round), остаток и min/max.
// Редактировал: CubeDev

/// Порог, начиная с которого f64 не имеет дробной части (2^52)
const TWO_POW_52: f64 = 4503599627370496.0;

/// Порог, начиная с которого f32 не имеет дробной части (2^23)
const TWO_POW_23: f32 = 8388608.0;


/// Возвращает абсолютное значение числа f64 (сбрасывает знаковый бит)
#[inline]
pub fn fabs(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7FFF_FFFF_FFFF_FFFF)
}


/// Возвращает абсолютное значение числа f32 (сбрасывает знаковый бит)
#[inline]
pub fn fabsf(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7FFF_FFFF)
}


/// Возвращает число `x` со знаком числа `y` (f64)
#[inline]
pub fn copysign(x: f64, y: f64) -> f64 {
    let mag_bits = x.to_bits() & 0x7FFF_FFFF_FFFF_FFFF;
    let sign_bit = y.to_bits() & 0x8000_0000_0000_0000;
    f64::from_bits(mag_bits | sign_bit)
}


/// Возвращает число `x` со знаком числа `y` (f32)
#[inline]
pub fn copysignf(x: f32, y: f32) -> f32 {
    let mag_bits = x.to_bits() & 0x7FFF_FFFF;
    let sign_bit = y.to_bits() & 0x8000_0000;
    f32::from_bits(mag_bits | sign_bit)
}


/// Отбрасывает дробную часть числа f64 (округление к нулю)
#[inline]
pub fn trunc(x: f64) -> f64 {
    let bits = x.to_bits();
    let exponent = ((bits >> 52) & 0x7FF) as i32 - 1023;

    // Если |x| < 1.0, результат равен 0 с сохранением знака
    if exponent < 0 {
        return f64::from_bits(bits & 0x8000_0000_0000_0000);
    }

    // Если |x| >= 2^52 или NaN/Inf, дробной части нет
    if exponent >= 52 {
        return x;
    }

    // Маска для обнуления битов мантиссы, относящихся к дробной части
    let frac_mask = (1u64 << (52 - exponent)) - 1;
    f64::from_bits(bits & !frac_mask)
}


/// Отбрасывает дробную часть числа f32 (округление к нулю)
#[inline]
pub fn truncf(x: f32) -> f32 {
    let bits = x.to_bits();
    let exponent = ((bits >> 23) & 0xFF) as i32 - 127;

    if exponent < 0 {
        return f32::from_bits(bits & 0x8000_0000);
    }

    if exponent >= 23 {
        return x;
    }

    let frac_mask = (1u32 << (23 - exponent)) - 1;
    f32::from_bits(bits & !frac_mask)
}


/// Округление вниз до ближайшего целого (к -inf) для f64
#[inline]
pub fn floor(x: f64) -> f64 {
    if x.is_nan() || x.is_infinite() || fabs(x) >= TWO_POW_52 {
        return x;
    }

    let truncated = trunc(x);

    // Для отрицательных чисел с ненулевой дробной частью уменьшаем на 1
    if x < 0.0 && truncated != x {
        truncated - 1.0
    } else {
        truncated
    }
}


/// Округление вниз до ближайшего целого (к -inf) для f32
#[inline]
pub fn floorf(x: f32) -> f32 {
    if x.is_nan() || x.is_infinite() || fabsf(x) >= TWO_POW_23 {
        return x;
    }

    let truncated = truncf(x);

    if x < 0.0 && truncated != x {
        truncated - 1.0
    } else {
        truncated
    }
}


/// Округление вверх до ближайшего целого (к +inf) для f64
#[inline]
pub fn ceil(x: f64) -> f64 {
    if x.is_nan() || x.is_infinite() || fabs(x) >= TWO_POW_52 {
        return x;
    }

    let truncated = trunc(x);

    // Для положительных чисел с ненулевой дробной частью увеличиваем на 1
    if x > 0.0 && truncated != x {
        truncated + 1.0
    } else {
        truncated
    }
}


/// Округление вверх до ближайшего целого (к +inf) для f32
#[inline]
pub fn ceilf(x: f32) -> f32 {
    if x.is_nan() || x.is_infinite() || fabsf(x) >= TWO_POW_23 {
        return x;
    }

    let truncated = truncf(x);

    if x > 0.0 && truncated != x {
        truncated + 1.0
    } else {
        truncated
    }
}


/// Округление к ближайшему целому (половина округляется от нуля) для f64
#[inline]
pub fn round(x: f64) -> f64 {
    if x.is_nan() || x.is_infinite() || fabs(x) >= TWO_POW_52 {
        return x;
    }

    // Сдвигаем на 0.5 в сторону знака и отбрасываем дробную часть
    let abs_x = fabs(x);
    let rounded_abs = floor(abs_x + 0.5);
    copysign(rounded_abs, x)
}


/// Округление к ближайшему целому (половина округляется от нуля) для f32
#[inline]
pub fn roundf(x: f32) -> f32 {
    if x.is_nan() || x.is_infinite() || fabsf(x) >= TWO_POW_23 {
        return x;
    }

    let abs_x = fabsf(x);
    let rounded_abs = floorf(abs_x + 0.5);
    copysignf(rounded_abs, x)
}


/// Вычисляет остаток от деления `x` на `y` (с сохранением знака `x`) для f64
pub fn fmod(x: f64, y: f64) -> f64 {
    if x.is_nan() || y.is_nan() || x.is_infinite() || y == 0.0 {
        return f64::NAN;
    }

    if y.is_infinite() || x == 0.0 {
        return x;
    }

    // Поразрядное деление в столбик над экспонентами и мантиссами для точности без переполнения
    let mut abs_x = fabs(x);
    let abs_y = fabs(y);

    if abs_x < abs_y {
        return x;
    }

    let mut ux = abs_x.to_bits();
    let uy = abs_y.to_bits();
    let mut ex = ((ux >> 52) & 0x7FF) as i32;
    let mut ey = ((uy >> 52) & 0x7FF) as i32;

    // Нормализация субнормальных чисел
    let mut ix = if ex == 0 {
        let mut m = ux << 12;
        let mut shift = 0;
        while (m & (1u64 << 63)) == 0 {
            m <<= 1;
            shift += 1;
        }
        ex = -1023 - shift;
        (m >> 11) | (1u64 << 52)
    } else {
        ex -= 1023;
        (ux & 0x000F_FFFF_FFFF_FFFF) | (1u64 << 52)
    };

    let iy = if ey == 0 {
        let mut m = uy << 12;
        let mut shift = 0;
        while (m & (1u64 << 63)) == 0 {
            m <<= 1;
            shift += 1;
        }
        ey = -1023 - shift;
        (m >> 11) | (1u64 << 52)
    } else {
        ey -= 1023;
        (uy & 0x000F_FFFF_FFFF_FFFF) | (1u64 << 52)
    };

    // Пошагово вычитаем сдвинутый делитель
    while ex > ey {
        if ix >= iy {
            ix -= iy;
        }
        ix <<= 1;
        ex -= 1;
    }

    if ix >= iy {
        ix -= iy;
    }

    if ix == 0 {
        return copysign(0.0, x);
    }

    // Приводим мантиссу обратно к нормальному виду
    while (ix & (1u64 << 52)) == 0 {
        ix <<= 1;
        ex -= 1;
    }

    let biased_exp = ex + 1023;

    if biased_exp > 0 {
        ux = ((biased_exp as u64) << 52) | (ix & 0x000F_FFFF_FFFF_FFFF);
        abs_x = f64::from_bits(ux);
    } else {
        let shift = 1 - biased_exp;
        ux = ix >> shift;
        abs_x = f64::from_bits(ux);
    }

    copysign(abs_x, x)
}


/// Вычисляет остаток от деления `x` на `y` (с сохранением знака `x`) для f32
#[inline]
pub fn fmodf(x: f32, y: f32) -> f32 {
    fmod(x as f64, y as f64) as f32
}


/// Возвращает меньшее из двух чисел f64 (корректно обрабатывая NaN)
#[inline]
pub fn fmin(x: f64, y: f64) -> f64 {
    if x.is_nan() {
        return y;
    }

    if y.is_nan() {
        return x;
    }

    if x < y { x } else { y }
}


/// Возвращает большее из двух чисел f64 (корректно обрабатывая NaN)
#[inline]
pub fn fmax(x: f64, y: f64) -> f64 {
    if x.is_nan() {
        return y;
    }

    if y.is_nan() {
        return x;
    }

    if x > y { x } else { y }
}


/// Возвращает меньшее из двух чисел f32 (корректно обрабатывая NaN)
#[inline]
pub fn fminf(x: f32, y: f32) -> f32 {
    if x.is_nan() {
        return y;
    }

    if y.is_nan() {
        return x;
    }

    if x < y { x } else { y }
}


/// Возвращает большее из двух чисел f32 (корректно обрабатывая NaN)
#[inline]
pub fn fmaxf(x: f32, y: f32) -> f32 {
    if x.is_nan() {
        return y;
    }

    if y.is_nan() {
        return x;
    }

    if x > y { x } else { y }
}
