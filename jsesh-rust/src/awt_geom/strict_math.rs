//! Port of the fdlibm functions of OpenJDK's `java.lang.FdLibm` that the
//! geometry code needs: `sin`, `cos`, `acos` and `pow`.
//!
//! Rust's `f64::cos` and friends call the platform's libm, whose last bit
//! may differ from Java's. These are Java's `StrictMath` results, which are
//! also `Math`'s when the JVM uses no intrinsic of its own (as on aarch64 for
//! the trigonometric functions, or with `-XX:-UseLibmIntrinsic`).
//!
//! The argument reduction for huge angles (|x| > 2^19·π/2) is not ported:
//! such angles never occur in sign drawings; for them the platform libm is
//! used.

const EXP_BITS: i32 = 0x7ff0_0000;
const EXP_SIGNIF_BITS: i32 = 0x7fff_ffff;
const PI: f64 = std::f64::consts::PI;

fn hi(x: f64) -> i32 {
    (x.to_bits() >> 32) as i32
}

fn lo(x: f64) -> i32 {
    x.to_bits() as i32
}

fn with_lo(x: f64, low: i32) -> f64 {
    f64::from_bits((x.to_bits() & 0xFFFF_FFFF_0000_0000) | (low as u32 as u64))
}

fn with_hi(x: f64, high: i32) -> f64 {
    f64::from_bits((x.to_bits() & 0x0000_0000_FFFF_FFFF) | ((high as u32 as u64) << 32))
}

fn hi_lo(high: i32, low: i32) -> f64 {
    f64::from_bits(((high as u32 as u64) << 32) | (low as u32 as u64))
}

/// Java `(int) d`: truncation, saturating, NaN to 0 (as Rust's `as`).
fn to_int(d: f64) -> i32 {
    d as i32
}

fn kernel_sin(x: f64, y: f64, iy: i32) -> f64 {
    const S1: f64 = -1.666_666_666_666_663_243_48e-01;
    const S2: f64 = 8.333_333_333_322_489_461_24e-03;
    const S3: f64 = -1.984_126_982_985_794_931_34e-04;
    const S4: f64 = 2.755_731_370_707_006_767_89e-06;
    const S5: f64 = -2.505_076_025_340_686_341_95e-08;
    const S6: f64 = 1.589_690_995_211_550_102_21e-10;
    let ix = hi(x) & EXP_SIGNIF_BITS;
    if ix < 0x3e40_0000 && to_int(x) == 0 {
        return x;
    }
    let z = x * x;
    let v = z * x;
    let r = S2 + z * (S3 + z * (S4 + z * (S5 + z * S6)));
    if iy == 0 {
        x + v * (S1 + z * r)
    } else {
        x - ((z * (0.5 * y - v * r) - y) - v * S1)
    }
}

fn kernel_cos(x: f64, y: f64) -> f64 {
    const C1: f64 = 4.166_666_666_666_660_190_37e-02;
    const C2: f64 = -1.388_888_888_887_410_957_49e-03;
    const C3: f64 = 2.480_158_728_947_672_941_78e-05;
    const C4: f64 = -2.755_731_435_139_066_330_35e-07;
    const C5: f64 = 2.087_572_321_298_174_827_90e-09;
    const C6: f64 = -1.135_964_755_778_819_482_65e-11;
    let ix = hi(x) & EXP_SIGNIF_BITS;
    if ix < 0x3e40_0000 && to_int(x) == 0 {
        return 1.0;
    }
    let z = x * x;
    let r = z * (C1 + z * (C2 + z * (C3 + z * (C4 + z * (C5 + z * C6)))));
    if ix < 0x3FD3_3333 {
        1.0 - (0.5 * z - (z * r - x * y))
    } else {
        let qx = if ix > 0x3fe9_0000 {
            0.28125
        } else {
            hi_lo(ix - 0x0020_0000, 0)
        };
        let hz = 0.5 * z - qx;
        let a = 1.0 - qx;
        a - (hz - (z * r - x * y))
    }
}

