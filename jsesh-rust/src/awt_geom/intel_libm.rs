//! The x86_64 `Math.sin`, `Math.cos`, `Math.pow` and `Math.cbrt` of Java.
//!
//! On x86_64, HotSpot doesn't compute these functions with `StrictMath`'s
//! fdlibm but with stubs from Intel's LIBM, written in assembly in
//! `stubGenerator_x86_64_{sin,cos,pow,cbrt}.cpp`; the interpreter, C1 and
//! C2 all call the same stubs, so `Math.sin(x)` is always the same number
//! on a given machine. Their results sometimes differ from `StrictMath`'s in
//! the last bit, which is enough to change the geometry JSesh computes.
//!
//! To give the same results, this module runs those stubs: a translator
//! copied each of their instructions into [`super::intel_libm_programs`], as
//! a call to a [`Machine`] method which does what the x86_64 instruction
//! does (registers, flags, SSE lanes, NaN rules, a small stack). `rcpps`,
//! whose result depends on the processor, is run by the processor itself,
//! as in Java.
//!
//! Only used on x86_64: elsewhere, Java doesn't use these stubs either.

use super::intel_libm_programs as programs;

/// The condition of a conditional jump.
#[derive(Debug, Clone, Copy)]
pub enum Cond {
    Above,
    Aboveequal,
    Below,
    Belowequal,
    Equal,
    Notequal,
    Greater,
    Less,
    Lessequal,
}

const RAX: usize = 0;
const RDX: usize = 2;
const RSP: usize = 4;
const RBP: usize = 5;

const STACK_TOP: u64 = 0x8000_0000;
const STACK_SIZE: usize = 256;
const STACK_BOTTOM: u64 = STACK_TOP - STACK_SIZE as u64;

/// The default NaN of SSE (an invalid operation without NaN operands).
const DEFAULT_NAN: u64 = 0xfff8_0000_0000_0000;
const QUIET: u64 = 0x0008_0000_0000_0000;

/// The registers, flags and stack of the emulated processor.
pub struct Machine {
    /// General registers: 0 = rax, 1 = rcx, 2 = rdx, ... 15 = r15.
    pub r: [u64; 16],
    /// xmm registers, low lane first.
    pub x: [[u64; 2]; 16],
    cf: bool,
    zf: bool,
    sf: bool,
    of: bool,
    stack: [u8; STACK_SIZE],
}

/// The result of a double operation, with the NaN SSE gives: the first
/// operand if it is a NaN, else the second one, made quiet, or the default
/// NaN for an invalid operation.
#[inline]
fn nan_rule(a: u64, b: u64, res: f64) -> u64 {
    if !res.is_nan() {
        res.to_bits()
    } else if f64::from_bits(a).is_nan() {
        a | QUIET
    } else if f64::from_bits(b).is_nan() {
        b | QUIET
    } else {
        DEFAULT_NAN
    }
}

#[inline]
fn add_d(a: u64, b: u64) -> u64 {
    nan_rule(a, b, f64::from_bits(a) + f64::from_bits(b))
}

#[inline]
fn sub_d(a: u64, b: u64) -> u64 {
    nan_rule(a, b, f64::from_bits(a) - f64::from_bits(b))
}

#[inline]
fn mul_d(a: u64, b: u64) -> u64 {
    nan_rule(a, b, f64::from_bits(a) * f64::from_bits(b))
}

#[inline]
fn div_d(a: u64, b: u64) -> u64 {
    nan_rule(a, b, f64::from_bits(a) / f64::from_bits(b))
}

impl Machine {
    fn new() -> Machine {
        let mut r = [0u64; 16];
        r[RSP] = STACK_TOP;
        Machine {
            r,
            x: [[0; 2]; 16],
            cf: false,
            zf: false,
            sf: false,
            of: false,
            stack: [0; STACK_SIZE],
        }
    }

    // --- memory ---

