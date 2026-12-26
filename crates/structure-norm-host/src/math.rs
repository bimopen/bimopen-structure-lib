// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the host lends to the modules.

use super::State;
use super::bimopen::structure_norm::{math, types};

impl types::Host for State {}

macro_rules! lent {
    ($($name:ident = $function:ident($($value:ident)?);)*) => {
        $(
            fn $name(&mut self, x: f64 $(, $value: f64)?) -> f64 {
                x.$function($($value)?)
            }
        )*
    };
}

impl math::Host for State {
    lent! {
        exp = exp();
        exp_minus_one = exp_m1();
        exp2 = exp2();
        ln = ln();
        ln_one_plus = ln_1p();
        log2 = log2();
        log10 = log10();
        sin = sin();
        cos = cos();
        tan = tan();
        asin = asin();
        acos = acos();
        atan = atan();
        sinh = sinh();
        cosh = cosh();
        tanh = tanh();
        cube_root = cbrt();
        power = powf(y);
        atan2 = atan2(y);
        hypot = hypot(y);
    }
}