const NPIO2_HW: [i32; 32] = [
    0x3FF921FB, 0x400921FB, 0x4012D97C, 0x401921FB, 0x401F6A7A, 0x4022D97C, 0x4025FDBB,
    0x402921FB, 0x402C463A, 0x402F6A7A, 0x4031475C, 0x4032D97C, 0x40346B9C, 0x4035FDBB,
    0x40378FDB, 0x403921FB, 0x403AB41B, 0x403C463A, 0x403DD85A, 0x403F6A7A, 0x40407E4C,
    0x4041475C, 0x4042106C, 0x4042D97C, 0x4043A28C, 0x40446B9C, 0x404534AC, 0x4045FDBB,
    0x4046C6CB, 0x40478FDB, 0x404858EB, 0x404921FB,
];

/// `__ieee754_rem_pio2` for |x| <= 2^19·π/2; `None` beyond.
fn rem_pio2(x: f64) -> Option<(i32, f64, f64)> {
    const INVPIO2: f64 = 6.366_197_723_675_813_824_33e-01;
    let pio2_1 = f64::from_bits(0x3FF9_21FB_5440_0000);
    let pio2_1t = f64::from_bits(0x3DD0_B461_1A62_6331);
    let pio2_2 = f64::from_bits(0x3DD0_B461_1A60_0000);
    let pio2_2t = f64::from_bits(0x3BA3_198A_2E03_7073);
    let pio2_3 = f64::from_bits(0x3BA3_198A_2E00_0000);
    let pio2_3t = f64::from_bits(0x397B_839A_2520_49C1);
    let hx = hi(x);
    let ix = hx & EXP_SIGNIF_BITS;
    if ix <= 0x3fe9_21fb {
        return Some((0, x, 0.0));
    }
    if ix < 0x4002_d97c {
        if hx > 0 {
            let mut z = x - pio2_1;
            let (y0, y1);
            if ix != 0x3ff9_21fb {
                y0 = z - pio2_1t;
                y1 = (z - y0) - pio2_1t;
            } else {
                z -= pio2_2;
                y0 = z - pio2_2t;
                y1 = (z - y0) - pio2_2t;
            }
            return Some((1, y0, y1));
        } else {
            let mut z = x + pio2_1;
            let (y0, y1);
            // Sic: Java compares with 0x3ff_921fb here.
            if ix != 0x3ff_921fb {
                y0 = z + pio2_1t;
                y1 = (z - y0) + pio2_1t;
            } else {
                z += pio2_2;
                y0 = z + pio2_2t;
                y1 = (z - y0) + pio2_2t;
            }
            return Some((-1, y0, y1));
        }
    }
    if ix <= 0x4139_21fb {
        let mut t = x.abs();
        let n = to_int(t * INVPIO2 + 0.5);
        let fn_ = n as f64;
        let mut r = t - fn_ * pio2_1;
        let mut w = fn_ * pio2_1t;
        let mut y0;
        if n < 32 && ix != NPIO2_HW[(n - 1) as usize] {
            y0 = r - w;
        } else {
            let j = ix >> 20;
            y0 = r - w;
            let mut i = j - ((hi(y0) >> 20) & 0x7ff);
            if i > 16 {
                t = r;
                w = fn_ * pio2_2;
                r = t - w;
                w = fn_ * pio2_2t - ((t - r) - w);
                y0 = r - w;
                i = j - ((hi(y0) >> 20) & 0x7ff);
                if i > 49 {
                    t = r;
                    w = fn_ * pio2_3;
                    r = t - w;
                    w = fn_ * pio2_3t - ((t - r) - w);
                    y0 = r - w;
                }
            }
        }
        let y1 = (r - y0) - w;
        if hx < 0 {
            return Some((-n, -y0, -y1));
        }
        return Some((n, y0, y1));
    }
    None
}

/// `StrictMath.sin`.
pub fn sin(x: f64) -> f64 {
    let ix = hi(x) & EXP_SIGNIF_BITS;
    if ix <= 0x3fe9_21fb {
        return kernel_sin(x, 0.0, 0);
    }
    if ix >= EXP_BITS {
        return x - x;
    }
    match rem_pio2(x) {
        None => x.sin(),
        Some((n, y0, y1)) => match n & 3 {
            0 => kernel_sin(y0, y1, 1),
            1 => kernel_cos(y0, y1),
            2 => -kernel_sin(y0, y1, 1),
            _ => -kernel_cos(y0, y1),
        },
    }
}