    /// Reads `size` bytes (2, 4 or 8) at `addr`: a constant table, or the
    /// stack.
    #[inline]
    pub fn ld(&self, addr: u64, size: usize) -> u64 {
        let table_end = programs::TABLE_BASE + programs::TABLES.len() as u64;
        let bytes: &[u8] = if addr >= programs::TABLE_BASE && addr + size as u64 <= table_end {
            let off = (addr - programs::TABLE_BASE) as usize;
            &programs::TABLES[off..off + size]
        } else if addr >= STACK_BOTTOM && addr + size as u64 <= STACK_TOP {
            let off = (addr - STACK_BOTTOM) as usize;
            &self.stack[off..off + size]
        } else {
            panic!("intel_libm: read outside memory at {addr:#x}")
        };
        let mut buf = [0u8; 8];
        buf[..size].copy_from_slice(bytes);
        u64::from_le_bytes(buf)
    }

    /// Reads 16 bytes at `addr`.
    #[inline]
    pub fn ld128(&self, addr: u64) -> [u64; 2] {
        [self.ld(addr, 8), self.ld(addr + 8, 8)]
    }

    /// Writes `size` bytes on the stack.
    #[inline]
    pub fn st(&mut self, addr: u64, size: usize, v: u64) {
        assert!(
            addr >= STACK_BOTTOM && addr + size as u64 <= STACK_TOP,
            "intel_libm: write outside the stack at {addr:#x}"
        );
        let off = (addr - STACK_BOTTOM) as usize;
        self.stack[off..off + size].copy_from_slice(&v.to_le_bytes()[..size]);
    }

    /// Writes 16 bytes on the stack.
    #[inline]
    pub fn st128(&mut self, addr: u64, v: [u64; 2]) {
        self.st(addr, 8, v[0]);
        self.st(addr + 8, 8, v[1]);
    }

    // --- flags ---

    #[inline]
    fn set_zs(&mut self, res: u64, bits: u32) {
        let mask = if bits == 64 { u64::MAX } else { (1u64 << bits) - 1 };
        self.zf = res & mask == 0;
        self.sf = (res >> (bits - 1)) & 1 == 1;
    }

    #[inline]
    fn logic(&mut self, res: u64, bits: u32) -> u64 {
        self.cf = false;
        self.of = false;
        self.set_zs(res, bits);
        res
    }

    #[inline]
    fn add_flags(&mut self, a: u64, c: u64, bits: u32) -> u64 {
        let mask = if bits == 64 { u64::MAX } else { (1u64 << bits) - 1 };
        let (a, c) = (a & mask, c & mask);
        let full = a as u128 + c as u128;
        let res = (full as u64) & mask;
        self.cf = full > mask as u128;
        self.of = ((a ^ res) & (c ^ res)) >> (bits - 1) & 1 == 1;
        self.set_zs(res, bits);
        res
    }

    #[inline]
    fn sub_flags(&mut self, a: u64, c: u64, borrow: bool, bits: u32) -> u64 {
        let mask = if bits == 64 { u64::MAX } else { (1u64 << bits) - 1 };
        let (a, c) = (a & mask, c & mask);
        let res = a.wrapping_sub(c).wrapping_sub(borrow as u64) & mask;
        self.cf = (a as u128) < c as u128 + borrow as u128;
        self.of = ((a ^ c) & (a ^ res)) >> (bits - 1) & 1 == 1;
        self.set_zs(res, bits);
        res
    }

    /// Whether the condition of a conditional jump holds.
    #[inline]
    pub fn cond(&self, c: Cond) -> bool {
        match c {
            Cond::Above => !self.cf && !self.zf,
            Cond::Aboveequal => !self.cf,
            Cond::Below => self.cf,
            Cond::Belowequal => self.cf || self.zf,
            Cond::Equal => self.zf,
            Cond::Notequal => !self.zf,
            Cond::Greater => !self.zf && self.sf == self.of,
            Cond::Less => self.sf != self.of,
            Cond::Lessequal => self.zf || self.sf != self.of,
        }
    }

    // --- integer instructions ---

    #[inline]
    pub fn addl(&mut self, d: usize, v: u64) {
        self.r[d] = self.add_flags(self.r[d], v, 32);
    }

    #[inline]
    pub fn addq(&mut self, d: usize, v: u64) {
        self.r[d] = self.add_flags(self.r[d], v, 64);
    }

