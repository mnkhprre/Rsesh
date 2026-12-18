//! The `java.lang.Math` functions used by the geometry, giving the numbers
//! Java gives on the same kind of processor.
//!
//! On x86_64, HotSpot computes `sin`, `cos`, `pow` and `cbrt` with Intel's
//! LIBM stubs ([`super::intel_libm`]), whose last bit sometimes differs
//! from `StrictMath`; `acos` is not intrinsified and is fdlibm's. Elsewhere,
//! the `StrictMath` (fdlibm) versions are used.

use super::strict_math;

#[cfg(target_arch = "x86_64")]
use super::intel_libm as libm;
#[cfg(not(target_arch = "x86_64"))]
use super::strict_math as libm;

/// `Math.sin`.
pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}

/// `Math.cos`.
pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}

/// `Math.pow`.
pub fn pow(x: f64, y: f64) -> f64 {
    libm::pow(x, y)
}

/// `Math.cbrt`.
pub fn cbrt(x: f64) -> f64 {
    libm::cbrt(x)
}

/// `Math.acos` (never intrinsified: fdlibm's).
pub fn acos(x: f64) -> f64 {
    strict_math::acos(x)
}

/// `Math.ulp(float)`, widened to a double.
pub fn ulp_f32(v: f32) -> f64 {
    strict_math::ulp_f32(v)
}
