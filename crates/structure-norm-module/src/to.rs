// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! From a type of the API to that of the bindings and back; the passages of each type are written from the sources.

pub trait To<T> {
    fn to(self) -> T;
}

macro_rules! same {
    ($($kind:ty),*) => {
        $(impl To<$kind> for $kind {
            fn to(self) -> $kind {
                self
            }
        })*
    };
}
same!(f64, bool, u8, u32, u64, i32, String, ());

impl To<u64> for usize {
    fn to(self) -> u64 {
        self as u64
    }
}

/// A count beyond the memory of the reader is as great as it can be.
impl To<usize> for u64 {
    fn to(self) -> usize {
        self.try_into().unwrap_or(usize::MAX)
    }
}

impl<A: To<B>, B> To<Vec<B>> for Vec<A> {
    fn to(self) -> Vec<B> {
        self.into_iter().map(To::to).collect()
    }
}

impl<A: To<B>, B> To<Option<B>> for Option<A> {
    fn to(self) -> Option<B> {
        self.map(To::to)
    }
}

impl<A: To<B>, B, E: To<F>, F> To<Result<B, F>> for Result<A, E> {
    fn to(self) -> Result<B, F> {
        self.map(To::to).map_err(To::to)
    }
}

macro_rules! arrays {
    ($($count:literal: $a:ident $(, $b:ident)*;)*) => {
        $(
            impl<A: To<B>, B> To<(arrays!($a B) $(, arrays!($b B))*)> for [A; $count] {
                fn to(self) -> (arrays!($a B) $(, arrays!($b B))*) {
                    self.map(To::to).into()
                }
            }

            impl<A: To<B>, B> To<[B; $count]> for (arrays!($a A) $(, arrays!($b A))*) {
                fn to(self) -> [B; $count] {
                    <[A; $count]>::from(self).map(To::to)
                }
            }
        )*
    };
    ($place:ident $kind:ident) => { $kind };
}
arrays! {
    2: a, b;
    3: a, b, c;
    4: a, b, c, d;
    5: a, b, c, d, e;
    6: a, b, c, d, e, f;
}
