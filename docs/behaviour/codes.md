# Codes of practice loaded at run time

A code of practice is compiled in, or loaded from a WebAssembly component for the interface `crates/structure-norm-module/wit/norm.wit`. The interface is written from the sources of `structure-norm-api`, whose `NORM_API_VERSION` is its version; the test `interface` of that crate keeps them equal: after a change of the rules it fails and names a folder with the new files, to be copied over `crates`; nothing else is written by hand.

| ID | User action / model content | Expected result | Status | Test |
|---|---|---|---|---|
| NM01 | A module is loaded with `LoadedNorm::load` and registered | It is in the same registry as the compiled ones, by its own id | Works | `a_loaded_code_is_registered_as_a_compiled_one` |
| NM02 | NTC 2018 loaded against NTC 2018 compiled in | The same reports and designs of whole buildings to the last bit, and the same answers on sweeps of the rules with powers, logarithms and angles: a module takes the elementary functions from the host | Works | `the_reports_of_the_loaded_module_are_the_same_to_the_last_bit`, `the_elementary_functions_are_the_same_to_the_last_bit` |
| NM03 | A module leaves a subject out | "Not covered by the code", as for a compiled one | Works | `a_subject_left_out_is_not_covered` |
| NM04 | A module panics, never ends, takes too much memory or asks for files, network, clock, random numbers or environment | That answer is refused with the name of the module and the reason, and the check is not verified; the next answers are given. The steps are counted, not timed: the same end on every machine | Works | `a_module_that_fails_is_refused_by_name_and_goes_on_answering` |
| NM05 | A file that is not a module, or one for another version of the interface | Not loaded, with the reason | Works | `what_is_not_a_module_of_this_version_is_not_loaded` |
| NM06 | A code of invented numbers, `modules/sample`, checks whole buildings | Its own numbers and clauses are in the report, and what it does not write is not verified | Works | `an_invented_code_gives_its_own_numbers_and_leaves_the_rest_open` |
| NM07 | `bimopen-structure-cli --code <file>` | The project is checked with the code of the file, spectra included, whatever code it names; a file that cannot be read, is no code, is of another version or repeats a code of the program ends the command with a sentence that names it, in the language of the program; the reason after it is in English | Works | `the_code_of_a_file_checks_the_project`, `a_wrong_file_is_refused_in_words` |

A module is a crate with the target `wasm32-wasip2`, a type with `NormPlugin` and `Default`, and the line that exports it: see `modules/sample`. The lists of a code (zones, classes) are read once, when it is loaded. `cargo run --release -p bimopen-structure-norm-host --example speed -- <component>` compares the times.

## Answers on a new masonry

Of `MasonryRules` and `SeismicRules`; a code that leaves one out has what follows from it not verified, by name.

| Answer | What it gives | Without it |
|---|---|---|
| `masonry_mean_shear_strength` | Mean strength of a new masonry from the characteristic one | No hinges for a new masonry |
| `masonry_reinforced_section`, `masonry_reinforced_shear` | Strains, depth of the stress block and factor of the bars; shear with its bars | No bending or shear of a wall with bars |
| `masonry_reinforcement_detailing` | Least and greatest bars, each with its clause | No rows of the bars |
| `overstrength_factor` for `CapacityProtected::MasonryWallShear` | Overstrength of the shear by capacity | No shear by capacity |
| `masonry_behaviour` | Greatest αu/α1 without a nonlinear analysis; refuses a q0 or an αu/α1 that the building cannot have, with or without capacity design | q0 is not verified |
| `masonry_beside` | Greatest q of another structure with the masonry; refused where a linear analysis is not admitted | q is not verified |
| `structure_behaviour`, `existing_behaviour` | The same for the structures that are not of masonry, new and existing | q0 is not verified |
| `secondary_members` | Greatest share of the secondary elements in the stiffness; ratio of the displacements they follow to those of the design earthquake | Their share is not verified and their weight stays undisplaced, by name |
| `masonry_confined_section` | Section of a confined masonry; a refusal says which text is missing. No check reads the values yet | Refused in any case |
| `masonry_curve_rule`, `masonry_curve_limit` | How the capacity curve is read, and what a limit state admits on it, `drift` included | No capacity of a building of masonry |
| `pushover_forces` for a `PushoverBuilding` | The principal forces by the kind of building, its mode and its mass | The pushover is not run |