    #[inline]
    pub fn subl(&mut self, d: usize, v: u64) {
        self.r[d] = self.sub_flags(self.r[d], v, false, 32);
    }

    #[inline]
    pub fn subq(&mut self, d: usize, v: u64) {
        self.r[d] = self.sub_flags(self.r[d], v, false, 64);
    }

    #[inline]
    pub fn sbbq(&mut self, d: usize, v: u64) {
        let cf = self.cf;
        self.r[d] = self.sub_flags(self.r[d], v, cf, 64);
    }

    #[inline]
    pub fn cmpl(&mut self, d: usize, v: u64) {
        self.sub_flags(self.r[d], v, false, 32);
    }

    #[inline]
    pub fn cmpq(&mut self, d: usize, v: u64) {
        self.sub_flags(self.r[d], v, false, 64);
    }

    #[inline]
    pub fn andl(&mut self, d: usize, v: u64) {
        self.r[d] = self.logic((self.r[d] & v) & 0xffff_ffff, 32);
    }

    #[inline]
    pub fn orl(&mut self, d: usize, v: u64) {
        self.r[d] = self.logic((self.r[d] | v) & 0xffff_ffff, 32);
    }

    #[inline]
    pub fn xorl(&mut self, d: usize, v: u64) {
        self.r[d] = self.logic((self.r[d] ^ v) & 0xffff_ffff, 32);
    }

    #[inline]
    pub fn testl(&mut self, d: usize, v: u64) {
        self.logic((self.r[d] & v) & 0xffff_ffff, 32);
    }

    #[inline]
    pub fn andq(&mut self, d: usize, v: u64) {
        self.r[d] = self.logic(self.r[d] & v, 64);
    }

    #[inline]
    pub fn orq(&mut self, d: usize, v: u64) {
        self.r[d] = self.logic(self.r[d] | v, 64);
    }

    #[inline]
    pub fn negl(&mut self, d: usize) {
        self.r[d] = self.sub_flags(0, self.r[d], false, 32);
    }

    /// Shifts a register of `bits` bits by `count` (masked as the processor
    /// does); `kind` 0 = shl, 1 = shr, 2 = sar.
    #[inline]
    pub fn shift(&mut self, d: usize, count: u64, bits: u32, kind: u8) {
        let count = (count as u32) & (bits - 1);
        let mask = if bits == 64 { u64::MAX } else { (1u64 << bits) - 1 };
        let a = self.r[d] & mask;
        if count == 0 {
            // The flags are unchanged; a 32-bit operation still clears the
            // upper half of the register.
            self.r[d] = a;
            return;
        }
        let res = match kind {
            0 => {
                self.cf = (a >> (bits - count)) & 1 == 1;
                (a << count) & mask
            }
            1 => {
                self.cf = (a >> (count - 1)) & 1 == 1;
                a >> count
            }
            _ => {
                self.cf = (a >> (count - 1)) & 1 == 1;
                let signed = if bits == 32 {
                    (a as u32 as i32 >> count) as u32 as u64
                } else {
                    (a as i64 >> count) as u64
                };
                signed & mask
            }
        };
        self.of = match kind {
            0 => ((res >> (bits - 1)) & 1 == 1) != self.cf,
            1 => (a >> (bits - 1)) & 1 == 1,
            _ => false,
        };
        self.set_zs(res, bits);
        self.r[d] = res;
    }

    #[inline]
    pub fn imulq(&mut self, d: usize, v: u64) {
        let full = (self.r[d] as i64 as i128) * (v as i64 as i128);
        let res = full as i64;
        self.cf = res as i128 != full;
        self.of = self.cf;
        self.r[d] = res as u64;
    }

    #[inline]
    pub fn mull(&mut self, v: u64) {
        let full = (self.r[RAX] & 0xffff_ffff) * (v & 0xffff_ffff);
        self.r[RAX] = full & 0xffff_ffff;
        self.r[RDX] = full >> 32;
        self.cf = full >> 32 != 0;
        self.of = self.cf;
    }