/// `StrictMath.cos`.
pub fn cos(x: f64) -> f64 {
    let ix = hi(x) & EXP_SIGNIF_BITS;
    if ix <= 0x3fe9_21fb {
        return kernel_cos(x, 0.0);
    }
    if ix >= EXP_BITS {
        return x - x;
    }
    match rem_pio2(x) {
        None => x.cos(),
        Some((n, y0, y1)) => match n & 3 {
            0 => kernel_cos(y0, y1),
            1 => -kernel_sin(y0, y1, 1),
            2 => -kernel_cos(y0, y1),
            _ => kernel_sin(y0, y1, 1),
        },
    }
}

/// `StrictMath.acos`.
pub fn acos(x: f64) -> f64 {
    let pio2_hi = f64::from_bits(0x3FF9_21FB_5444_2D18);
    let pio2_lo = f64::from_bits(0x3C91_A626_3314_5C07);
    const PS0: f64 = 1.666_666_666_666_666_574_15e-01;
    const PS1: f64 = -3.255_658_186_224_009_154_05e-01;
    const PS2: f64 = 2.012_125_321_348_629_258_81e-01;
    const PS3: f64 = -4.005_553_450_067_941_140_27e-02;
    const PS4: f64 = 7.915_349_942_898_145_321_76e-04;
    const PS5: f64 = 3.479_331_075_960_211_675_70e-05;
    const QS1: f64 = -2.403_394_911_734_414_218_78e+00;
    const QS2: f64 = 2.020_945_760_233_505_694_71e+00;
    const QS3: f64 = -6.882_839_716_054_532_930_30e-01;
    const QS4: f64 = 7.703_815_055_590_193_527_91e-02;
    let hx = hi(x);
    let ix = hx & EXP_SIGNIF_BITS;
    if ix >= 0x3ff0_0000 {
        if ((ix - 0x3ff0_0000) | lo(x)) == 0 {
            if hx > 0 {
                return 0.0;
            } else {
                return PI + 2.0 * pio2_lo;
            }
        }
        return (x - x) / (x - x);
    }
    if ix < 0x3fe0_0000 {
        if ix <= 0x3c60_0000 {
            return pio2_hi + pio2_lo;
        }
        let z = x * x;
        let p = z * (PS0 + z * (PS1 + z * (PS2 + z * (PS3 + z * (PS4 + z * PS5)))));
        let q = 1.0 + z * (QS1 + z * (QS2 + z * (QS3 + z * QS4)));
        let r = p / q;
        pio2_hi - (x - (pio2_lo - x * r))
    } else if hx < 0 {
        let z = (1.0 + x) * 0.5;
        let p = z * (PS0 + z * (PS1 + z * (PS2 + z * (PS3 + z * (PS4 + z * PS5)))));
        let q = 1.0 + z * (QS1 + z * (QS2 + z * (QS3 + z * QS4)));
        let s = z.sqrt();
        let r = p / q;
        let w = r * s - pio2_lo;
        PI - 2.0 * (s + w)
    } else {
        let z = (1.0 - x) * 0.5;
        let s = z.sqrt();
        let df = with_lo(s, 0);
        let c = (z - df * df) / (s + df);
        let p = z * (PS0 + z * (PS1 + z * (PS2 + z * (PS3 + z * (PS4 + z * PS5)))));
        let q = 1.0 + z * (QS1 + z * (QS2 + z * (QS3 + z * QS4)));
        let r = p / q;
        let w = r * s + c;
        2.0 * (df + w)
    }
}

fn power_of_two(n: i32) -> f64 {
    f64::from_bits(((n + 1023) as u64) << 52)
}

