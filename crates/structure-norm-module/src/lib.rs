// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! What turns a code of practice, a type with `NormPlugin` and `Default`, into a module loaded at run time:
//!
//! ```ignore
//! type Code = bimopen_structure_norm_module::Module<MyCode>;
//! bimopen_structure_norm_module::export_norm!(Code with_types_in bimopen_structure_norm_module);
//! ```
//!
//! The crate is a `cdylib` for the target `wasm32-wasip2`. A module has no files, network, clock or random numbers: asking for one, as
//! `HashMap` does, stops it, and the check stays not verified.

use bimopen_structure_norm_api::NormPlugin;
use std::marker::PhantomData;

wit_bindgen::generate!({
    path: "wit",
    world: "norm",
    pub_export_macro: true,
    export_macro_name: "export_norm",
    default_bindings_module: "bimopen_structure_norm_module",
});

use bimopen::structure_norm::types as wit;

#[cfg(target_arch = "wasm32")]
mod math;
#[allow(clippy::useless_conversion)]
#[rustfmt::skip]
mod passages;
#[allow(clippy::let_and_return)]
#[rustfmt::skip]
mod subjects;
mod to;

use to::To;

/// The functions of the interface file, answered by a code of practice.
pub struct Module<N>(PhantomData<N>)
where
    N: NormPlugin + Default;