    /// `bsr`; `v` already has the operand size.
    #[inline]
    pub fn bsr(&mut self, d: usize, v: u64) {
        if v == 0 {
            self.zf = true;
        } else {
            self.zf = false;
            self.r[d] = 63 - v.leading_zeros() as u64;
        }
    }

    #[inline]
    pub fn movw(&mut self, d: usize, v: u64) {
        self.r[d] = (self.r[d] & !0xffff) | (v & 0xffff);
    }

    #[inline]
    fn push(&mut self, v: u64) {
        self.r[RSP] -= 8;
        self.st(self.r[RSP], 8, v);
    }

    #[inline]
    fn pop(&mut self) -> u64 {
        let v = self.ld(self.r[RSP], 8);
        self.r[RSP] += 8;
        v
    }

    #[inline]
    pub fn pushq(&mut self, s: usize) {
        let v = self.r[s];
        self.push(v);
    }

    #[inline]
    pub fn popq(&mut self, d: usize) {
        self.r[d] = self.pop();
    }

    #[inline]
    pub fn enter(&mut self) {
        let rbp = self.r[RBP];
        self.push(rbp);
        self.r[RBP] = self.r[RSP];
    }

    #[inline]
    pub fn leave(&mut self) {
        self.r[RSP] = self.r[RBP];
        self.r[RBP] = self.pop();
    }

    // --- SSE instructions ---

    #[inline]
    pub fn addsd(&mut self, d: usize, v: u64) {
        self.x[d][0] = add_d(self.x[d][0], v);
    }

    #[inline]
    pub fn subsd(&mut self, d: usize, v: u64) {
        self.x[d][0] = sub_d(self.x[d][0], v);
    }

    #[inline]
    pub fn mulsd(&mut self, d: usize, v: u64) {
        self.x[d][0] = mul_d(self.x[d][0], v);
    }

    #[inline]
    pub fn divsd(&mut self, d: usize, v: u64) {
        self.x[d][0] = div_d(self.x[d][0], v);
    }

    #[inline]
    pub fn sqrtsd(&mut self, d: usize, v: u64) {
        let res = f64::from_bits(v).sqrt();
        self.x[d][0] = if !res.is_nan() {
            res.to_bits()
        } else if f64::from_bits(v).is_nan() {
            v | QUIET
        } else {
            DEFAULT_NAN
        };
    }

    #[inline]
    pub fn addpd(&mut self, d: usize, v: [u64; 2]) {
        self.x[d] = [add_d(self.x[d][0], v[0]), add_d(self.x[d][1], v[1])];
    }

    #[inline]
    pub fn subpd(&mut self, d: usize, v: [u64; 2]) {
        self.x[d] = [sub_d(self.x[d][0], v[0]), sub_d(self.x[d][1], v[1])];
    }

    #[inline]
    pub fn mulpd(&mut self, d: usize, v: [u64; 2]) {
        self.x[d] = [mul_d(self.x[d][0], v[0]), mul_d(self.x[d][1], v[1])];
    }

    /// `mulss`: the low float lane.
    #[inline]
    pub fn mulss(&mut self, d: usize, v: [u64; 2]) {
        let a = self.x[d][0] as u32;
        let c = v[0] as u32;
        let res = f32::from_bits(a) * f32::from_bits(c);
        let bits = if !res.is_nan() {
            res.to_bits()
        } else if f32::from_bits(a).is_nan() {
            a | 0x0040_0000
        } else if f32::from_bits(c).is_nan() {
            c | 0x0040_0000
        } else {
            0xffc0_0000
        };
        self.x[d][0] = (self.x[d][0] & !0xffff_ffff) | bits as u64;
    }

    #[inline]
    pub fn and128(&mut self, d: usize, v: [u64; 2]) {
        self.x[d] = [self.x[d][0] & v[0], self.x[d][1] & v[1]];
    }

    #[inline]
    pub fn or128(&mut self, d: usize, v: [u64; 2]) {
        self.x[d] = [self.x[d][0] | v[0], self.x[d][1] | v[1]];
    }

    #[inline]
    pub fn xor128(&mut self, d: usize, v: [u64; 2]) {
        self.x[d] = [self.x[d][0] ^ v[0], self.x[d][1] ^ v[1]];
    }

