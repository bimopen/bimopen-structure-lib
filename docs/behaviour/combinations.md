# Load combinations

| ID | User action / model content | Expected result | Status | Test |
|---|---|---|---|---|
| C01 | Linear combination of solved cases | Displacements, reactions and member forces are superposed | Works | `load_combination_is_a_linear_superposition` |
| C02 | Empty or non-finite combination | Typed error | Works | `empty_and_non_finite_combinations_return_typed_errors`, `invalid_code_coefficients_return_a_typed_error` |
| C03 | Results from incompatible models | Typed error | Works | `incompatible_result_models_return_a_typed_error` |
| C04 | NTC ultimate and serviceability combinations | The NTC 2018 plugin supplies fundamental, characteristic, frequent, quasi-permanent and seismic rules with documented STR/A1 gamma and psi data | Works | `ntc_combinations_match_hand_calculated_reactions`, `ntc_favourable_and_prestress_factors_match_hand_calculation` |
| C05 | Seismic combinations, NTC 2018 [2.5.5] and [7.3.10] | G1 + G2 + P + E + Σψ2·Q with 1.00/0.30/0.30 in every permutation and sign, 32 without and 96 with the vertical component; the variable loads that help are left out in further combinations | Works | `the_directional_rule_has_every_permutation_and_sign`, `permanent_loads_are_whole_and_variable_ones_quasi_permanent_or_absent` |
| C06 | Seismic demand from model, spectra and load categories (`seismic_demand`) | Lateral forces become combinations of signed cases; the response spectrum gives, at every section, its greatest components with every combination of the signs of N, My and Mz | Works | `the_spectrum_reaches_the_columns_with_every_pair_of_signs`, `lateral_forces_become_combinations_that_the_checks_can_run` |
| C07 | What the seismic demand does not cover | Listed as issues: participating mass below that of the code (NTC 2018: 85 %), a mode that can be due left out (more than 5 % missing while the last three still carry 5 %), lateral forces not allowed, θ that asks for a nonlinear analysis, a code that gives no limit for these three, missing limit state, isolators, hinges with a linear method, time history; of the pushover: θ of 0.1 or more, vertical component, torsionally flexible plan, no curve or no collapse, an edge of the plan that goes back, a turret left out, a section without a law for its hinges or with that of its weaker sense, an axial force far from that of its law, missing SLC | Works | `what_is_not_covered_is_said`, `what_the_pushover_cannot_do_is_said`, `limits_that_the_code_does_not_give_are_not_verified`, `one_mode_of_two_does_not_carry_the_mass`, `a_mode_above_five_per_cent_may_be_left_out_even_with_the_whole_85` |
| C08 | Load cases that are alternatives, as the states of the wind or of the snow | `exclusive_cases` of the model gives them a group; `code_combinations` and `gravity_combinations` take one case of each group at a time, in every choice, and of alternative vertical loads the heaviest gives the seismic masses; the names of the seismic combinations, those of the pushover included, say which | Works | `exclusive_cases_enter_the_combinations_one_at_a_time`, `alternative_loads_enter_the_seismic_combination_one_at_a_time`, `the_heavier_of_two_alternative_loads_gives_the_masses`, `the_heavier_of_two_alternative_loads_gives_the_masses_of_the_runs` |
| C09 | Combination written by hand that adds two cases of a group | Refused by the validation, by the solution and by the member forces | Works | `the_sum_of_exclusive_cases_is_refused` |
| C10 | Alternatives saved, and blocks | They are read back as written; a block brings its groups | Works | `exclusive_cases_are_written_and_read_back`, `a_block_brings_its_exclusive_cases` |
| C11 | Combinations of another code | Its own factors, or a refusal by name | Works | `the_saved_id_chooses_the_module_and_its_numbers`, `the_leading_load_of_an_accidental_combination_is_the_choice_of_a_country`, `the_prestress_has_its_partial_factor_in_the_fundamental_combination_alone` |

## Combination rules

What multiplies each action is asked to the code of the project (`CombinationRules::action_factor`); the core keeps the terms, the exclusive cases and the names. A code that does not write a combination is refused by name. The rules below are those of NTC 2018 and of the Eurocodes with expression 6.10. Beside an accidental action the Eurocodes leave to each country ψ1 or ψ2 for the leading load: the Italian annex takes ψ2, the general part refuses.

The selected variable action is leading. Other variable actions are accompanying. A zero leading selection chooses the first variable action. Favourable and unfavourable partial factors are explicit for each action. Normative plugins provide those factors through the versioned registry; a project keeps the id of the selected plugin. An id without a module is refused by its name and stays in the file (`the_saved_id_chooses_the_module_and_its_numbers`, `an_unknown_id_is_refused_by_name_and_kept`).

