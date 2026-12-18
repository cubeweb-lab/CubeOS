// Хост-тесты для математической библиотеки libm.
// Сравнивают результаты с эталонными функциями std и проверяют граничные случаи IEEE-754.
// Редактировал: CubeDev

use libm::consts::PI;


/// Проверяет близость двух f64 с учётом относительной и абсолютной погрешности
fn assert_close_f64(actual: f64, expected: f64, tol: f64, label: &str) {
    let diff = (actual - expected).abs();
    let scale = expected.abs().max(1.0);
    assert!(
        diff <= tol * scale,
        "{label}: actual={actual}, expected={expected}, diff={diff}"
    );
}


/// Проверяет близость двух f32 с учётом относительной и абсолютной погрешности
fn assert_close_f32(actual: f32, expected: f32, tol: f32, label: &str) {
    let diff = (actual - expected).abs();
    let scale = expected.abs().max(1.0);
    assert!(
        diff <= tol * scale,
        "{label}: actual={actual}, expected={expected}, diff={diff}"
    );
}


#[test]
fn test_basic_sign_and_abs() {
    assert_eq!(libm::fabs(-42.5), 42.5);
    assert_eq!(libm::fabs(42.5), 42.5);
    assert_eq!(libm::fabs(-0.0).to_bits(), 0.0f64.to_bits());
    assert!(libm::fabs(f64::NAN).is_nan());

    assert_eq!(libm::fabsf(-3.25), 3.25);
    assert_eq!(libm::copysign(5.0, -1.0), -5.0);
    assert_eq!(libm::copysign(-5.0, 2.0), 5.0);
    assert_eq!(libm::copysign(0.0, -1.0).to_bits(), (-0.0f64).to_bits());
    assert_eq!(libm::copysignf(5.0, -1.0), -5.0);
}


#[test]
fn test_rounding() {
    let samples = [-3.9, -3.5, -3.1, -0.5, -0.0, 0.0, 0.4, 0.5, 2.5, 2.9, 1e16];
    for &x in &samples {
        assert_eq!(libm::floor(x), x.floor(), "floor({x})");
        assert_eq!(libm::ceil(x), x.ceil(), "ceil({x})");
        assert_eq!(libm::trunc(x), x.trunc(), "trunc({x})");
        assert_eq!(libm::round(x), x.round(), "round({x})");
    }

    assert!(libm::floor(f64::NAN).is_nan());
    assert_eq!(libm::ceil(f64::INFINITY), f64::INFINITY);

    let samples_f32 = [-3.5f32, -0.25, 0.0, 0.5, 2.75];
    for &x in &samples_f32 {
        assert_eq!(libm::floorf(x), x.floor(), "floorf({x})");
        assert_eq!(libm::ceilf(x), x.ceil(), "ceilf({x})");
        assert_eq!(libm::truncf(x), x.trunc(), "truncf({x})");
        assert_eq!(libm::roundf(x), x.round(), "roundf({x})");
    }
}


#[test]
fn test_fmod_and_minmax() {
    assert_close_f64(libm::fmod(5.3, 2.0), 5.3 % 2.0, 1e-15, "fmod(5.3, 2.0)");
    assert_close_f64(libm::fmod(-5.3, 2.0), -5.3 % 2.0, 1e-15, "fmod(-5.3, 2.0)");
    assert_close_f64(libm::fmod(5.3, -2.0), 5.3 % -2.0, 1e-15, "fmod(5.3, -2.0)");
    assert!(libm::fmod(1.0, 0.0).is_nan());
    assert!(libm::fmod(f64::INFINITY, 1.0).is_nan());
    assert_close_f32(libm::fmodf(7.5, 2.25), 7.5 % 2.25, 1e-6, "fmodf");

    assert_eq!(libm::fmin(f64::NAN, 3.0), 3.0);
    assert_eq!(libm::fmin(3.0, f64::NAN), 3.0);
    assert_eq!(libm::fmax(f64::NAN, 3.0), 3.0);
    assert_eq!(libm::fmax(2.0, 5.0), 5.0);
    assert_eq!(libm::fminf(2.0, 5.0), 2.0);
    assert_eq!(libm::fmaxf(2.0, 5.0), 5.0);
}


#[test]
fn test_sqrt_cbrt_hypot() {
    let vals = [0.0, 1e-300, 1e-10, 0.25, 2.0, 3.0, 12345.6789, 1e200];
    for &x in &vals {
        assert_close_f64(libm::sqrt(x), x.sqrt(), 1e-14, "sqrt");
    }

    assert_eq!(libm::sqrt(-0.0).to_bits(), (-0.0f64).to_bits());
    assert!(libm::sqrt(-1.0).is_nan());
    assert_eq!(libm::sqrt(f64::INFINITY), f64::INFINITY);
    assert_close_f32(libm::sqrtf(2.0), 2.0f32.sqrt(), 1e-6, "sqrtf");

    for &x in &[-27.0, -8.0, -0.125, 0.0, 8.0, 27.0, 100.0] {
        assert_close_f64(libm::cbrt(x), x.cbrt(), 1e-13, "cbrt");
    }

    assert_close_f64(libm::hypot(3.0, 4.0), 5.0, 1e-15, "hypot(3,4)");
    assert_close_f64(libm::hypot(1e200, 1e200), (1e200f64).hypot(1e200), 1e-14, "hypot overflow");
    assert_close_f32(libm::hypotf(3.0, 4.0), 5.0, 1e-6, "hypotf");
}