    #[inline]
    pub fn paddd(&mut self, d: usize, v: [u64; 2]) {
        for (lane, y) in v.iter().enumerate() {
            let x = self.x[d][lane];
            let lo = (x as u32).wrapping_add(*y as u32) as u64;
            let hi = ((x >> 32) as u32).wrapping_add((y >> 32) as u32) as u64;
            self.x[d][lane] = lo | (hi << 32);
        }
    }

    #[inline]
    pub fn paddq(&mut self, d: usize, v: [u64; 2]) {
        self.x[d] = [self.x[d][0].wrapping_add(v[0]), self.x[d][1].wrapping_add(v[1])];
    }

    #[inline]
    pub fn psllq(&mut self, d: usize, n: u64) {
        for lane in 0..2 {
            self.x[d][lane] = if n > 63 { 0 } else { self.x[d][lane] << n };
        }
    }

    #[inline]
    pub fn psrlq(&mut self, d: usize, n: u64) {
        for lane in 0..2 {
            self.x[d][lane] = if n > 63 { 0 } else { self.x[d][lane] >> n };
        }
    }

    #[inline]
    pub fn psrld(&mut self, d: usize, n: u64) {
        for lane in 0..2 {
            let v = self.x[d][lane];
            self.x[d][lane] = if n > 31 {
                0
            } else {
                ((v as u32 >> n) as u64) | ((((v >> 32) as u32 >> n) as u64) << 32)
            };
        }
    }

    #[inline]
    pub fn pshufd(&mut self, d: usize, v: [u64; 2], imm: u64) {
        let dword = |k: u64| -> u64 {
            let i = (imm >> (2 * k)) & 3;
            (v[(i / 2) as usize] >> (32 * (i % 2))) & 0xffff_ffff
        };
        self.x[d] = [dword(0) | (dword(1) << 32), dword(2) | (dword(3) << 32)];
    }

    #[inline]
    pub fn pextrw(&mut self, d: usize, s: usize, imm: u64) {
        let i = (imm & 7) as usize;
        self.r[d] = (self.x[s][i / 4] >> (16 * (i % 4))) & 0xffff;
    }

    #[inline]
    pub fn pinsrw(&mut self, d: usize, v: u64, imm: u64) {
        let i = (imm & 7) as usize;
        let sh = 16 * (i % 4);
        self.x[d][i / 4] = (self.x[d][i / 4] & !(0xffff << sh)) | ((v & 0xffff) << sh);
    }

    #[inline]
    pub fn unpcklpd(&mut self, d: usize, v: [u64; 2]) {
        self.x[d][1] = v[0];
    }

    #[inline]
    pub fn unpckhpd(&mut self, d: usize, v: [u64; 2]) {
        self.x[d] = [self.x[d][1], v[1]];
    }

    #[inline]
    pub fn cvtsi2sdl(&mut self, d: usize, v: u64) {
        self.x[d][0] = (v as u32 as i32 as f64).to_bits();
    }

    #[inline]
    pub fn cvtsi2sdq(&mut self, d: usize, v: u64) {
        self.x[d][0] = (v as i64 as f64).to_bits();
    }

    #[inline]
    pub fn cvttsd2sil(&mut self, d: usize, v: u64) {
        let t = f64::from_bits(v).trunc();
        self.r[d] = if t.is_nan() || !(-2147483648.0..2147483648.0).contains(&t) {
            0x8000_0000
        } else {
            t as i32 as u32 as u64
        };
    }

    #[inline]
    pub fn cvttsd2siq(&mut self, d: usize, v: u64) {
        let t = f64::from_bits(v).trunc();
        self.r[d] = if t.is_nan() || !(-9223372036854775808.0..9223372036854775808.0).contains(&t) {
            0x8000_0000_0000_0000
        } else {
            t as i64 as u64
        };
    }

    #[inline]
    pub fn ucomisd(&mut self, s: usize, v: u64) {
        let (x, y) = (f64::from_bits(self.x[s][0]), f64::from_bits(v));
        self.of = false;
        self.sf = false;
        if x.is_nan() || y.is_nan() {
            self.zf = true;
            self.cf = true;
        } else {
            self.zf = x == y;
            self.cf = x < y;
        }
    }

