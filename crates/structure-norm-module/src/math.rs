// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The elementary functions of a module are those of the host: the names that the compiler calls are defined here before those of the
//! library of the target, whose last bit can be another.

use crate::bimopen::structure_norm::math;

macro_rules! from_the_host {
    ($($symbol:ident = $function:ident($($value:ident),*);)*) => {
        $(
            #[unsafe(no_mangle)]
            extern "C" fn $symbol($($value: f64),*) -> f64 {
                math::$function($($value),*)
            }
        )*
    };
}

from_the_host! {
    exp = exp(x);
    expm1 = exp_minus_one(x);
    exp2 = exp2(x);
    log = ln(x);
    log1p = ln_one_plus(x);
    log2 = log2(x);
    log10 = log10(x);
    sin = sin(x);
    cos = cos(x);
    tan = tan(x);
    asin = asin(x);
    acos = acos(x);
    atan = atan(x);
    sinh = sinh(x);
    cosh = cosh(x);
    tanh = tanh(x);
    cbrt = cube_root(x);
    pow = power(x, y);
    atan2 = atan2(x, y);
    hypot = hypot(x, y);
}