/// `Math.scalb(d, scaleFactor)`.
pub fn scalb(d: f64, scale_factor: i32) -> f64 {
    const MAX_SCALE: i32 = 1023 + 1022 + 53 + 1;
    let mut d = d;
    let mut scale_factor = scale_factor;
    let scale_increment;
    let exp_delta;
    if scale_factor < 0 {
        scale_factor = scale_factor.max(-MAX_SCALE);
        scale_increment = -512;
        exp_delta = power_of_two(-512);
    } else {
        scale_factor = scale_factor.min(MAX_SCALE);
        scale_increment = 512;
        exp_delta = power_of_two(512);
    }
    let t = ((scale_factor >> (9 - 1)) as u32 >> (32 - 9)) as i32;
    let exp_adjust = ((scale_factor + t) & (512 - 1)) - t;
    d *= power_of_two(exp_adjust);
    scale_factor -= exp_adjust;
    while scale_factor != 0 {
        d *= exp_delta;
        scale_factor -= scale_increment;
    }
    d
}

/// `Math.pow` (`FdLibm.Pow.compute(x, y, false)`).
pub fn pow(x: f64, y: f64) -> f64 {
    pow_impl(x, y, false)
}

/// `StrictMath.pow`.
pub fn strict_pow(x: f64, y: f64) -> f64 {
    pow_impl(x, y, true)
}

