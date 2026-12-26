# Results

| ID | User action / model content | Expected result | Status | Test |
|---|---|---|---|---|
| R01 | Node displacement query | UX…RZ in m and rad | Works | `cantilever_tip_deflection_matches_euler_bernoulli_formula` |
| R02 | Support reaction query | Six global components in N and N·m | Works | `fixed_portal_under_a_horizontal_force` |
| R03 | Member end forces | Twelve local force and moment components | Works | `fixed_portal_under_a_uniform_load` |
| R04 | Internal-force sampling | N, Vy, Vz, T, My and Mz at a valid member station; My is positive when it compresses the +z side, Mz when it compresses the +y side | Works | `member_forces_can_be_sampled_along_the_axis`, `a_fixed_beam_has_the_same_moment_diagram_in_both_planes` |
| R05 | Maximum translation | Euclidean maximum across all nodes | Works | `load_combination_is_a_linear_superposition` |
| R06 | Envelopes across cases and combinations | Minimum and maximum for each result component | Works | `envelopes_cover_cases_and_combinations`, `envelopes_include_shell_resultants` |
| R08 | Graphical N, T and M diagrams | Sampled diagrams along the selected member | Works | `member_forces_can_be_sampled_along_the_axis` |
| R09 | Membrane resultants | F11, F22 and F12 in N/m for triangular and quadrilateral shells | Works | `triangular_membrane_matches_plane_stress_constitutive_law`, `quadrilateral_membrane_matches_isoparametric_constitutive_law` |
| R10 | T3 and Q4 plate moments and transverse shear | M11, M22, M12, V13 and V23; a positive moment pulls the face at z− (the bottom of a slab drawn counter-clockwise from above) | Works | `a_sagging_slab_asks_for_its_bottom_steel`, `triangular_plate_shear_follows_mindlin_constitutive_law`, `quadrilateral_plate_shear_follows_mindlin_constitutive_law` |

## Parameter checklist

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Node/member index | index | None | Existing object | Works |
| Member station | m | None | 0 <= x <= member length | Works |
| Deformation scale | — | Automatic | Finite, > 0 | Works |
| Diagram stations | count | 21 | >= 2 | Works |