#[test]
fn test_exp_and_logs() {
    for &x in &[-10.0, -1.0, -0.5, 0.0, 0.5, 1.0, 5.0, 20.0] {
        assert_close_f64(libm::exp(x), x.exp(), 1e-13, "exp");
        assert_close_f64(libm::exp2(x), x.exp2(), 1e-13, "exp2");
    }

    assert_eq!(libm::exp(1000.0), f64::INFINITY);
    assert_eq!(libm::exp(-1000.0), 0.0);
    assert_close_f32(libm::expf(1.5), 1.5f32.exp(), 1e-6, "expf");

    for &x in &[1e-10, 0.1, 0.5, 1.0, 2.0, 10.0, 1000.0, 1e10] {
        assert_close_f64(libm::ln(x), x.ln(), 1e-13, "ln");
        assert_close_f64(libm::log2(x), x.log2(), 1e-13, "log2");
        assert_close_f64(libm::log10(x), x.log10(), 1e-13, "log10");
    }

    assert_eq!(libm::ln(0.0), f64::NEG_INFINITY);
    assert!(libm::ln(-1.0).is_nan());
    assert_close_f32(libm::logf(2.0), 2.0f32.ln(), 1e-6, "logf");

    assert_close_f64(libm::pow(2.0, 10.0), 1024.0, 1e-14, "pow(2,10)");
    assert_close_f64(libm::pow(-2.0, 3.0), -8.0, 1e-14, "pow(-2,3)");
    assert!(libm::pow(-2.0, 0.5).is_nan());
    assert_close_f64(libm::pow(3.5, 2.7), 3.5f64.powf(2.7), 1e-12, "pow(3.5,2.7)");
    assert_close_f32(libm::powf(2.5, 1.5), 2.5f32.powf(1.5), 1e-5, "powf");
}


#[test]
fn test_trigonometry() {
    let angles = [-10.0, -PI, -1.2, -0.5, 0.0, 0.5, 1.0, PI / 4.0, PI / 2.0, PI, 10.0];
    for &x in &angles {
        assert_close_f64(libm::sin(x), x.sin(), 1e-13, "sin");
        assert_close_f64(libm::cos(x), x.cos(), 1e-13, "cos");
        if x.cos().abs() > 1e-6 {
            assert_close_f64(libm::tan(x), x.tan(), 1e-12, "tan");
        }
    }

    assert_close_f32(libm::sinf(1.0), 1.0f32.sin(), 1e-6, "sinf");
    assert_close_f32(libm::cosf(1.0), 1.0f32.cos(), 1e-6, "cosf");
    assert_close_f32(libm::tanf(0.5), 0.5f32.tan(), 1e-6, "tanf");

    for &x in &[-10.0, -2.0, -0.5, 0.0, 0.3, 1.0, 5.0] {
        assert_close_f64(libm::atan(x), x.atan(), 1e-13, "atan");
    }

    assert_close_f64(libm::atan2(1.0, -1.0), 1.0f64.atan2(-1.0), 1e-13, "atan2(1,-1)");
    assert_close_f64(libm::atan2(-1.0, -1.0), (-1.0f64).atan2(-1.0), 1e-13, "atan2(-1,-1)");

    for &x in &[-1.0, -0.7, 0.0, 0.5, 1.0] {
        assert_close_f64(libm::asin(x), x.asin(), 1e-13, "asin");
        assert_close_f64(libm::acos(x), x.acos(), 1e-13, "acos");
    }

    assert!(libm::asin(1.5).is_nan());
    assert!(libm::acos(-1.5).is_nan());
}


#[test]
fn test_hyperbolic() {
    for &x in &[-5.0, -1.0, -1e-10, 0.0, 1e-10, 1.0, 5.0, 30.0] {
        assert_close_f64(libm::sinh(x), x.sinh(), 1e-13, "sinh");
        assert_close_f64(libm::cosh(x), x.cosh(), 1e-13, "cosh");
        assert_close_f64(libm::tanh(x), x.tanh(), 1e-13, "tanh");
    }

    assert_close_f32(libm::sinhf(1.2), 1.2f32.sinh(), 1e-6, "sinhf");
    assert_close_f32(libm::coshf(1.2), 1.2f32.cosh(), 1e-6, "coshf");
    assert_close_f32(libm::tanhf(1.2), 1.2f32.tanh(), 1e-6, "tanhf");
}
