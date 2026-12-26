# Loads

| ID | User action / model content | Expected result | Status | Test |
|---|---|---|---|---|
| L01 | Nodal force or moment | Six global components are applied to the selected case | Works | `fixed_portal_under_a_horizontal_force` |
| L02 | Uniform distributed member load | Consistent nodal loads and fixed-end forces in global XYZ | Works | `simply_supported_beam_under_uniform_load_matches_classic_solution` |
| L03 | Self weight | Vertical distributed load from density, area and case factor | Works | `self_weight_is_distributed_and_reacted_by_supports` |
| L04 | Uniform temperature change | Axial thermal strain alpha × deltaT: warmed, a member grows by αΔT·L or, held, is compressed by EA·αΔT with its reduced stiffness | Works | `pinned_portal_with_a_heated_beam`, `a_warmed_member_grows_or_pushes`, `temperature_on_a_member_of_reduced_stiffness` |
| L05 | Thermal gradient | Curvature α·gradient/depth; positive when the face towards local +z is the warmer | Works | `thermal_gradient_produces_the_expected_fixed_end_moments`, `a_thermal_gradient_bows_a_free_beam_towards_its_warm_face` |
| L06 | Multiple load cases | Each result is associated with its case | Works | `load_combination_is_a_linear_superposition` |
| L07 | Surface load on slabs | Normal pressure uses integrated shape-function tributary areas | Works | `surface_pressure_is_shared_by_triangle_nodes`, `quadrilateral_pressure_uses_consistent_shape_loads` |
| L08 | Trapezoidal member load | Global and local linear loads produce consistent reactions and cubic moment diagrams; on a fixed beam a triangle gives qL²/30 and qL²/20 | Works | `global_trapezoidal_load_has_expected_reactions_and_diagram`, `local_trapezoidal_load_has_expected_reactions_and_diagram`, `a_fixed_beam_leans_on_the_heavier_end` |
| L08b | Piecewise-linear member force load | Ordered intermediate points at fractional member stations define linear segments without splitting geometry. Gauss integration on every segment produces exact consistent nodal loads; analytical `∫q dx` and `∫x·q dx` terms recover diagrams. Symmetric triangle and plateau trapezoid match hand-calculated reactions and midspan moments, and the closed forms of the fixed beam; invalid point order is rejected | Works for global/local force components | `symmetric_piecewise_triangle_has_expected_reactions_and_diagram`, `symmetric_piecewise_trapezoid_has_expected_reactions_and_diagram`, `a_piecewise_load_holds_a_fixed_beam`, `piecewise_load_rejects_unsorted_points` |
| L09 | Shell self weight | Area × thickness × density × g uses integrated shape-function tributary areas | Works | `shell_self_weight_uses_area_thickness_and_density`, `quadrilateral_self_weight_uses_consistent_shape_loads` |
| L10 | Uniform shell temperature | Thermal membrane forces are E·t·α·ΔT/(1 − ν) in both directions when the plate is held, with Gauss-Jacobian integration; recovered forces exclude the thermal part | Works | `uniform_shell_temperature_is_removed_from_recovered_forces`, `quadrilateral_temperature_uses_gauss_jacobian_weights`, `a_held_plate_is_compressed_by_the_whole_biaxial_resultant`, `a_free_plate_stretches_without_any_force` |
| L11 | Trapezoidal load on shell edges | Global and local edge loads use linear resultants, selected-edge nodes and edge orientation | Works | `global_shell_edge_load_is_shared_by_edge_nodes`, `local_shell_edge_load_is_shared_by_edge_nodes`, `triangular_edge_load_uses_the_selected_edge`, `quadrilateral_edge_load_uses_the_selected_edge` |
| L12 | Prescribed support displacement or rotation | Constrained values produce free-DOF equilibrium, reactions and rigid-link motion in the selected case | Works | `fixed_beam_settlement_matches_stiffness_end_forces`, `support_rotation_propagates_through_a_rigid_body`, `settlement_on_a_free_dof_returns_a_typed_error` |
| L13 | Pre-deformation of truss members | Percentage pre-deformation in the selected case; positive means tension, with N = EAε₀ when restrained and free shortening when unrestrained | Works | `positive_prestrain_produces_tension_in_a_fixed_truss`, `free_truss_shortens_without_axial_force` |
| L14 | Uniform or trapezoidal distributed torsion | Consistent end couples and a quadratic internal-torsion diagram | Works | `trapezoidal_torsion_matches_consistent_couples_and_diagram` |
| L15 | Global or local distributed bending moments | Hermite-consistent end forces/couples and internal-force sampling | Works | `local_uniform_distributed_moment_matches_hermite_loads`, `global_trapezoidal_distributed_moment_matches_hermite_loads` |
| L17 | One-way load on a planar rectangular or trapezoidal floor | Vertical pressure uses the real local X/Y span, floor rotation and half-span tributary width on the two supporting members perpendicular to the span; total generated force equals pressure × exact polygon area. Reapplication replaces only floor-generated loads and preserves manual loads. A completely isolated floor master with no loads, mass, springs or foundation is excluded from structural DOFs; connected or loaded masters and ordinary orphan nodes remain subject to stability errors. General polygons and isotropic distribution are not implied | Works for convex quadrilaterals with two real supporting sides perpendicular to span | `one_way_x_load_matches_tributary_width_and_is_idempotent`, `changing_span_replaces_only_generated_loads_and_preserves_resultant`, `rotated_rectangle_uses_its_local_span_axes`, `trapezoidal_floor_matches_exact_area_and_support_resultants`, `invalid_floor_does_not_change_existing_loads`, `isolated_floor_master_is_nonstructural_only_without_model_data` |
| L18 | Isotropic load on a rectangular floor | Corner-bisector tributary widths generate exact piecewise-linear triangular/trapezoidal loads on all four supporting sides, including the central plateau on long sides. Local intensity, total pressure × area, seismic weight, display sampling and persistent idempotent regeneration follow the same profile without splitting members | Works | `isotropic_rectangle_uses_corner_tributary_areas_and_preserves_resultant`, `isotropic_square_uses_equal_edge_loads`, `symmetric_piecewise_triangle_has_expected_reactions_and_diagram`, `symmetric_piecewise_trapezoid_has_expected_reactions_and_diagram` |
| L19 | Zones of the snow and of the wind, exposure category | Ids that the selected code lists with their names (`snow_zones`, `wind_zones`, `wind_terrains`); one it does not list is refused by its id. | Works | `a_module_of_any_country_lists_its_own_zones`, `the_terrain_is_one_of_the_module` |
| L20 | Snow by the Italian annex of EN 1991-1-3 | Ground load by zone and altitude up to 1500 m, Ce 0.9/1.0/1.1, μ1 of one pitch from 0.8; Ct is 1 in the edition of 2012, 1 to 1.2 in the draft of 2024. In the draft the altitude term is missing in the text: refused above 200 m. The larger μ1 that the draft recommends for roofs beyond 50 m of equivalent size is not applied | Works | `snow_by_hand` |
| L21 | Wind by the Italian annex of EN 1991-1-4 | Base velocity by zone and altitude, probability factor from the return period (5 to 1000 years in 2012), exposure by category, air 1.25 kg/m³, the height of the building as reference height. The pressure coefficients of the walls are the given ones; the tables of EN 1991-1-4, and so the roofs and the internal pressure, are refused by name | Works for given coefficients | `wind_velocity_by_hand`, `wind_pressure_takes_only_given_coefficients` |
| L22 | Load cases put in another order or taken away | `arrange_load_cases`: loads, combinations, alternatives, limit states, floors, snow, wind, nonlinear analyses and the actions of the seismic analysis go on naming the same case. What a case taken away had goes with it and is named; snow, wind, floors and nonlinear analyses that had it are refused until they are given another. A wrong order changes nothing | Works | `tests/load_cases.rs` |
| L23 | Roofs that carry snow | Those at the top of the model on whose slope the shape coefficient of the code is not zero: with NTC 2018 up to 60°, and beyond it where the snow cannot slide (tab. 3.4.II). The pressure of the code is vertical, on the horizontal projection. A silent code is refused by name | Works | `the_code_says_which_slopes_carry_snow`, `walls_get_no_snow_and_sloped_roofs_get_qs_on_the_horizontal_projection` |
| L24 | Parts of a roof under the wind | Slope of the flat roofs, depth of the windward strip, limits of pitches and canopies, zones of the vaults and lower zone of the towers are of the code (`WindRoofRules`): NTC 2018 has those of Circolare 7/2019 §C3.3.8. With a silent code the walls of a rectangular plan keep their side and the roofs wait for the user, with the reason beside them | Works | `the_limits_of_the_roofs_are_those_of_the_code`, `the_zones_of_vaults_canopies_and_towers_are_those_of_the_code`, `roofs_on_which_the_code_is_silent_wait_for_the_user` |