    #[inline]
    pub fn rcpps(&mut self, d: usize, v: [u64; 2]) {
        self.x[d] = rcpps(v);
    }
}

/// `rcpps`, run by the processor: its result is only specified to about
/// 12 bits, and HotSpot runs the real instruction.
#[inline]
fn rcpps(v: [u64; 2]) -> [u64; 2] {
    use std::arch::x86_64::{_mm_castps_si128, _mm_castsi128_ps, _mm_rcp_ps, _mm_set_epi64x, _mm_storeu_si128};
    // SAFETY: SSE is part of x86_64, and the store writes 16 bytes into a
    // 16-byte array.
    unsafe {
        let input = _mm_castsi128_ps(_mm_set_epi64x(v[1] as i64, v[0] as i64));
        let out = _mm_castps_si128(_mm_rcp_ps(input));
        let mut res = [0u64; 2];
        _mm_storeu_si128(res.as_mut_ptr() as *mut _, out);
        res
    }
}

fn run1(program: fn(&mut Machine), x: f64) -> f64 {
    let mut m = Machine::new();
    m.x[0] = [x.to_bits(), 0];
    program(&mut m);
    f64::from_bits(m.x[0][0])
}

/// HotSpot's x86_64 `Math.sin`.
pub fn sin(x: f64) -> f64 {
    run1(programs::sin, x)
}

/// HotSpot's x86_64 `Math.cos`.
pub fn cos(x: f64) -> f64 {
    run1(programs::cos, x)
}

/// HotSpot's x86_64 `Math.cbrt`.
pub fn cbrt(x: f64) -> f64 {
    run1(programs::cbrt, x)
}

/// HotSpot's x86_64 `Math.pow`.
pub fn pow(x: f64, y: f64) -> f64 {
    let mut m = Machine::new();
    m.x[0] = [x.to_bits(), 0];
    m.x[1] = [y.to_bits(), 0];
    programs::pow(&mut m);
    f64::from_bits(m.x[0][0])
}

#[cfg(test)]
mod tests {
    /// Values of Java 26's `Math` on x86_64 where `StrictMath` gives
    /// another last bit (`StrictMath`'s value in the comments).
    #[test]
    fn matches_hotspot_where_strict_math_differs() {
        let check = |got: f64, java: u64| assert_eq!(got.to_bits(), java, "{got}");
        let d = f64::from_bits;
        check(super::sin(d(0x40041e06dbe55220)), 0x3fe2c5efee198e41); // ...40
        check(super::sin(d(0x400f78c818b74596)), 0xbfe6c8efa94f0733); // ...34
        check(super::cos(d(0x400f78c818b74596)), 0xbfe67804cbf58e83); // ...84
        check(super::cos(d(0x4015d7aabfefc275)), 0x3fe5c55394070e0f); // ...0e
        check(super::cbrt(d(0x401b5aea9c3e3e44)), 0x3ffe5ebf49551498); // ...99
        check(super::cbrt(d(0xbff2c857dc0f51a1)), 0xbff0e0e0358e9990); // ...91
        check(super::pow(d(0x3fe8e2b29ba8e754), d(0x3ff47a660e11aa1c)), 0x3fe731c3d67014ff); // ...fe
        check(super::pow(d(0x401b429173ffe544), d(0xbfc34553a02eff78)), 0x3fe7f855491e175d); // ...5e
    }

    #[test]
    fn special_values() {
        assert!(super::pow(-1.0, 0.5).is_nan());
        assert_eq!(super::pow(2.0, 10.0), 1024.0);
        assert_eq!(super::pow(0.0, -1.0), f64::INFINITY);
        assert_eq!(super::cbrt(-27.0), -3.0);
        assert_eq!(super::sin(0.0).to_bits(), 0);
        assert_eq!(super::sin(-0.0).to_bits(), (-0.0f64).to_bits());
        assert_eq!(super::cos(0.0), 1.0);
        assert!(super::sin(f64::INFINITY).is_nan());
    }
}