fn pow_impl(x: f64, y: f64, fdlibm53compat: bool) -> f64 {
    const INFINITY: f64 = f64::INFINITY;
    let mut z;
    let r;
    let s;
    let mut t;
    let mut u;
    let mut v;
    let w;
    let mut i: i32;
    let mut j: i32;
    let mut k: i32;
    let mut n: i32;
    if y == 0.0 {
        return 1.0;
    }
    if x.is_nan() || y.is_nan() {
        return x + y;
    }
    let y_abs = y.abs();
    let mut x_abs = x.abs();
    if y == 2.0 {
        return x * x;
    } else if y == 0.5 {
        if x >= -f64::MAX {
            return (x + 0.0).sqrt();
        }
    } else if y_abs == 1.0 {
        return if y == 1.0 { x } else { 1.0 / x };
    } else if y_abs == INFINITY {
        if x_abs == 1.0 {
            return y - y;
        } else if x_abs > 1.0 {
            return if y >= 0.0 { y } else { 0.0 };
        } else {
            return if y < 0.0 { -y } else { 0.0 };
        }
    }
    let hx = hi(x);
    let mut ix = hx & EXP_SIGNIF_BITS;
    let mut y_is_int = 0;
    if hx < 0 {
        if y_abs >= 9007199254740992.0 {
            y_is_int = 2;
        } else if y_abs >= 1.0 {
            let y_abs_as_long = y_abs as i64;
            if (y_abs_as_long as f64) == y_abs {
                y_is_int = 2 - (y_abs_as_long & 1) as i32;
            }
        }
    }
    if x_abs == 0.0 || x_abs == INFINITY || x_abs == 1.0 {
        z = x_abs;
        if y < 0.0 {
            z = 1.0 / z;
        }
        if hx < 0 {
            if ((ix - 0x3ff00000) | y_is_int) == 0 {
                z = (z - z) / (z - z);
            } else if y_is_int == 1 {
                z = -z;
            }
        }
        return z;
    }
    n = (hx >> 31) + 1;
    if (n | y_is_int) == 0 {
        return (x - x) / (x - x);
    }
    s = if (n | (y_is_int - 1)) == 0 { -1.0 } else { 1.0 };
    let mut p_h;
    let mut p_l;
    let t1;
    let t2;
    if y_abs > f64::from_bits(0x41E0_0000_FFFF_FFFF) {
        let inv_ln2 = f64::from_bits(0x3FF7_1547_652B_82FE);
        let (inv_ln2_h, inv_ln2_l) = if fdlibm53compat {
            (
                f64::from_bits(0x3FF7_1547_6000_0000),
                f64::from_bits(0x3E54_AE0B_F85D_DF44),
            )
        } else {
            (
                f64::from_bits(0x3FF7_1547_0000_0000),
                f64::from_bits(0x3E99_4AE0_BF85_DDF4),
            )
        };
        if x_abs < f64::from_bits(0x3FEF_FFFF_0000_0000) {
            return if y < 0.0 { s * INFINITY } else { s * 0.0 };
        }
        if x_abs > f64::from_bits(0x3FF0_0000_FFFF_FFFF) {
            return if y > 0.0 { s * INFINITY } else { s * 0.0 };
        }
        t = x_abs - 1.0;
        let ww = (t * t) * (0.5 - t * (0.3333333333333333333333 - t * 0.25));
        u = inv_ln2_h * t;
        v = t * inv_ln2_l - ww * inv_ln2;
        let tt1 = with_lo(u + v, 0);
        t2 = v - (tt1 - u);
        t1 = tt1;
    } else {
        let cp = f64::from_bits(0x3FEE_C709_DC3A_03FD);
        let cp_h = f64::from_bits(0x3FEE_C709_E000_0000);
        let cp_l = -f64::from_bits(0x3E3E_2FE0_145B_01F5);
        n = 0;
        if ix < 0x00100000 {
            x_abs *= 9007199254740992.0;
            n -= 53;
            ix = hi(x_abs);
        }
        n += (ix >> 20) - 0x3ff;
        j = ix & 0x000fffff;
        ix = j | 0x3ff00000;
        if j <= 0x3988E {
            k = 0;
        } else if j < 0xBB67A {
            k = 1;
        } else {
            k = 0;
            n += 1;
            ix -= 0x00100000;
        }
        x_abs = with_hi(x_abs, ix);
        let dp_h = f64::from_bits(0x3FE2_B803_4000_0000);
        let dp_l = f64::from_bits(0x3E4C_FDEB_43CF_D006);
        let l1 = f64::from_bits(0x3FE3_3333_3333_3303);
        let l2 = f64::from_bits(0x3FDB_6DB6_DB6F_ABFF);
        let l3 = f64::from_bits(0x3FD5_5555_518F_264D);
        let l4 = f64::from_bits(0x3FD1_7460_A91D_4101);
        let l5 = f64::from_bits(0x3FCD_864A_93C9_DB65);
        let l6 = f64::from_bits(0x3FCA_7E28_4A45_4EEF);
        let bp_k = 1.0 + 0.5 * k as f64;
        u = x_abs - bp_k;
        v = 1.0 / (x_abs + bp_k);
        let ss = u * v;
        let s_h = with_lo(ss, 0);
        let mut t_h = with_hi(0.0, ((ix >> 1) | 0x20000000) + 0x00080000 + (k << 18));
        let mut t_l = x_abs - (t_h - bp_k);
        let s_l = v * ((u - s_h * t_h) - s_h * t_l);
        let mut s2 = ss * ss;
        let mut rr = s2 * s2 * (l1 + s2 * (l2 + s2 * (l3 + s2 * (l4 + s2 * (l5 + s2 * l6)))));
        rr += s_l * (s_h + ss);
        s2 = s_h * s_h;
        t_h = with_lo(3.0 + s2 + rr, 0);
        t_l = rr - ((t_h - 3.0) - s2);
        u = s_h * t_h;
        v = s_l * t_h + t_l * ss;
        p_h = with_lo(u + v, 0);
        p_l = v - (p_h - u);
        let z_h = cp_h * p_h;
        let z_l = cp_l * p_h + p_l * cp + dp_l * k as f64;
        t = n as f64;
        let tt1 = with_lo(((z_h + z_l) + dp_h * k as f64) + t, 0);
        t2 = z_l - (((tt1 - t) - dp_h * k as f64) - z_h);
        t1 = tt1;
    }
    let y1 = with_lo(y, 0);
    p_l = (y - y1) * t1 + y * t2;
    p_h = y1 * t1;
    z = p_l + p_h;
    j = hi(z);
    i = lo(z);
    if j >= 0x40900000 {
        if ((j - 0x40900000) | i) != 0 {
            return s * INFINITY;
        } else {
            const OVT: f64 = 8.008_566_259_537_294_437_2e-17;
            if p_l + OVT > z - p_h {
                return s * INFINITY;
            }
        }
    } else if (j & EXP_SIGNIF_BITS) >= 0x4090cc00 {
        if ((j.wrapping_sub(0xc090cc00u32 as i32)) | i) != 0 {
            return s * 0.0;
        } else if p_l <= z - p_h {
            return s * 0.0;
        }
    }
    let p1 = f64::from_bits(0x3FC5_5555_5555_553E);
    let p2 = -f64::from_bits(0x3F66_C16C_16BE_BD93);
    let p3 = f64::from_bits(0x3F11_566A_AF25_DE2C);
    let p4 = -f64::from_bits(0x3EBB_BD41_C5D2_6BF1);
    let p5 = f64::from_bits(0x3E66_3769_72BE_A4D0);
    let lg2 = f64::from_bits(0x3FE6_2E42_FEFA_39EF);
    let lg2_h = f64::from_bits(0x3FE6_2E43_0000_0000);
    let lg2_l = -f64::from_bits(0x3E20_5C61_0CA8_6C39);
    i = j & EXP_SIGNIF_BITS;
    k = (i >> 20) - 0x3ff;
    n = 0;
    if i > 0x3fe00000 {
        n = j.wrapping_add(0x00100000 >> (k + 1));
        k = ((n & EXP_SIGNIF_BITS) >> 20) - 0x3ff;
        t = with_hi(0.0, n & !(0x000fffff >> k));
        n = ((n & 0x000fffff) | 0x00100000) >> (20 - k);
        if j < 0 {
            n = -n;
        }
        p_h -= t;
    }
    t = with_lo(p_l + p_h, 0);
    u = t * lg2_h;
    v = (p_l - (t - p_h)) * lg2 + t * lg2_l;
    z = u + v;
    w = v - (z - u);
    t = z * z;
    let tt1 = z - t * (p1 + t * (p2 + t * (p3 + t * (p4 + t * p5))));
    r = (z * tt1) / (tt1 - 2.0) - (w + z * w);
    z = 1.0 - (r - z);
    j = hi(z);
    j = j.wrapping_add(n << 20);
    if (j >> 20) <= 0 {
        z = scalb(z, n);
    } else {
        let z_hi = hi(z).wrapping_add(n << 20);
        z = with_hi(z, z_hi);
    }
    s * z
}