- Fundamental: factored permanent actions and prestress plus the factored leading variable and `gamma × psi0` accompanying variables.
- Characteristic: unfactored permanent actions, the leading variable and `psi0` accompanying variables.
- Frequent: unfactored permanent actions, `psi1` leading variable and `psi2` accompanying variables.
- Quasi-permanent: unfactored permanent actions and `psi2` for every variable.
- Seismic: seismic action, unfactored permanent actions and `psi2` for every variable.
- Accidental: accidental action, unfactored permanent actions and `psi2` for every variable.

## NTC 2018 STR/A1 coefficient checklist

| Parameter | Unfavourable | Favourable | Status | Verification |
|---|---:|---:|---|---|
| gamma G1, structural permanent | 1.3 | 1.0 | Works | Hand-calculated fundamental and favourable cases |
| gamma G2, non-structural permanent | 1.5 | 0.8 | Works | Hand-calculated fundamental and favourable cases |
| gamma Q, variable | 1.5 | 0.0 | Works | Hand-calculated fundamental and favourable cases |
| gamma P, prestress | 1.0 | 1.0 | Works | `ntc_favourable_and_prestress_factors_match_hand_calculation` |

The implemented fundamental preset is STR/A1. EQU and geotechnical A2 factor sets are not implied by this preset.

## Italian annex of EN 1990, STR, expression 6.10

Two modules: `en.eurocode.it`, the annex of 2012 in force, and `en.eurocode.it.draft-2024`, a draft not in force and named so. Test: `partial_factors_are_those_of_the_annex`.

| Parameter | Unfavourable | Favourable, 2012 | Favourable, draft |
|---|---:|---:|---:|
| gamma G1 | 1.3 | 1.0 | 1.0 |
| gamma G2 | 1.5 | 0.0 | 0.8 |
| gamma Q | 1.5 | 0.0 | 0.0 |
| gamma P | 1.0 | 1.0 | 1.0 |

The psi coefficients are those of the table below in both editions.

## Psi coefficient checklist

| Action dataset | psi0 | psi1 | psi2 | Status |
|---|---:|---:|---:|---|
| A residential | 0.7 | 0.5 | 0.3 | Works |
| B offices | 0.7 | 0.5 | 0.3 | Works |
| C gathering | 0.7 | 0.7 | 0.6 | Works |
| D shopping | 0.7 | 0.7 | 0.6 | Works |
| E storage | 1.0 | 0.9 | 0.8 | Works |
| F light vehicles | 0.7 | 0.7 | 0.6 | Works |
| G heavy vehicles | 0.7 | 0.5 | 0.3 | Works |
| H roofs | 0.0 | 0.0 | 0.0 | Works |
| Wind | 0.6 | 0.2 | 0.0 | Works |
| Snow at or below 1000 m | 0.5 | 0.2 | 0.0 | Works |
| Snow above 1000 m | 0.7 | 0.5 | 0.2 | Works |
| Other action or national annex | Finite input, 0…1 | Finite input, 0…1 | Finite input, 0…1 | Works |

## General parameter checklist

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Combination name | text | None | Runtime name | Works |
| Case index | index | None | Existing solved case | Works |
| Linear factor | — | None | Finite value | Works |
| Leading action | action index | First variable | Existing variable action | Works |
| NTC gamma coefficients | — | STR/A1 table above | Documented preset | Works |
| Eurocode gamma coefficients | — | Supplied data | Finite, >= 0 | Works |
| psi0, psi1, psi2 | — | Supplied data | Finite, 0…1 | Works |
| Favourable action flag | boolean | false | true or false | Works |
| Accidental action factor | — | 1 in accidental rule, 0 otherwise | Unit factor supplied by NTC/Eurocode plugins | Works |

## Seismic demand

The forces combined with the complete quadratic combination have no sign. At a section each component is the greatest of the directional combinations, and the components are taken as simultaneous: this is conservative, because their greatest values do not occur together. The shears and the torque take the sign that adds to the vertical loads and, in further states, the opposite one. Loads that help are left out component by component. With lateral forces every combination is an equilibrium solution and nothing of this is needed.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Limit states | — | None | SLV for strength; SLD for the drift, SLO for the usage classes III and IV, which also want strength at the SLD (`SeismicRules::strength_due`, NTC 2018 table 7.3.III); a code that does not say leaves the strength open by name | Works |
| q of the spectra | — | None | 1 at the SLO, 1…1.5 at the SLD, 1.5 for the vertical component at the SLV | Works |
| Accidental eccentricity | — | 0.05 | Finite, >= 0; times the side of the bounding box of the plan, never less than the mean dimension of §7.2.6 | Works |
| Vertical component | — | From the members: spans above 20 m, cantilevers above 4 m, floating columns, prestress | Only with ag >= 0.15 g; spans of slabs, thrusting structures and suspended floors have to be declared | Works |
| Participating mass | — | — | Total over 85 % in each direction; the total includes the mass of the members at the supports, on the safe side | Works |
