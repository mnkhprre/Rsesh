//! A port of the parts of OpenJDK's `java.awt.geom` (and of `sun.awt.geom`,
//! which implements `Area`) that JSesh uses to turn an SVG drawing into a
//! sign shape: `Area`, `Path2D`, `FlatteningPathIterator`.
//!
//! The aim is to compute the same doubles as Java, so that embedded-sign
//! rendering data written by the Rust port is byte-identical to JSesh's.
//!
//! [`java_math`] gives the `java.lang.Math` results the geometry depends
//! on: on x86_64, those of HotSpot's Intel LIBM stubs ([`intel_libm`]),
//! elsewhere those of `StrictMath` (fdlibm, [`strict_math`]).
//!
//! Licence: this code is translated from OpenJDK. `java.awt.geom` and
//! `sun.awt.geom` are distributed under the GNU General Public License
//! version 2 with the Classpath Exception (Copyright (c) 1998, 2023, Oracle
//! and/or its affiliates). `intel_libm_programs`, translated from HotSpot's
//! `stubGenerator_x86_64_*.cpp` (Copyright (c) 2016, 2025, Intel
//! Corporation; Copyright (C) 2021, Tencent; Oracle), is under the GNU
//! General Public License version 2 only, *without* the Classpath
//! Exception. `tools/intel_libm/gen.py` regenerates it.

pub mod area;
pub mod curve;
pub mod java_math;
#[cfg(target_arch = "x86_64")]
pub mod intel_libm;
#[cfg(target_arch = "x86_64")]
mod intel_libm_programs;
pub mod path;
pub mod strict_math;
pub mod stroker;

pub use area::Area;
pub use path::{Path2D, Segment, WIND_EVEN_ODD, WIND_NON_ZERO};
