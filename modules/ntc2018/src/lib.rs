// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! NTC 2018 as a module loaded at run time.

type Code = bimopen_structure_norm_module::Module<bimopen_structure_norm_ntc2018::Ntc2018>;

bimopen_structure_norm_module::export_norm!(Code with_types_in bimopen_structure_norm_module);
