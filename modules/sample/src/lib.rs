// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The code of invented numbers as a module loaded at run time.

type Code = bimopen_structure_norm_module::Module<bimopen_structure_norm_sample::SampleCode>;

bimopen_structure_norm_module::export_norm!(Code with_types_in bimopen_structure_norm_module);