/// `StrictMath.cbrt` (`FdLibm.Cbrt`).
pub fn cbrt(x: f64) -> f64 {
    const B1: i32 = 715094163;
    const B2: i32 = 696219795;
    let c = f64::from_bits(0x3FE1_5F15_F15F_15F1);
    let d = -f64::from_bits(0x3FE6_91DE_2532_C834);
    let e = f64::from_bits(0x3FF6_A0EA_0EA0_EA0F);
    let f = f64::from_bits(0x3FF9_B6DB_6DB6_DB6E);
    let g = f64::from_bits(0x3FD6_DB6D_B6DB_6DB7);
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = x.abs();
    let mut t = 0.0f64;
    if x < f64::from_bits(0x0010_0000_0000_0000) {
        t = 18014398509481984.0;
        t *= x;
        t = with_hi(t, hi(t) / 3 + B2);
    } else {
        let hx = hi(x);
        t = with_hi(t, hx / 3 + B1);
    }
    let mut r = t * t / x;
    let mut s = c + r * t;
    t *= g + f / (s + e + d / s);
    t = with_lo(t, 0);
    t = with_hi(t, hi(t) + 0x00000001);
    s = t * t;
    r = x / s;
    let w = t + t;
    r = (r - t) / (w + r);
    t += t * r;
    sign * t
}

/// `Math.ulp(float)`, widened to double.
pub fn ulp_f32(f: f32) -> f64 {
    let bits = f.to_bits();
    let exp = ((bits >> 23) & 0xff) as i32 - 127;
    if exp == 128 {
        return f.abs() as f64;
    }
    if exp == -127 {
        return f32::from_bits(1) as f64;
    }
    let e = exp - 23;
    if e >= -126 {
        f32::from_bits(((e + 127) as u32) << 23) as f64
    } else {
        f32::from_bits(1u32 << (e - (-126 - 23))) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values() {
        assert_eq!(cos(0.0), 1.0);
        assert_eq!(acos(1.0), 0.0);
        assert_eq!(pow(8.0, 1.0 / 3.0), 2.0);
        assert_eq!(sin(PI / 2.0), 1.0);
    }
}