## Parameter checklist

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| FX, FY, FZ | N | 0 | Finite values | Works |
| MX, MY, MZ | N·m | 0 | Finite values | Works |
| qX, qY, qZ | N/m | 0 | Finite values | Works |
| Self-weight factor | — | 1 | Finite values | Works |
| Uniform deltaT | K | 0 | Finite values | Works |
| Thermal gradient | K | 0 | Finite values | Works |
| Section depth for gradient | m | 1 in the test bench | Finite, > 0 when gradient is nonzero | Works |
| End load qX1, qY1, qZ1 | N/m | Same as start | Finite values | Works |
| Local start/end load LX/LY/LZ | N/m | 0 | Finite values | Works |
| Intermediate global/local force points | fraction, N/m | None | Strictly increasing fractions in (0, 1), finite forces | Works |
| Normal pressure | N/m² | 0 | Finite values | Works |
| Uniform shell temperature | K | 0 | Finite values | Works |
| Edge start/end load | N/m | 0 | Finite values | Works |
| Settlement UX/UY/UZ | m | 0 | Finite; only constrained DOFs | Works |
| Settlement RX/RY/RZ | rad | 0 | Finite; only constrained DOFs | Works |
| Settlement case and node | index | Active case and selected node | Existing case and node | Works |
| Truss pre-deformation | % | 0 | Finite; positive means tension; truss members only | Works |
| Distributed torsion T0/T1 | N·m/m | 0 / same as start | Finite values | Works |
| Distributed moments MX/MY/MZ, start/end | N·m/m | 0 / same as start | Finite values; global or local; the end forces balance the whole applied moment | Works |
| Point-load station | m | 0 | Finite, 0…member length | Works |
| Point force FX/FY/FZ | N | 0 | Finite values; global or local | Works |
| Point couple MX/MY/MZ | N·m | 0 | Finite values; global or local | Works |
| Floor pressure | N/m² | 0 | Finite values; vertical positive/negative | Works |
| Floor span direction | enum | X | X, Y or Isotropic; one-way supporting members perpendicular to span | Works |
| Floor geometry | nodes | Four ordered corners | Planar convex quadrilateral with two supporting sides perpendicular to span; exact area and resultant validated | Works |
| Isolated floor master | node | Non-structural geometric reference | Excluded only without structural connections, loads, mass, springs or foundations | Works |
