# Section checks

| ID | User action / model content | Expected result | Status | Test |
|---|---|---|---|---|
| V01 | Isolated prismatic column | Euler critical load and load multiplier | Works | `a_cantilever_column_buckles_at_half_pi`, `a_fixed_pinned_column_buckles_at_the_first_root_of_tan_x_equals_x`, `a_pinned_column_buckles_at_pi`, `a_column_fixed_at_both_ends_buckles_at_two_pi` |
| V02a | Rectangular reinforced-concrete section at ULS | N-M failure domain from plane strains, parabola-rectangle concrete and elastoplastic steel; demand/capacity ratio | Works | `rc_uniform_compression_matches_hand_capacity`, `rc_flexural_domain_point_matches_parabola_rectangle_hand_calculation` |
| V02b | Reinforced-concrete member with transverse reinforcement at ULS | Minimum of stirrup and concrete-strut shear resistance, axial compression coefficient and moment shift | Works | `rc_shear_stirrup_capacity_matches_hand_calculation`, `rc_shear_concrete_capacity_includes_axial_compression`, `inclined_stirrups_follow_the_truss_formula` |
| V02c | Solid rectangular reinforced-concrete section in torsion at ULS | Equivalent closed wall; minimum of concrete, stirrup and longitudinal resistance; required reinforcement | Works | `rc_torsion_concrete_capacity_matches_hand_calculation`, `rc_torsion_stirrups_and_required_areas_match_hand_calculation`, `rc_torsion_longitudinal_capacity_matches_hand_calculation` |
| V02d | Combined shear and torsion | abs(TEd)/TRcd + abs(VEd)/VRcd <= 1 with the same cot(theta), plus individual steel checks | Works | `shear_torsion_interaction_matches_hand_calculation`, `excessive_combined_concrete_demand_fails`, `shear_and_torsion_require_the_same_strut_angle` |
| V02e | RC wall or column in a seismic combination | Maximum axial compression from ductility class and element type; not for beams nor under other combinations | Works | `seismic_compression_only_for_columns_under_the_earthquake`, `seismic_axial_limits_match_all_hand_calculated_coefficients`, `axial_demand_above_the_seismic_limit_fails` |
| V02f | Rectangular RC section in bending at SLS | Elastic cracked-section neutral axis and material stresses with characteristic and quasi-permanent limits | Works | `cracked_section_stresses_match_hand_calculation`, `quasi_permanent_uses_only_the_concrete_limit`, `negative_bending_uses_the_opposite_compressed_edge` |
| V02g | Reinforced-concrete member under cyclic shear | Axial/concrete/transverse contributions, primary/secondary gamma, plastic-ductility reduction and shear utilization | Works; above mu_pl = 0.5 the report adds a line with the resistance of the other reading of the clause, see the checklist | `cyclic_shear_matches_hand_calculation`, `cyclic_shear_secondary_element_uses_unit_gamma`, `cyclic_shear_caps_ductility_reduction`, `cyclic_shear_says_what_the_bound_of_five_would_give`, `a_doubtful_print_is_told_once_beside_the_printed_value`, `cyclic_shear_validates_neutral_axis_and_ratio` |
| V02h | Prismatic rectangular RC member in bending at SLS | Interpolated gross/cracked curvature and deflection integration over equal segments, including initial rotation and tension stiffening | Works | `uncracked_cantilever_matches_gross_section_hand_calculation`, `cracked_interpolation_and_duration_coefficient_match_hand_calculation`, `simply_supported_beam_deflection_matches_analytical_integration`, `invalid_deformation_data_returns_a_typed_error` |
| V02i | RC cracking at SLS | Effective concrete area, maximum crack spacing, tension-stiffening strain difference, crack width and all environmental limit-state combinations | Works | `effective_concrete_spacing_and_minimum_strain_match_hand_calculation`, `tension_stiffening_and_bar_coefficients_match_hand_calculation`, `environmental_table_covers_every_limit_state`, `width_decompression_and_formation_failures_are_independent`, `invalid_effective_geometry_returns_a_typed_error` |
| V02j | Isolated slender rectangular RC column at ULS | Slenderness limit, equivalent end moment, nominal-curvature second-order amplification, geometric imperfection and final N-M section check; in the report both planes, with the axial force of the analysis, and the worse one | Works | `columns_buckle_in_the_plane_that_resists_less_under_the_force_of_the_analysis`, `stocky_column_skips_second_order_and_keeps_imperfection`, `nominal_curvature_amplification_matches_hand_calculation`, `double_curvature_uses_equivalent_moment_lower_bound`, `curvature_factors_respect_their_caps`, `invalid_stability_data_returns_a_typed_error` |
| V02 | Reinforced-concrete member with stirrups and bent bars at ULS | Truss-formula capacities summed; bent-bar contribution limited to 50% of shear demand | Works | `bent_bars_match_hand_capacity_and_sum_with_stirrups`, `bent_bars_are_limited_to_half_the_shear_demand`, `invalid_bent_bar_angle_returns_a_typed_error` |
| V02k | Longitudinal bars and stirrups of a RC beam, column or dissipative wall | One entry per rule of NTC 2018 §4.1.6 and §7.4.6 with what is there, the limit, the clause and the utilization; no bars or stirrups is a failed rule; data a rule lacks are listed, not skipped; the report shows every rule not met, or the nearest to its limit | Works | `beam_under_gravity_follows_chapter_four_alone`, `dissipative_beam_limits_depend_on_the_class`, `dissipative_column_limits_depend_on_the_class`, `data_missing_in_a_dissipative_column_are_declared`, `beam_at_a_column`, `flat_beam_stays_near_the_column`, `least_confinement_depends_on_the_place_of_the_column`, `wall_minimum_reinforcement_and_thickness`, `every_rule_that_is_not_met_has_its_entry`, `structures_that_do_not_dissipate_follow_chapter_four` |
| V02l | Compressed RC column with little or no moment | Moments with the least eccentricity max(l0/200, 20 mm) of NTC 2018 §4.1.2.3.4.2, one axis at a time; in the report only when it asks for more than the analysis | Works | `compressed_column_takes_a_least_eccentricity_about_one_axis_at_a_time`, `compressed_columns_take_the_least_eccentricity` |
| V02p | Base of a ground-floor column of a dissipative structure under the earthquake | Bent by no less than Mc,Rd of the section at its top, one direction at a time, NTC 2018 §7.4.4.2.1; the foot stands on a support or a foundation with no column or wall under it | Works | `the_base_of_ground_floor_columns_takes_the_capacity_of_the_top` |
| V02m | Shell strip hogging with no top bars | Failed check with zero resistance, at ULS and in service. In the report every reinforced-concrete shell is checked in bending, in shear across the thickness along the two directions of the mesh, without stirrups (NTC 2018 §4.1.2.3.5.1) and, where that is not enough, with the shear bars of the shell (§4.1.2.3.5.2, vertical, cot θ = 1), in service and in the punching of its zones, also under the seismic demand; without bars or service materials that shell alone stays open, and so does a shell of another material | Works; shear bars declared without diameter or spacing leave the shear open where the concrete is not enough; shells with wall reinforcement are checked as walls, V02r | `positive_shell_components_match_the_one_metre_rc_strip`, `hogging_without_top_bars_fails_at_service`, `tests/shell_report.rs` |
| V02q | Additional bars of a zone of a shell | Counted beside the mesh, on the face declared for them, in bending, shear and service where the zone covers the centre of the shell and the bars go on beyond it by their anchorage length; in punching at the column, spread on its width and 3d on each side (EN 1992-1-1 §6.4.4(1)), from the zone of the column alone. Different bars take the equivalent diameter, Circolare 2019 [C4.1.8]. Without a face, or oblique to the mesh, or too short, they are not counted and are in the list of what is not verified, each with its reason. `AnalysisModel::set_shell_zone_face` declares the face and refuses a zone that does not exist | Works; no command of the interface sets the face yet | `the_additional_bars_of_a_zone_are_counted_on_their_face`, `the_face_of_a_zone_is_set_or_refused`, `a_column_on_a_zone_is_checked_in_punching`, `additional_bars_equal_to_the_mesh_are_a_mesh_twice_as_close`, `different_bars_on_a_face_take_the_equivalent_diameter` |
| V02n | Confined column base or wall edge | α·ωwd against NTC 2018 [7.4.29] or [7.4.32]; a failure means the curvature-ductility check is due | Works | `stirrups_of_a_column_base`, `edge_of_a_wall_adds_the_web_bars`, `round_core`, `the_confinement_of_the_base_replaces_the_ductility_check_or_asks_for_it` |
| V02r | Wall drawn with shells that have wall reinforcement | The shells of one plane that fill a rectangle make a wall, each row of them a piece: N, V and M of the row, in balance with the loads whatever the mesh (saved results of before are solved again), also as magnitudes of the response spectrum, go through the checks of the wall members (V02o) with both meshes, the level bars outermost; the greatest moment and shear per metre across the thickness are taken along the whole row. N is that at mid-height of the row and M grows with V. Each shell is also checked along the level bars across the thickness and, in service, along both directions. The upright bars are counted where each shell of the row has them, half a spacing from where they change; of the level bars the row takes the thinnest and the greatest spacing, and the thickest for the limit on the diameter, and of the ties, when every shell gives them, the fewest a square metre. Left open by name: walls with holes or triangles, thickness, material or cover that change along a row, ties that are not given, bars of the confined zones, and confinement, ductility and sliding of a dissipative wall. Walls that meet at an angle do not count as flanges. The report says both limits in a line for each wall: N at mid-height and, where other walls meet it, flanges not counted | Works | `tests/shell_wall_report.rs`, `a_wall_of_shells_is_bent_by_the_spectrum_as_a_whole` |
| V02o | RC wall cut into members storey by storey | The whole wall gives hw, storeys, hcr, flange width, moved-up moments, design shear, ±50% axial force of weakly reinforced walls and the web shear input; shear across the thickness is carried without stirrups; a stack that cannot be followed is not verified. All this at the SLV of a dissipative structure; elsewhere (§7.4.1) the wall has the shear capacity of §4.1.2.3.5 like any member, with the forces of the analysis. Choices of this library where the code leaves room: γRd = 1.20 in CD"B" too, which the code declares and a note of the report tells, the greater q of the two directions, storeys measured floor to floor, ρl of the bars in tension and ρv of the web bars alone. The redesign raises horizontal bars, then vertical ones | Works | `a_wall_is_the_whole_stack_of_its_members`, `bending_demand_covers_the_analysis_and_moves_up`, `design_shear_by_kind_of_wall`, `weakly_reinforced_walls_breathe`, `tests/rc_wall_report.rs` |
| V02s | Sliding of an RC wall on its construction joints | Vid > VEd/2 of NTC 2018 §7.4.4.5.1 is asked of the squat walls alone, hw/lw ≤ 2 of the whole wall (§7.4.4.5), whatever MEd/(VEd·lw); the report and the redesign read hw, lw and the thickness from the model, and a length or a thickness given with the check that differs by more than 1 mm is named in the entry and not used; the entry says whether the bars are required; without hw the resistance is checked and that condition alone is not verified, by name | Works | `inclined_bars_are_due_by_the_height_of_the_wall_and_not_by_its_shear_ratio`, `the_share_of_the_inclined_bars_follows_the_height_over_the_length`, `the_sliding_plane_has_the_size_of_the_model` |
| V02t | Slabs and walls of shells by another code | The mesh, its bars and the equilibrium of the section are the core's; design moments and membrane forces with their twist and shear, the resistance without bars in tension, the diameter that stands for different bars, and the depth, ratios and width for punching are answers of `SlabRules`; which bars are poorly bonded is one answer for slabs and members, `DetailingRules::bar_well_bonded`. What the code does not cover leaves the shell not verified, or the bars of a zone not counted, by name | Works | `the_forces_of_a_mesh_are_those_of_the_code`, `a_shell_pressed_and_sheared_in_its_plane_is_bent_with_the_axial_force_of_the_code`, `a_face_without_bars_resists_what_the_code_gives_it`, `a_column_punches_the_slab_on_the_depth_and_the_bars_of_the_code`, `a_code_silent_on_slabs_leaves_them_not_verified_by_name` |
| V02u | Concrete columns and beams at a node, hierarchy | ΣMc against γRd·ΣMb along each axis of the column and along the beams oblique to it, each beam by its component; hinges axis by axis; columns of opposite senses summed by sense, the lesser with the beams; the head of the last floor left out, the last floor being the one above which no column of the model stands (readings of the model, `sources.md`) | Works | `hierarchy_compares_resisting_moments_and_not_those_of_the_analysis`, `a_beam_oblique_to_the_columns_bends_them_on_the_diagonal`, `the_head_of_a_column_is_compared_where_the_next_one_stands_out_of_line`, `columns_out_of_line_are_summed_by_the_sense_they_give_the_node`, `the_first_node_of_the_concrete_frame_by_hand` |
| V03a | Steel section elastic point check | N/My/Mz normal stress, resultant shear and von Mises equivalent stress versus fyk/gammaM0 | Works | `steel_axial_strength_matches_hand_calculation`, `steel_biaxial_bending_matches_hand_calculation`, `steel_von_mises_combines_normal_and_shear_stress` |
| V03b | Steel section plastic resistance | Plastic N/M/V capacities and reduced moments for shear ratio > 0.5 | Works | `plastic_axial_capacity_matches_hand_calculation`, `high_shear_reduces_plastic_moment_before_interaction`, `shear_above_capacity_fails_even_with_small_moments` |
| V03c | Steel column flexural buckling | Ncr, normalized slenderness, chi with gammaM1 and NbRd for curves a0–d, each axis on its own length; optional neglect criteria | Works | `steel_buckling_curves_match_hand_calculation`, `stocky_column_does_not_require_a_buckling_check`, `very_small_axial_force_does_not_require_a_buckling_check`, `axial_force_above_buckling_capacity_fails` |
| V03d | Open I/H steel section with flange and web plate slenderness | epsilon from the reference steel of the code (`steel_reference`), individual flange/web classes 1–4 and governing section class; separate compression and bending web limits | Works | `i_section_flange_boundaries_match_hand_calculated_limits`, `i_section_compression_web_boundaries_match_hand_calculated_limits`, `i_section_bending_web_boundaries_and_epsilon_match_hand_calculation`, `i_section_uses_the_worst_plate_and_rejects_invalid_geometry` |
| V03e | I/H steel beam lateral-torsional instability with critical moment and moment distribution | lambda_LT, kc/f, chi_LT with beta 0.75 and both capacity limits; curves a–d, a0 refused; in the report for every member bent about its strong axis, y or z, whose section is not hollow: Mcr given, or that of a double-T over the effective length; without either the check stays open, unless the member is declared laterally restrained. Not given, the curve is that of a welded profile and the moment is uniform | Works | `lateral_torsional_uniform_moment_matches_hand_calculation`, `lateral_torsional_curves_follow_imperfection_factors`, `lateral_torsional_linear_and_custom_diagrams_match_kc_and_f`, `lateral_torsional_low_slenderness_and_invalid_data_are_checked`, `a_bent_steel_beam_without_lateral_data_is_not_passed_over`, `lateral_buckling_follows_the_strong_axis_whichever_it_is` |
| V03f | Non-stiffened steel web panel in shear with support-post option and flange contribution | Euler shear stress, lambda_w, chi_w, web/flange capacities with moment and axial reduction, total cap | Works | `stocky_shear_panel_uses_full_web_shear_strength`, `slender_shear_panel_non_rigid_support_matches_hand_calculation`, `slender_shear_panel_rigid_support_uses_the_other_branch`, `shear_panel_flange_contribution_matches_hand_calculation_and_validates_geometry` |
| V03g | I/H section with class-4 plates in uniform compression | Effective-width reduction of class-4 outstand flanges and internal web, gross/effective area and independent plate reductions | Works | `non_slender_plates_keep_the_gross_area`, `slender_flanges_and_web_match_hand_calculated_reductions`, `only_class_four_plates_are_reduced`, `invalid_effective_section_returns_a_typed_error` |
| V03h | Doubly symmetric I/H section in major-axis bending with class-4 plates | Iterative web stress gradient/effective widths, compression-flange reduction, neutral-axis equilibrium, effective inertia and minimum elastic modulus | Works | `non_slender_bending_matches_gross_section_hand_calculation`, `slender_compression_flange_shifts_axis_and_matches_hand_calculation`, `slender_web_iterates_gradient_and_reduces_bending_properties`, `invalid_effective_section_returns_a_typed_error` |
| V03i | Rectangular steel web panel with transverse stiffeners | Aspect-ratio shear buckling coefficient and stiffened-panel verification threshold | Works | `transverse_buckling_coefficient_matches_both_hand_calculated_branches`, `stiffened_panel_uses_its_own_verification_threshold`, `invalid_stiffener_spacing_returns_a_typed_error` |
| V03j | Steel web panel with one, two or multiple longitudinal stiffeners | C4.2.56 for one/two stiffeners with alpha < 3; C4.2.54/55 otherwise, including both panel branches and max() terms | Works | `one_or_two_longitudinal_stiffeners_match_c4256`, `multiple_longitudinal_stiffeners_add_c4255_to_both_panel_branches`, `two_stiffeners_with_alpha_three_use_c4254_instead_of_c4256`, `invalid_longitudinal_stiffener_data_returns_a_typed_error` |
| V03k | Steel member in compression and biaxial bending | Circolare 2019 method A with column and lateral buckling, equivalent moments and amplification by N/Ncr, the lateral one on the strong axis, y or z; class 4 is refused; without an effective length the check stays open from 4% of the critical load of a cantilever | Works | `compression_and_biaxial_bending_follow_method_a`, `lateral_buckling_divides_the_strong_axis_term_alone`, `equivalent_moments`, `tests/member_stability_report.rs`, `a_compressed_rod_does_not_pass_in_silence` |
| V03l | Compressed steel member | λ = l0/i within 200 (primary) or 250 (secondary) | Works | `slenderness_limits_of_primary_and_secondary_members`, `a_steel_bar_buckles_in_compression_and_bending_with_gamma_m1` |
| V03m | I web without stiffeners | Shear-buckling panel built only when hw/tw > 72·√(235/fyk) | Works | `slender_web_is_reduced_for_shear_buckling`, `class_four_columns_and_slender_webs` |
| V03n | Steel columns and beams at a node, hierarchy | As V02u, with the plastic moment about the axis really bent and the share the axial force leaves to it, [4.2.33]–[4.2.35]; elastic in class 3; without the modulus of the axis, in class 4 or with a member of another material not verified; a turned beam enters with the sum of its two projected moments | Works | `a_column_bent_about_its_weak_axis_resists_with_its_weak_modulus`, `a_beam_across_the_action_does_not_enter_the_sum`, `a_frame_turned_whole_is_compared_like_the_straight_one`, `beams_oblique_to_the_columns_are_projected_on_the_action`, `a_column_has_the_moment_of_its_class`, `a_member_of_another_material_leaves_the_node_not_verified`, `the_first_node_of_the_steel_frame_by_hand` |
| V04a | Timber section strength | Tension, parallel compression and bending with kmod by service class and load duration | Works | `kmod_table_matches_service_classes_and_durations`, `timber_tension_capacity_matches_hand_calculation`, `timber_compression_capacity_matches_hand_calculation`, `timber_bending_capacity_matches_hand_calculation` |
| V04b | Timber biaxial bending, tension-bending and compression-bending | Both interaction equations with km on opposite axes; linear axial term in tension and squared compression utilization | Works | `biaxial_bending_uses_km_on_opposite_axes`, `tension_bending_interaction_is_linear_in_axial`, `compression_bending_interaction_squares_axial_utilization`, `other_shapes_and_invalid_combined_data_are_checked` |
| V04c | Timber shear, torsion and combined shear-torsion | Design shear strength, shape factor ksh, individual utilizations and torsion + squared shear interaction | Works | `circular_timber_torsion_uses_shape_factor`, `rectangular_timber_shear_torsion_matches_hand_calculation`, `timber_other_shape_and_excessive_shear_are_checked`, `invalid_rectangular_timber_geometry_returns_typed_error` |
| V04d | Timber column with user-supplied effective lengths in two planes | Euler stresses, relative slenderness, kcrit,c with solid/glulam beta_c and governing-plane compression capacity | Works | `stocky_timber_column_does_not_reduce_compression_capacity`, `solid_timber_column_matches_hand_calculated_reduction`, `glulam_column_uses_beta_and_the_weakest_plane`, `invalid_timber_column_data_returns_typed_errors` |
| V04e | Rectangular timber beam with user-supplied unbraced length | Critical bending stress, relative slenderness, kcrit,m in all three ranges and reduced moment capacity; in the report about the strong axis, whichever it is, open without the length unless the beam is declared laterally restrained | Works | `stocky_timber_beam_does_not_reduce_bending_capacity`, `timber_beam_reduction_matches_all_hand_calculated_thresholds`, `timber_beam_capacity_matches_hand_calculation`, `invalid_timber_beam_data_returns_typed_error`, `a_bent_timber_beam_without_lateral_data_is_not_passed_over` |
| V04f | Timber serviceability from mean-modulus deflections | kdef by service class, instantaneous variable, final creep and net-final deflection with the L/n limits given, or those of the code (NTC 2018 §4.4.7: L/300 and L/200; it has none for the net one, L/250 is ours, and the report says so); without ψ2 the check asks for it | Works | `timber_kdef_matches_service_classes`, `timber_serviceability_matches_simply_supported_beam_hand_calculation`, `timber_serviceability_enforces_all_three_limits`, `invalid_timber_serviceability_data_returns_typed_error` |
| V04g | Free lengths of a timber member from the model | NTC 2018 §4.4.11: a column whose sway is prevented by adequate bracing is free, without a rigorous analysis, over the height of its storey. That the bracing is there is said by the engineer, `timber_length_inference` with no `sway` in either plane; the height is read, about each axis, between the nodes of the column that the ground holds or that a rigid level, a floor or a horizontal beam going that way reaches, so a beam at mid-height counts as a floor. A note of each column gives the lengths, the elevations of the two floors about each axis, and that they stand on the bracing declared. Without bracing, with an end that nothing holds, for a member that is no upright column and for the lateral buckling of a beam, whose torsional restraints the model does not have, the length is asked for by name; `infer_timber_effective_lengths`, with factors whose text is not at hand, stays on call and enters no check | Works for braced columns | `tests/timber_free_lengths.rs` |
| V04h | Timber member in compression and biaxial bending with column and lateral buckling | Buckling ratios added in the two expressions with km; the code gives only the single-action formulas, to which it reduces: the sum is this library's choice; without effective lengths a compressed member is not verified | Works | `compression_and_biaxial_bending_with_both_instabilities`, `a_single_action_gives_the_formula_of_the_code`, `a_timber_member_adds_the_two_instabilities` |
| V05a | Masonry section compression and shear | fk/gammaM and fvk/gammaM capacities with h0/t <= 20; fvk = fvk0 + 0.4·σn (NTC 2018 [11.10.4]) within 0.065·fb of the blocks (`MasonryMaterial::block_strength`); without fb within 0.065·fk of the wall; an existing masonry within these over 0.7 ([C8.7.1.14]); and a note says it where that lowers the shear of a wall | Works | `masonry_compression_capacity_matches_hand_calculation`, `masonry_shear_capacity_matches_hand_calculation`, `the_vertical_stress_raises_the_shear_strength_up_to_its_limit`, `the_strength_of_the_blocks_sets_the_limit`, `the_report_reads_the_blocks_and_tells_when_they_are_not_given`, `masonry_slenderness_limit_is_enforced` |
| V05b | Masonry wall out-of-plane compression and bending | End/mid-height eccentricities with h/200 minimum, m=6e/t, bilinear table reduction and no extrapolation | Works | `masonry_flexural_reduction_matches_bilinear_interpolation`, `masonry_flexural_capacity_matches_tabulated_value`, `masonry_flexural_enforces_eccentricity_and_forbids_extrapolation`, `masonry_flexural_requires_positive_axial_compression` |
| V05c | Masonry wall in-plane compression and bending | No-tension rectangular stress block with compressed length, axial and moment capacities | Works | `masonry_in_plane_domain_matches_stress_block_hand_calculation`, `masonry_in_plane_checks_full_section_axial_capacity`, `masonry_in_plane_rejects_moment_above_domain`, `masonry_in_plane_validates_geometry_and_zero_axial_force` |
| V05d | Concentrated load on masonry wall with 45-degree spread | Effective width/depth limited by edge and wall, bearing area, capacity and utilization | Works | `masonry_concentrated_load_validates_geometry` |
| V05e | Masonry coupling beam with in-plane moment and shear | Same no-tension flexural domain as walls, shear capacity and independent satisfaction of both checks | Works | `masonry_coupling_beam_checks_flexural_and_shear_capacity`, `masonry_coupling_beam_rejects_excessive_moment`, `masonry_coupling_beam_rejects_excessive_shear`, `masonry_coupling_beam_validates_geometry` |
| V06 | Inter-storey drift | Absolute displacement difference, height ratio, limit and limit state of the code by infill and usage class (`SeismicRules::drift_limit`), utilization and satisfaction; a code without limits leaves the check open by name | Works | `drift_limits_cover_all_types_and_usage_classes`, `an_invalid_height_or_limit_returns_a_typed_error`, `the_drift_limit_is_that_of_the_code`, `a_drift_limit_that_the_code_does_not_give_is_not_verified` |
| V07a | Stress and strain of a polymer sheet at rupture | `check_fibre`, with the factors of the code (`CompositeRules`): mean modulus, strength and strain times ηa/γf (CNR-DT 200 R1/2013 (3.2)); debonding is not among its limits | Works | `fibre_design_values_follow_environment_and_gamma` |
| V07b | Stress and strain of a reinforced mortar | `check_frcm`: modulus of the dry fabric, conventional limit within σu times ηa/γm, and its strain (CNR-DT 215/2018 §3) | Works | `frcm_design_strength_and_ultimate_limit_are_checked` |
| V07c | Debonding of a polymer sheet from concrete and masonry | `frp_bond` with `CompositeRules::polymer_bond` and `polymer_design_strain`: fracture energy, bond strength, optimal length, end and intermediate debonding (CNR-DT 200 R1/2013 §4.1, §5.3). On concrete the length has no upper bound of 200 mm: the formula (4.1) prints one, the worked example goes beyond it. On masonry, joints nearer than the optimal length (`FrpSupport::joint_spacing`) leave 85 % of the stress (§5.3.2(3)); a spacing not given takes the reduced stress, and `frp_bond_note` says so. On the masonry walls of a model: V07j | Works | `debonding_of_the_beam_of_the_example`, `debonding_from_the_masonry_of_the_example`, `near_joints_of_the_masonry_reduce_the_debonding_stress`, `the_factors_follow_the_fibre_and_the_place` |
| V07d | Concrete section with a composite in tension, in bending with axial force | `strengthened_bending_resistance`: plane sections, the composite at εfd or the concrete at εcu, the strain ε0 at the time of gluing. The beam of CNR-DT 200 R1/2013 §13.3 is given 214 kN·m, which does not follow from its (4.16): the test stands on the balance of forces, 196 kN·m | Works | `the_strengthened_beam_balances_its_forces`, `the_column_of_the_example_needs_two_layers` |
| V07e | Masonry section with composites on its faces | `StrengthenedWall`: no tension in the masonry, a constant block or an elastic-plastic law, strips or a layer; bending with axial force in and out of the plane | Works | `the_piers_of_the_example_in_bending` |
| V07f | Polymer strips in shear and torsion | `frp_shear_resistance` and `frp_torsion_resistance` of `FrpShearStrips` (U or closed), `frp_round_shear_resistance`, `frp_wall_shear`, `frp_diagonal_shear_resistance`: CNR-DT 200 R1/2013 §4.3, §4.4, §5.4.1.2.2. A U gives no torsion; strips too far apart are refused | Works | `the_strips_across_the_beams_of_the_example`, `a_closed_wrap_works_beyond_debonding`, `the_piers_of_the_example_in_shear`, `a_diagonal_strip_works_up_to_its_debonding`, `another_code_gives_another_shear` |
| V07g | Columns wrapped with a polymer | `frp_confining_pressure` and `CompositeRules::confined_strength`: CNR-DT 200 R1/2013 §4.5 and §5.6; no effect is claimed beyond b/h = 2 or 900 mm. The kH and ρf of the worked example §13.5 do not follow from (4.40) and (4.39): those are checked by hand. Inner bars through masonry columns are missing | Works | `a_wrapped_column_carries_more`, `a_wrapped_masonry_column_carries_more` |
| V07h | Reinforced mortar on walls, beams and columns | `FrcmSystem`, `FrcmShearJacket`, `FrcmConfinement`: CNR-DT 215/2018 §4 and §5; bending with V07d and V07e. The worked examples of §11 are met, but kmat of §11.5, printed 0.16, is 0.133 by (5.11). Where the fabric can break before it debonds its own strain is to be taken too: §11.2 leaves it out, §11.4 takes it. On the walls of a model: [Reinforced mortar on masonry walls](#reinforced-mortar-on-masonry-walls). | Works | `the_walls_of_the_example_in_shear`, `the_wall_of_the_example_bends_in_its_plane`, `the_wall_of_the_example_bends_out_of_its_plane`, `the_columns_of_the_examples_carry_more`, `the_beam_of_the_example_in_bending`, `the_beam_of_the_example_in_shear`, `the_composite_adds_half_at_most` |
| V07i | Composites of another code | The core sums forces and pressures; design values, debonding, confinement, limits, trusses and model factors are answers of `CompositeRules`. What the code does not cover leaves the check without the composite, or the wall not verified, and the report says so by name | Works | `the_core_of_a_wrapped_column_has_the_strength_of_the_code`, `a_wrap_that_the_code_does_not_cover_is_said_so`, `a_code_silent_on_the_mesh_leaves_the_wall_not_verified`, `how_a_wrap_holds_the_web_is_of_the_code` |
| V07j | Polymer sheets glued on the masonry walls of a model | Each wall is checked with its sheets, by the clauses and with the data of [Polymer sheets on masonry walls](#polymer-sheets-on-masonry-walls); a datum not given leaves the check open by name. A type with `Sheets` in `member_wall_reinforcements` has upright, level or diagonal strips, alike on both faces and set out about the middle of the wall | Works in the plane, and across the thickness in an earthquake from `WallPolymer::across` | `tests/polymer_wall.rs` |
| V07k | Masonry wall drawn with shells | The upright shells of masonry of one plane between two levels of the model make a rectangle, less rectangular openings. One function cuts it (`shell_walls/openings.rs`): each level cut is made of the stretches between the openings, piers or solid bands, and each stretch goes through the checks of the masonry members with its state and works, at the sections of its own height. N, V and M are those of its shells at that height, as in V02r; the free height, for h/t, is that between the levels, or the whole height without levels. The masonry above and below an opening is a spandrel, checked as the members with `masonry_coupling`: N, V and M on its upright cuts, between the sides of the opening; a sill on the ground is none, and a note says so. Where thickness, material, state or works change along straight lines the parts are checked each on its own. A level that no nodes mark cuts the shells: in between nothing acts on them, and the forces at the cut are in balance with the rest; with loads along the plane or supports between foot and head the wall is left open. Left open by name: other outlines, changes along a broken line, spandrels between openings out of line, cut by a level or of more makes, shells that are not upright; composites on a stretch that they do not cross alike up to both levels, or longer than high, or of glued sheets on a stretch lower than the storey: there the masonry is checked bare. In service there is no check, as for the members. The report says the stretches with their heights, the spandrels with their span and that they count only on an edge beam or a lintel, N at mid-height of the row, and the flanges not counted | Works | `tests/shell_masonry.rs`, `shell_walls::openings::tests` |
| V07l | What holds a masonry spandrel | `check_held_masonry_coupling_beam`, one for the members with `masonry_coupling` and the spandrels of the shells: an element in tension beside it, or the blocks at the ends of an existing wall, by the rules and with the data of [What holds a masonry spandrel](#what-holds-a-masonry-spandrel). Its resistances stand in the lines of the bending in the plane, of the shear and of the coupling beam. A datum not given leaves the checks open by name; with none of them the checks are those of V05e | Works | `tests/masonry_spandrel.rs`, `a_bond_beam_holds_the_spandrel_over_a_door` |
| V08 | Bolts, plates, welds, stiffeners, T-stubs, anchors and support of a steel joint | The fourteen `check_*` functions of `force_joint_check.rs` are called by who uses the library, the application, with the forces of the joint; the report of `verify_all`, also from the command line, has none of them: of a joint it reads only the distances of the bolts (`JointBolts`); `force_joint_html_with_checks` prints the results it is given | Works on call | `tests/steel_joint_rules.rs`, the tests of `force_joint_check.rs` |

## Parameter checklist

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Applied compression | N | None | Finite, > 0 | Works |
| End restraints | support flags | None | Documented fixed/pinned/free combinations | Works |
| Design material strengths | Pa | None | Norm-dependent, > 0 | Works |
| Limit-state factors | — | None | Norm-dependent | Works |

## Polymer sheets on masonry walls

What V07j needs, from CNR-DT 200 R1/2013 §5.2 to §5.4. What is built is said row by row.

| Check | Clause | What exists |
|---|---|---|
| Overturning of a wall held by a sheet at its top: pull 2·Fd by balance about the foot, within the rupture of the sheet and its debonding from the walls across; the wedge of masonry beyond the ends of the sheet | §5.4.1.1.1, (5.11)–(5.13), fig. 5-5 b) | Built for a top that nothing holds. The arm of the weights about the foot is t/2, as in fig. 5-5 and in (5.14): (5.11) prints t, that asks less of the band. The wedge is under the plane from the foot to the end of the band, by its weight alone; a band all round needs neither the bond nor the wedge |
| Upright strip bent out of its plane between two floors: reaction at the top, N and M at the hinge, M within MRd with γRd = 1.00 | §5.4.1.1.2, (5.14)–(5.16); 0.85·fmd on 0.6 to 0.8 of x, (2) | Built: each section between the floors is the hinge; Qd is `thrust` at `thrust_height`, at any section by the balance that gives (5.14) at that height, and the section of the thrust is among the checked ones, in the row of the foot |
| Shear across the thickness on the compressed part alone, 1·x·fvd | §5.4.1.1.2(3), (5.17) | Built |
| Spacing of the upright strips within 3·t + bf | §5.4.1.1.2(5), (5.18) | Built, in the plane too: beyond it the strips are refused |
| Level strip at the top bent out of its plane, half the panel high unless better known; level axial force zero unless justified; shear at the walls across with fvd at zero compression; those walls in tension | §5.4.1.1.3, (5.16), (5.19) | Built with q·L²/8 of the weight of the wall; the pull of each end of the strip, q·L/2, is within `junction_resistance`, that the engineer gives for the wall across with what strengthens it: §5.4.1.1.3(6) asks for the check and has no formula |
| Bending in the plane with upright sheets alike on both faces, also at the ends of each storey; without mechanical anchorage the sheets do not count there | §5.4.1.2.1, (5.7) | Built: 0.85·fmd on 0.8 of x; nearer to an end than led the stress is that of (5.7), at the end the one of the devices |
| Shear in the plane with level strips: masonry on x·t plus the truss, within the crushing of the struts, γRd = 1.20; it needs upright sheets that take the pull of the truss, with the moment shifted | §5.4.1.2.2(2)–(4), (5.20)–(5.23) | Built: the shift is half the lever arm, as at 45°, and the truss carries at most what the moment leaves to its tie; where nothing holds the upright sheets there is no truss |
| Less of the strips when the friction angle φ of the joints is under 45°: times cot(90° − φ) | §5.4.1.2.2(2) | Built |
| Shear in the plane with upright sheets alone: masonry on x·t | §5.4.1.2.2(5), (5.24) | Built, with the pull that the acting moment asks of the sheets and not their whole strength |
| Shear in the plane with a pair of diagonal strips, drift within 0.005; only with ties or edge beams at the floors; bending is then checked without the sheets | §5.4.1.2.2(6)–(8), (5.25)–(5.29) | Built, section by section: the least x is that of the worst one |
| Lintels and spandrels: M of the masonry above the opening, pull of the tie, then as the panels with the strength along the joints | §5.4.2, (5.30), (5.31) | A masonry beam with `masonry_coupling` has its sheets in N and M, in shear and in the check V05e, with the strength along the joints: the upright strips are those along its axis, without the limit on their spacing, the level ones those across, `beyond` is what is glued on the piers past its ends; no friction, the compression being along the joints. Out of an earthquake the moment (5.30) of the masonry above, with the partial factor of the permanent loads, and the pull (5.31) of `WallLintel::load` with its `arm` h*, within the span and the height of the beam, are both on the strips along the axis: the share of the first is added to that of the second, one sheet having to bear both. The span is the one of the member |
| Debonding from the ends and in between, in every check above; design strain the least of rupture and debonding | §5.3.2, §5.3.3, (5.1)–(5.10) | `frp_bond`, on the sheet or on the sheet with its levelling layer (5.8), `CompositeRules::polymer_levelled` |

| Datum | Used by | In the model |
|---|---|---|
| Sheet: Ef, εfk, thickness of a layer, laid on site or pultruded, γf and γf,d | (5.1), (5.2), (5.6); kG less by 40 % if pultruded | The fibre material (`fibre_*`) |
| Which wall has which sheets | All | `member_wall_reinforcements`, composite `Sheets` with its `WallPolymer` |
| Pattern (upright, level, diagonal and its angle α, at the top), layers, width bf, spacing pf, position along the wall and height h* | (5.11), (5.18), (5.22), (5.29) | `WallStrips`, set out about the middle of the wall; the band of the top with `band_height` |
| Faces with sheets, one or both | §5.4.1.2.1, §5.4.1.2.2 | `both_faces`; one alone is refused |
| Length glued beyond the section, or the anchorage lb; 150 mm at least, or connectors | (5.7), §5.8.2.2(1) | The distance of the section from the end of the wall; `band_beyond` on the walls across |
| Mechanical anchorage, with its force from tests | §5.3.2(5), §5.3.5 | `WallStrips::end_force`, that only tests can give |
| Sheet all round the building, with its lap; radius of the corners, 20 mm at least | §5.4.1.1.1, §5.8.2.2(2) | `ring`; `band_radius`, against the least of `composite_corner_radius` |
| Kind of block: brick, tuff, calcarenite or Lecce stone | kG, γRd and su of (5.2)–(5.4) | `block` |
| Mean strengths of the blocks fbm and fbtm; 0.10·fbm if the second is not tested | (5.4) | `block_compression`, `block_tension`; `masonry_block_strength` is fb along the load, for another limit |
| Confidence factor FC | (5.4) | Of the existing building |
| Spread of the bond bd: size of the block across the sheet, or mean diameter of the stones | kb of (5.5) | `WallStrips::block_across` |
| Spacing of the joints that cross the sheet | 85 % of (5.6), §5.3.2(3) | `WallStrips::joint_spacing`; not given, 85 % is taken |
| Levelling layer: thickness tr and modulus Er | (5.8) | `levelling_thickness` and `levelling_modulus`: an epoxy mortar set together with the resin. The sheet and the mortar come off as one, of the width bf + 2·tr, and the strain of that debonding is the one of the sheet; what the mortar itself pulls is not counted |
| Distance of the free end, or α within 1 and 2 | (5.9) | `load_factor` |
| Masonry: strength across the joints; along them, about half of the first; shear strength; friction angle of the joints | §5.2.3(6), (5.17), (5.19), (5.21)–(5.24) | Yes: `compression_along_joints`, half of the first when not given, and `joint_friction_angle` |
| Wall: length, height, thickness; walls across and how they hold it; floors, ties and edge beams at its ends | (5.11)–(5.19), §5.4.1.2.2(6) | The geometry, `held_at_top`, `between_walls`, `walls_thickness`, `floor_ties` |
| N, M and V of each combination; own weight, αs and other pushes across the thickness | (5.11), (5.14), (5.15), (5.20) | N, M and V in the plane; the weight from the density, αs from `ratio`; the push of a vault or a floor from `thrust` |

The numbers of these clauses are of `CompositeRules::polymer_wall`, `polymer_upright_spacing`, `polymer_joint_friction`, `polymer_lintel` and `polymer_panel_shear`; the 150 mm are the least led of `polymer_bond`. `StrengthenedWall` and the masonry checks of V05 stay the only ones: a sheet adds bands to them, as `Frcm` does.

## Reinforced mortar on masonry walls

What a mesh on a wall of the model needs from CNR-DT 215/2018 §4, besides the shear and the bending in the plane (MV75). The document gives resistances alone: the forces across the wall are balanced as for the polymer sheets, by the same code (`wall_across.rs`).

| Check | Clause | What exists |
|---|---|---|
| Bending across the wall between two floors: M0d + (M1d − M0d)/2 | §4.2, (4.3), hypotheses of §4.1.2 | Built: the mesh covers the wall, alike on both faces, and the one in tension counts. At more than 300 mm from the floors the strain is that of α, nearer the one of the end; a mesh without devices ends at the floors, and the last section it holds, 300 mm from them, is checked in the rows of the foot and of the head. Where the fabric breaks first its strain is taken |
| Shear across the wall on the compressed part alone, yn·fvd | §4.2, (4.4) | Built |
| Level strip at a free top, between the walls across | §4.2 with the masonry compressed along its joints | Built on a strip of a metre, with q·L²/8 of its weight; the bare strip has no moment, so half of the one with the mesh is left. `compression_along_joints` is asked for by name: this document gives no share of the strength across the joints |
| Overturning of a wall held by a band at its top | §2.2.1.3 names the bands, without a formula | Built with the balance of the polymer sheets; the band is of the same mesh, `band.width` and `band.layers` of it, at α·εfd away from its ends and εfd at them, glued for 300 mm at least on the walls across or held by `end_force`; the corners have 20 mm at least |
| Edge beam at the top, of masonry with the mesh in its bed joints: pull nf·tf·bf·α·εfd·Ef, bending across the wall, lap at the corners | §4.3, (4.5) | Built as `WallMesh::edge_beam` for a top that nothing holds: the pull at each end is that of the band, at the middle of the beam's height; between the walls across the beam bends with a quarter of the pull times their distance, by the hypotheses of §4.2, the fibres over its whole depth. The mesh is the one of the type, as wide as the wall; the beams of the walls across are taken to have the same. Its pins and its lap are asked for by name; the pins are declared, not checked. Bending in the plane of the wall is not built: the heights of the joints with a mesh are not in the model |
| Spandrel: bending with the masonry along its joints, shear with the mesh | §4.1.1, fig. 4.1 b), (4.1a), (4.1b); §4.1.2 | A masonry beam with `masonry_coupling` has its mesh in N and M and in the check V05e, with `compression_along_joints`; ℓf is the least of its span and its height; (4.1b) keeps the strength across the joints, as printed |
| Lintel: what hangs over an opening | No formula in this document | The design moment of the masonry that hangs and the pull of the loads above are asked for by name, `WallMesh::hanging`; they are held out of an earthquake as with the polymer sheets, by the same rows (`wall_lintel.rs`), with α·εfd at mid-span and the hypotheses of §4.1.2. The increase within 50 % of §4 is not applied: without compression the bare lintel has no resistance to compare |
| Vault or arch of single curvature: N and M, T on the compressed part | §4.5.1.2, fig. 4.4, by §4.2 | Built on the members whose type has `WallMesh::vault`, one after the other along the curve: the thickness is their smaller side, the forces are those of the analysis, no line of thrust is sought. Only the mesh on the face that opens counts, always with the strain of the end debonding, and with M0d + (M1d − M0d)/2; the checks of a wall between two floors are not made on them |
| Pull of the curve on the bond at the intrados, as the mortar cracks: σo·Af/(r·b) within σrt/1.5 | (4.18), (4.19) | Built, in the row of the start of the member: σo is `transition_stress`, or σu,f/1.8, the end of the printed range that asks the most |
| Bond under the loads: σr = Nf/(b·r) and τr = dN/ds/b together; τr alone at the extrados | (4.20), (A2.1)–(A2.4) | Built: Nf is what the mesh pulls to balance the acting N and M, its change is taken between two sections a thousandth of the member before and after |
| Spacing of the strips within 3·t + bf | (4.21) | Built: beyond it they are refused |
| Collapse by hinges; vaults of double curvature | §4.5.1.1, §4.5.3 | Not built: the document gives the way and no formula |

| Datum of a vault | In the model |
|---|---|
| Centre of the curve, that tells the intrados and the radius of the face | `WallVault::centre` |
| Face with the mesh, when on one alone | `face` |
| Least characteristic tensile strength of the mortar and of the masonry, σrt | `support_tension` |
| Mesh led or held past the ends of each member | `WallMesh::anchored` |
| Strips | `strip_width`, `strip_spacing` |

The 300 mm and the factor 2 are of `CompositeRules::mortar_wall`, the lap of `mortar_beam_overlap`, 1.8 and 1.5 of `mortar_vault`, the spacing of `mortar_vault_spacing`.

## Rectangular RC ULS parameter checklist

Design strengths are inputs: material safety factors must be applied before calling the check. Depth is measured from the compressed edge; positive axial force is compression and positive moment compresses that edge.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Concrete and steel design strengths | Pa | Material dataset | Finite, > 0 | Works |
| Steel elastic modulus | Pa | Material dataset | Finite, > 0 | Works |
| Concrete yield and ultimate strains | — | Material dataset | 0 < yield <= ultimate | Works |
| Steel ultimate strain | — | The code | Finite, > 0, or none: NTC 2018 lets the bars of model (b) of fig. 4.1.3 stretch without end, §4.1.2.1.2.2 | Works |
| N-M demand | N, N·m | Solved or manual input | Finite | Works |

## RC shear parameter checklist

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Effective depth | m | Deepest reinforcement layer | Finite, > 0 | Works |
| Transverse reinforcement area Asw | m² | required | Finite, > 0 | Works |
| Spacing s | m | required | Finite, > 0 | Works |
| Stirrup angle alpha | degrees | 90 | 0 < alpha <= 90 | Works |
| Strut cot(theta) | — | Zero: of the code, 1.0 in the NTC | Of the code, 1.0…2.5 in the NTC | Works |
| Reduced strut strength factor nu | — | Zero: of the code, 0.5 in the NTC | 0 < nu <= 1 | Works |
| Average axial compression | Pa | N/(width × height) | 0…fcd; tension uses alpha_c = 1 | Works |
| Moment shift a1 | m | 0.9 × d × cot(theta) / 2 | Derived | Works |
| Bent-bar area | m² | required | Finite, > 0 | Works |
| Bent-bar spacing | m | required | Finite, > 0 | Works |
| Bent-bar angle alpha | degrees | required | 0 < alpha <= 90 | Works |
| Bent-bar contribution | N | Truss formula with the shared cot(theta) | <= 50% of absolute shear demand | Works |

Stirrup and bent-bar capacities are summed before comparison with the concrete-strut capacity. The concrete-strut expression keeps the existing stirrup-angle convention. Cyclic shear reductions remain outside V02b.

## Cyclic shear checklist

Axial contribution is (h-x)/(2Lv)·min(N, 0.55·Ac·fc). Concrete contribution is 0.16·max(0.5, 100·rho_tot)·[1-0.16·min(5, Lv/h)]·sqrt(fc)·Ac. The sum of concrete and transverse capacity is multiplied by 1-0.05·min(0.5, mu_pl) and divided by gamma_el = 1.15 for primary and 1.0 for secondary elements.

The bound 0.5 is the one printed in Circolare 2019 [C8.7.2.8], and the result follows it. With it the ductility takes away 2.5% at most, on the unsafe side: in our reading it is probably a misprint for 5, as in min(5, Lv/h) beside it, not checked against EN 1998-3. When mu_pl is above 0.5 the report therefore adds a line for the member, for its worst case, with the resistance that the bound 5 would give and whether the check would still hold. The line changes no outcome.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Height h and area Ac | m, m² | required | Finite, > 0 | Works |
| Neutral-axis depth x | m | required | 0 <= x <= h | Works |
| Shear span Lv | m | required | Finite, > 0 | Works |
| Longitudinal reinforcement ratio rho_tot | — | required | Finite, >= 0 | Works |
| Axial compression N | N | Current demand | Finite; tension uses zero | Works |
| Plastic ductility mu_pl | — | 1.5 | Finite, >= 0; reduction capped at 0.5 | Works |
| Transverse capacity Vw | N | Existing SLU stirrup result | Finite, >= 0 | Works |
| Element importance and gamma_el | — | Primary, 1.15; secondary, 1.0 | Fixed datasets | Works |
| Shear demand | N | Current demand | Finite; absolute value used | Works |

## RC torsion parameter checklist

For a solid rectangle, the equivalent wall thickness is max(Ac/u, 2c), where c is the distance from the outer edge to the longitudinal-bar center. The core dimensions are reduced by one wall thickness on each side.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Equivalent wall thickness t | m | max(Ac/u, 2c) | 2t < minimum section dimension | Works |
| Core area Ak and perimeter um | m², m | Centerline of equivalent wall | Derived | Works |
| Stirrup area As and spacing s | m², m | required | Finite, > 0 | Works |
| Total longitudinal area | m² | required | Finite, > 0 | Works |
| Cover to bar center c | m | required | Finite, >= 0 | Works |
| Strut cot(theta) | — | Zero: of the code, 1.0 in the NTC | Of the code, 1.0…2.5 in the NTC | Works |
| Reduced strut strength factor | — | Zero: of the code, 0.5 in the NTC | 0 < factor <= 1 | Works |
| Required stirrups and longitudinal steel | m²/m, m² | Derived from demand | Finite, >= 0 | Works |

V02c covers pure torsion of solid rectangular sections. Open and complex decomposed sections remain outside this row; interaction is covered separately by V02d.

## Shear-torsion interaction checklist

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Common cot(theta) | — | Zero: of the code, 1.0 in the NTC | Same value for shear and torsion, within the limits of the code | Works |
| Concrete interaction | — | abs(TEd)/TRcd + abs(VEd)/VRcd | <= 1, with individual steel checks also satisfied | Works |

Both component capacities use the same axial compression, section, material data and strut angle.

## Seismic axial compression checklist

Capacity is coefficient × fcd × gross concrete area. Tension has zero compression utilization.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| High-ductility wall coefficient | — | 0.35 | Fixed dataset | Works |
| High-ductility column coefficient | — | 0.55 | Fixed dataset | Works |
| Medium-ductility wall coefficient | — | 0.40 | Fixed dataset | Works |
| Medium-ductility column coefficient | — | 0.65 | Fixed dataset | Works |
| Gross concrete area | m² | Section width × height | Finite, > 0 | Works |
| Seismic axial demand | N | Current RC demand | Finite; positive is compression | Works |

## RC service-stress checklist

The section is elastic and cracked, with no concrete tension. Negative moment swaps the compressed edge. V02f covers bending without axial force.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Modular ratio Es/Ec | — | that of the code: 15 (Circolare 2019 §C4.1.2.2.5) | Finite, > 0 | Works |
| Characteristic concrete strength fck | Pa | required | Finite, > 0 | Works |
| Characteristic steel strength fyk | Pa | required | Finite, > 0 | Works |
| Concrete limit, characteristic | Pa | 0.60 fck | Derived | Works |
| Concrete limit, quasi-permanent | Pa | 0.45 fck | Derived | Works |
| Steel limit, characteristic | Pa | 0.80 fyk | Derived | Works |
| Steel limit, quasi-permanent | — | Not imposed by this check | Not applicable | Works |
| Bending demand | N·m | Current RC moment | Finite; either sign | Works |

## RC stability checklist

The gross rectangular radius of gyration is h/sqrt(12). The limit uses A = 0.7, B = 1.1 and C = 0.7. Above the limit, nominal curvature uses Kr capped at 1, Kphi >= 1, reference curvature epsilon_yd/(0.45d) and c = 10. The final demand includes the equivalent first-order moment, second-order moment and N times column_height/300, then enters the existing N-M domain.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Effective buckling length and column height | m | required | Finite, > 0 | Works |
| Axial compression NEd | N | Current RC demand | Finite, > 0 for this method | Works |
| Characteristic concrete strength fck | Pa | required | Finite, > 0; beta uses fck in MPa | Works |
| Effective creep ratio phi_ef | — | required | Finite, >= 0 | Works |
| Gross area and total reinforcement | m² | Existing rectangular section | Positive concrete area and reinforcement | Works |
| Slenderness coefficients A/B/C | — | 0.7/1.1/0.7 | Fixed dataset | Works |
| Curvature coefficient c | — | 10 | Fixed dataset | Works |
| Mechanical reinforcement ratio and Kr/Kphi | — | Derived | Denominator > 0 and Kr >= 0; Kr <= 1, Kphi >= 1 | Works |
| Geometric imperfection | m | column_height/300 | Derived | Works |

## RC cracking checklist

Effective concrete height is min(2.5(h-d), (h-x)/3, h/2). Crack spacing uses k3 = 3.4 and k4 = 0.425, with bond and strain-distribution coefficients as datasets. The strain difference has the 0.6·sigma_s/Es lower bound. Environmental limits cover width, decompression and crack-formation states.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Width, height, effective depth and neutral axis | m | required | Positive geometry; 0 < x < h and 0 < d <= h | Works |
| Effective reinforcement area | m² | required | Finite, > 0 | Works |
| Cover and mean bar diameter | m | required | Cover >= 0; diameter > 0 | Works |
| Cracked steel stress and modulus | Pa | Current SLS result and 200 GPa | Finite, stress >= 0 and modulus > 0 | Works |
| Mean concrete tensile strength and modular ratio | Pa, — | required; that of the code, Es/Ecm (Circolare 2019 [C4.1.6]) | Finite, > 0 | Works |
| Bond coefficient k1 | — | 0.8 high bond; 1.6 plain bars | Fixed dataset | Works |
| Strain coefficient k2 | — | 0.5 bending; 1.0 pure tension | Fixed dataset | Works |
| Environmental group and reinforcement sensitivity | — | Ordinary and sensitive | All table combinations | Works |
| Load combination | — | Frequent or quasi-permanent | Fixed dataset | Works |

## RC deformation checklist

Curvature is interpolated between the gross and cracked elastic states. Below first cracking the gross state is used; above it the interpolation coefficient is 1-c(Mcr/abs(M))². Deflections are integrated from segment-center curvatures and the initial rotation. V02h covers prismatic rectangular sections without axial force.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Bending moment at each segment center | N·m | Uniform current RC moment | Finite; either sign | Works |
| Concrete elastic modulus Ec | Pa | required | Finite, > 0 | Works |
| Tension-stiffening coefficient c | — | 1.0 for permanent loads | Finite, 0…1 | Works |
| Initial end rotation | rad | 0 | Finite | Works |
| Gross and cracked section properties | m⁴ | Existing RC section and modular ratio | Valid reinforced rectangular section | Works |

## Steel elastic-point checklist

The maximum normal stress is |N/A| + |My|·depth_z/(2Iy) + |Mz|·depth_y/(2Iz). Shear components are combined by their resultant and the equivalent stress is sqrt(sigma² + 3·tau²).

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Area and shear area | m² | required | Finite, > 0 | Works |
| Iy and Iz | m⁴ | required | Finite, > 0 | Works |
| Depths y and z | m | required | Finite, > 0 | Works |
| Yield strength fyk | Pa | required | Finite, > 0 | Works |
| Safety factor gammaM0 | — | required, 1.05 in NTC 2018 | Finite, > 0 | Works |
| N, My, Mz, Vy, Vz | N, N·m | Current demand | Finite | Works |

## Steel plastic-resistance checklist

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Area and shear area | m² | required | Finite, > 0 | Works |
| Plastic moduli y and z | m³ | required | Finite, > 0 | Works |
| N, My, Mz capacities | N, N·m | fyd × section property | Derived | Works |
| Shear capacity | N | fyd × Av / sqrt(3) | Derived | Works |
| Shear ratio | — | Resultant V / capacity | Finite, >= 0 | Works |
| Moment reduction rho | — | max(2V/Vrd - 1, 0)² | 0…1 for V <= Vrd | Works |
| Interaction | — | N/Nrd + My/Mrdy + Mz/Mrdz | <= 1 with V <= Vrd | Works |

## Steel flexural-stability checklist

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Area and radius of gyration | m², m | required | Finite, > 0 | Works |
| Elastic modulus | Pa | required | Finite, > 0 | Works |
| Effective length | m | required | Finite, > 0 | Works |
| Imperfection factors for a, b, c, d | — | 0.21, 0.34, 0.49, 0.76 | Fixed datasets | Works |
| Normalized slenderness | — | sqrt(A·fyk/Ncr) | >= 0 | Works |
| Reduction factor chi | — | Buckling curve formula | 0 < chi <= 1 | Works |
| Neglect criterion | — | lambda < 0.2 or NEd < 0.04Ncr | Check optional | Works |

## Steel lateral-torsional checklist

For I/H sections, lambda_LT = sqrt(W2·fyk/Mcr), with W2 plastic for classes 1–2, elastic for class 3 and effective for class 4. phi = 0.5·[1 + alpha_LT·(lambda_LT - 0.4) + 0.75·lambda_LT²] and chi_LT = 1/[f·(phi + sqrt(phi² - 0.75·lambda_LT²))], limited by 1 and 1/(f·lambda_LT²). f = 1 - 0.5·(1-kc)·[1 - 2·(lambda_LT-0.8)²]. Uniform moment has kc=1; linear moment uses kc=1/(1.33-0.33·psi); other distributions provide kc as data.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Section modulus W2 | m³ | required | Finite, > 0; selected by section class | Works |
| Critical moment Mcr | N·m | W2·fyk in tests | Finite, > 0; uniform-diagram basis | Works |
| Yield strength and gammaM1 | Pa, — | required, gammaM1 = 1.05 in NTC 2018 Tab. 4.2.VII | Finite, > 0 | Works |
| Imperfection factors curves a–d | — | 0.21/0.34/0.49/0.76 | Fixed datasets | Works |
| beta and lambda_LT,0 | — | 0.75 and 0.4 | Fixed datasets | Works |
| Linear-moment ratio psi | — | 0.5 | -1 <= psi <= 1 | Works |
| Custom kc | — | 0.86 | 0 < kc <= 1; project data | Works |
| Moment demand | N·m | Current demand | Finite; absolute value used | Works |

## Steel web-panel shear checklist

For non-stiffened panels, tau_cr = k_tau·pi²·E·t²/[12·(1-nu²)·hw²] and lambda_w = 0.76·sqrt(fyw/tau_cr). Verification is required when hw/t >= 72·epsilon/eta. chi_w is eta below 0.83/eta and 0.83/lambda_w below 1.08; above 1.08 it is 1.37/(0.7+lambda_w) for rigid support posts and 0.83/lambda_w otherwise. Flange contribution uses the documented moment and axial reduction; the total is capped by eta·fyw·hw·t/(sqrt(3)·gammaM1).

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Web height hw and thickness t | m | required | Finite, > 0 | Works |
| Panel width a | m | required | Finite, > 0 | Works |
| Flange width bf and thickness tf | m | required | Finite, > 0 | Works |
| Top and bottom flange areas | m² | required | Finite, > 0 | Works |
| Elastic modulus and Poisson ratio | Pa, — | Of the code (`steel_constants`; NTC 2018 210 GPa and 0.30) | E > 0; 0 < nu < 0.5 | Works |
| k_tau and eta | — | Of the code from the sizes and the stiffeners, and 1.0 | Finite, > 0; project data | Works |
| Support-post type | — | Non rigid | Rigid or non rigid input | Works |
| Flange characteristic moment | N·m | required | Finite, > 0 | Works |
| Shear, moment and axial demand | N, N·m, N | Current demand | Finite; axial compression >= 0 | Works |

## Transverse-stiffened web-panel checklist

V03i covers transverse stiffeners without longitudinal stiffeners. For panel aspect ratio a/hw >= 1, k_tau = 5.34+4(hw/a)²; for a/hw < 1, k_tau = 4+5.34(hw/a)². A stiffened panel requires the shear buckling check when hw/t >= 31·epsilon·sqrt(k_tau)/eta, replacing the non-stiffened threshold.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Web height and thickness | m | Existing panel | Finite, > 0 | Works |
| Transverse-stiffener spacing a | m | Existing panel width | Finite, > 0 | Works |
| Aspect-ratio branches | — | a >= hw or a < hw | Both evaluated | Works |
| Stiffened flag | bool | False; from the ribs, true with one between the ends of the member or with longitudinal ones, not with ribs at its two ends alone | Selects 31·epsilon·sqrt(k_tau)/eta threshold | Works |
| Longitudinal stiffeners | — | Covered separately by V03j | C4.2.54–C4.2.56 evaluated | Works |

## Longitudinally stiffened web-panel checklist

For one or two longitudinal stiffeners with alpha = a/hw < 3, C4.2.56 gives `k_tau = 4.1 + (6.3 + 0.18·Isl/(t³·hw))/alpha² + 2.2·cbrt(Isl/(t³·hw))`. For more than two stiffeners or alpha >= 3, C4.2.54 adds to the ordinary panel coefficient `max((3/alpha)²·(Isl/(t³·hw))^0.75, 2.1/t·cbrt(Isl/hw))` from C4.2.55. Isl is given, or is that of the code for the flats of a rib model (`steel_stiffeners_inertia`): NTC 2018, through EN 1993-1-5 §A.3, takes b³·t/3 of each about the face of the web and leaves the strip of web out, on the safe side.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Longitudinal-stiffener count | — | 0 (feature disabled) | 1 or 2 with alpha < 3 uses C4.2.56; otherwise C4.2.54/55 | Works |
| Total stiffener inertia Isl | m⁴ | Project input | Finite, > 0 | Works |
| Aspect ratio alpha | — | a/hw | C4.2.56 below 3; C4.2.54/55 otherwise | Works |
| Invalid count, inertia or panel data | — | Typed section error | Rejected | Works |

## Open I/H section-classification checklist

For NTC 2018 epsilon = sqrt(235/fyk), with fyk in MPa. The flange uses outstand/thickness and the web uses clear-depth/thickness. Classes 1/2/3 end at 9/10/14 epsilon for flanges, 33/38/42 epsilon for webs in compression and 72/83/124 epsilon for webs in bending. Greater slenderness gives class 4; the section class is the worst plate class. Effective class-4 properties are outside V03d.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Flange outstand and thickness | m | required | Finite, > 0 | Works |
| Web clear depth and thickness | m | required | Finite, > 0 | Works |
| Yield strength fyk | Pa | required | Finite, > 0 | Works |
| Web stress state | — | Bending | Uniform compression or bending | Works |
| Flange class limits | — | 9/10/14 epsilon | Fixed dataset | Works |
| Web compression class limits | — | 33/38/42 epsilon | Fixed dataset | Works |
| Web bending class limits | — | 72/83/124 epsilon | Fixed dataset | Works |
| Section class | — | Worst of flange and web | 1, 2, 3 or 4 | Works |

## Class-4 effective-area checklist

V03g covers uniform compression only. Plate slenderness is (b/t)/(28.4·epsilon·sqrt(k_sigma)), with k_sigma = 0.43 for flange outstands and 4.0 for the internal web. Reduction is (lambda-0.188)/lambda² for outstands and (lambda-0.055·(3+psi))/lambda² with psi = 1 for the web, capped at 1 and applied only to plates classified as class 4. Non-slender plates retain their full width.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Flange outstand c and thickness tf | m | Existing I/H section | Finite, > 0 | Works |
| Web clear depth b and thickness tw | m | Existing I/H section | Finite, > 0 | Works |
| Yield strength and epsilon | Pa, — | Existing steel material | Finite, > 0 | Works |
| Flange buckling coefficient | — | 0.43 | Fixed uniform-compression dataset | Works |
| Web buckling coefficient and psi | — | 4.0 and 1.0 | Fixed uniform-compression dataset | Works |
| Gross flange width | m | tw + 2c | Derived; includes the web thickness | Works |
| Effective area | m² | tw·beff,web + 2tf(tw + 2c·rho_f) | 0 < Aeff <= Agross | Works |
| Bending effective modulus and centroid shift | m³, m | Covered by V03h | Separate behaviour row | Works |

## Class-4 effective-bending checklist

V03h covers major-axis bending of doubly symmetric I/H sections. The compression flange uses its uniform-compression reduction; the tension flange remains gross. For the web, psi = 1-hw/bc and k_sigma = 7.81-6.29psi+9.78psi². The effective compressed depth is split 40% at the compressed edge and 60% near the neutral axis. Neutral-axis position is iterated until the axial stress resultant is zero; inertia is integrated about the effective axis and Weff,min uses the farther effective extreme fibre.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| I/H geometry and yield strength | m, Pa | Existing section and material | Valid positive geometry and strength | Works |
| Compression-flange reduction | — | V03g outstand formula | 0 < rho <= 1; tension flange not reduced | Works |
| Web compressed depth and stress ratio | m, — | hw/2 and psi = -1 initially | 0 < bc <= hw; -1 <= psi <= 0 in the expected range | Works |
| Web buckling coefficient | — | 7.81-6.29psi+9.78psi² | Fixed stress-gradient dataset | Works |
| Effective web zones | m | 0.4beff at edge, 0.6beff near neutral axis | beff <= bc | Works |
| Neutral-axis equilibrium | m | Gross mid-depth initially | Axial stress resultant <= tolerance after iteration | Works |
| Effective inertia and section modulus | m⁴, m³ | Integrated effective rectangles | Ieff <= Igross; Weff,min = Ieff/max(yt, yb) | Works |

## Timber strength checklist

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Area and section modulus | m², m³ | 0.04 and 0.001333 | Finite, > 0 | Works |
| Tension, compression and bending strengths | Pa | 14, 16 and 24 MPa | Finite, > 0 | Works |
| Material safety factor | — | 1.50 | Finite, > 0 | Works |
| kmod, service classes 1–2 | — | 0.60/0.70/0.80/0.90/1.10 | Permanent/long/medium/short/instantaneous | Works |
| kmod, service class 3 | — | 0.50/0.55/0.65/0.70/0.90 | Permanent/long/medium/short/instantaneous | Works |
| Axial and moment demand | N, N·m | Current demand | Finite; axial sign selects tension/compression | Works |

## Timber combined-actions checklist

With my = |My|/(Wy·fm,y,d) and mz = |Mz|/(Wz·fm,z,d), interaction Y is axial term + my + km·mz and interaction Z is axial term + km·my + mz. The axial term is N/(A·ft,0,d) in tension and [N/(A·fc,0,d)]² in compression. Both interactions must be <= 1; zero axial force also covers biaxial bending.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Area and section moduli Wy/Wz | m², m³ | 0.04 and 0.001333/0.001333 | Finite, > 0 | Works |
| Tension and compression strengths | Pa | 14 and 16 MPa | Finite, > 0 | Works |
| Bending strengths fm,y/fm,z | Pa | 24 and 24 MPa | Finite, > 0 | Works |
| Material safety factor and kmod | — | 1.50 and service/duration dataset | Finite, > 0 | Works |
| Rectangular-section km | — | 0.70 | Fixed dataset | Works |
| Other-section km | — | 1.00 | Fixed dataset | Works |
| Axial and biaxial moment demand | N, N·m | Current demand | Finite; sign selects tension/compression | Works |
| Interaction equations | — | Y and Z | Both <= 1 | Works |

## Timber shear-torsion checklist

The inputs are maximum design stresses, so stress recovery and any cracked-width reduction remain outside this section check. With v = |tau_d|/fv,d and t = |tau_tor,d|/(ksh·fv,d), the individual checks are v <= 1 and t <= 1 and the combined check is t + v² <= 1.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Characteristic shear strength | Pa | 4 MPa | Finite, > 0 | Works |
| Material safety factor and kmod | — | 1.50 and service/duration dataset | Finite, > 0 | Works |
| Circular solid-section ksh | — | 1.20 | Fixed dataset | Works |
| Rectangular-section ksh | — | min(1 + 0.15·h/b, 2) | Finite, b > 0 and h >= b | Works |
| Other-section ksh | — | 1.00 | Fixed dataset | Works |
| Shear-torsion interaction | — | t + v² | <= 1, with individual checks | Works |

## Timber column-stability checklist

For each plane, sigma_crit = pi²·E0,05/(Le/r)² and lambda_rel = sqrt(fc,0,k/sigma_crit). Reduction is 1 up to lambda_rel = 0.3; above it, k = 0.5·[1 + beta_c·(lambda_rel - 0.3) + lambda_rel²] and kcrit,c = 1/(k + sqrt(k² - lambda_rel²)). Capacity uses the lower reduction of the two planes. Effective lengths are direct user inputs; inference from restraints is outside V04d.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Area and radii of gyration ry/rz | m², m | 0.04 and 0.06/0.06 | Finite, > 0 | Works |
| Effective lengths Ley/Lez | m | 3.0 and 3.0 | Finite, > 0; user input | Works |
| Characteristic compression strength fc,0,k | Pa | 16 MPa | Finite, > 0 | Works |
| Fifth-percentile elastic modulus E0,05 | Pa | 9.4 GPa | Finite, > 0 | Works |
| Material safety factor and kmod | — | 1.50 and service/duration dataset | Finite, > 0 | Works |
| Solid-timber beta_c | — | 0.20 | Fixed dataset | Works |
| Glulam beta_c | — | 0.10 | Fixed dataset | Works |
| No-reduction threshold | — | lambda_rel <= 0.30 | Fixed dataset | Works |
| Axial compression demand | N | Current demand | Finite, >= 0 | Works |
| Governing-plane reduction | — | min(kcrit,c,Y, kcrit,c,Z) | 0 < factor <= 1 | Works |

## Timber beam-stability checklist

For rectangular sections, sigma_m,crit = 0.78·b²·E0,05/(h·Lef) and lambda_rel,m = sqrt(fm,k/sigma_m,crit). Reduction is 1 up to 0.75, 1.56 - 0.75·lambda_rel,m up to 1.4 and 1/lambda_rel,m² above it. Moment capacity is kcrit,m·kmod·fm,k/gammaM·W. The unbraced length is a direct user input.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Width b and depth h | m | 0.20 and 0.20 | Finite, > 0; rectangular section | Works |
| Section modulus W | m³ | 0.001333 | Finite, > 0 | Works |
| Unbraced length Lef | m | 3.0 | Finite, > 0; user input | Works |
| Characteristic bending strength fm,k | Pa | 24 MPa | Finite, > 0 | Works |
| Fifth-percentile elastic modulus E0,05 | Pa | 9.4 GPa | Finite, > 0 | Works |
| Material safety factor and kmod | — | 1.50 and service/duration dataset | Finite, > 0 | Works |
| No-reduction threshold | — | lambda_rel,m <= 0.75 | Fixed dataset | Works |
| Linear reduction range | — | 0.75 < lambda_rel,m <= 1.40 | Fixed dataset | Works |
| Slender-beam reduction | — | 1/lambda_rel,m² | lambda_rel,m > 1.40 | Works |
| Moment demand | N·m | Current demand | Finite; absolute value used | Works |

## Timber serviceability checklist

Inputs are deflections computed with mean elastic moduli. The instantaneous check uses the variable-load deflection. Final deflection is permanent·(1 + kdef) + variable and net-final subtracts camber. Limits are span/n, with n as project data. Solid timber and glulam use kdef = 0.60/0.80/2.00 in service classes 1/2/3.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Span L | m | 6.0 | Finite, > 0 | Works |
| Camber | m | 0 | Finite | Works |
| kdef, service classes 1–3 | — | 0.60/0.80/2.00 | Fixed dataset for solid timber and glulam | Works |
| Instantaneous denominator n | — | 300 | Finite, > 0; L/300 recommended | Works |
| Final denominator n | — | 200 | Finite, > 0; L/200 recommended | Works |
| Net-final denominator n | — | 250 | Finite, > 0; project data | Works |
| Instantaneous, final and net-final utilization | — | Deflection/limit | All <= 1 | Works |

## Automatic timber effective-length checklist

Geometry-derived and user-supplied beta options are expected for both beams and columns, accounting for connected elements and internal/external restraints; the inference algorithm and the restraint coefficients are not yet defined. User-supplied lengths remain covered by V04d/V04e; automatic inference stays Missing until that dataset is available. Restraint stiffness follows `C = ks·Nd/a`; column factors use Dumonteil's original G notation, while beam lengths use the separate EC5 or CNR tables exposed by the active normative plugin. The user explicitly selects sway behaviour, torsional-restraint assumption and load-application level. Unsupported topology, non-tabulated loads, invalid results and a bent beam whose section gives no depth are rejected. Full assumptions and references are recorded in  resulting lengths remain editable and persistent.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Collinearity tolerance | degrees | 1 | Same material, section and member kind; releases on either side stop continuity | Works |
| Restraint stiffness | N/m | Model springs and axial bracing chains | `C = ks·Nd/a`, with the smaller adjacent bay length | Works |
| Dumonteil G ratios | — | Computed from connected columns/beams and rotational springs | Non-negative; fixed/pinned and sway/braced limits covered | Works |
| Beam load pattern and torsional restraints | enum/bool | Explicit user assumptions | Only the five EC5/CNR tabulated schemes; other inputs are rejected | Works |
| User effective lengths | m | V04d/V04e inputs | Already implemented and tested | Works |
| Global-buckling equivalent length | m | Computed from selected compressed member with min(Iy, Iz) | Imported into both column planes and beam unbraced length; documented alternative, not V04g inference | Differs |

## Masonry compression and shear checklist

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Area and thickness | m², m | required | Finite, > 0 | Works |
| Free height | m | required | Finite, > 0 | Works |
| Compressive strength fk | Pa | required | Finite, > 0 | Works |
| Shear strength without compression fvk0 | Pa | required | Finite, > 0 | Works |
| Shear strength fvk | Pa | fvk0 + 0.4·σn | At most 0.065·fb when fb is given, in the report too, else 0.065·fk (or fvk0 if greater), which is less; for an existing masonry, of mean values, both over 0.7 ([C8.7.1.14]). The limits 0.10·fb and 0.045·fb of [11.10.7] are not applied | Differs |
| Strength of the blocks fb, `masonry_block_strength` | Pa | not given | Finite, > 0 | Works |
| Execution safety factor gammaM | — | required | Finite, > 0; project data | Works |
| Axial compression and shear demand | N | Current demand | Finite | Works |
| Conventional slenderness h0/t | — | 12 | <= 20 | Works |

## Masonry out-of-plane compression-bending checklist

Execution eccentricity is at least story_height/200. End eccentricity is |es + ea|; mid-height eccentricity is |es/2 + Mv/N|. Design eccentricity is the greatest of end, mid-height and execution values and must be <= 0.33t. The reduction is bilinear inside the tabulated domain; no extrapolation is allowed and missing cells have zero capacity.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Area, thickness, h0 and story height | m², m | required | Finite, > 0 | Works |
| Compression strength and gammaM | Pa, — | required | Finite, > 0 | Works |
| Execution eccentricity | m | story_height/200 | Applied minimum | Works |
| Eccentricity ratio m | — | 6e/t | 0…2 within table; e <= 0.33t | Works |
| Phi table, lambda rows 0/5/10/15/20 | — | m=0: 1/0.97/0.86/0.69/0.53; m=0.5: 0.74/0.71/0.61/0.48/0.36 | Bilinear interpolation only | Works |
| Phi table, m=1/1.5/2 | — | 0.59/0.44/0.33; 0.55/0.39/0.27; 0.45/0.27/0.16; 0.32/0.17/missing; 0.23/missing/missing | Missing cells fail the check | Works |
| Reduction and capacity | —, N | Phi·fk/gammaM·area | Utilization <= 1 and table/eccentricity limits met | Works |

## Masonry in-plane compression-bending checklist

The wall has a rectangular no-tension stress block at design strength fd = fk/gammaM. Compressed length is a = N/(fd·t), axial capacity is fd·L·t and moment capacity is N·(L-a)/2 while a <= L. Demands above either capacity fail; zero axial force provides no moment capacity.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Wall length L and thickness t | m | required | Finite, > 0 | Works |
| Compression strength and gammaM | Pa, — | required | Finite, > 0 | Works |
| Compressed length a | m | N/(fd·t) | 0 <= a <= L for resistance | Works |
| Axial and moment capacity | N, N·m | fd·L·t and N·(L-a)/2 | Both utilizations <= 1 | Works |

## Masonry concentrated-load checklist

The load spreads at 45 degrees. Effective width is min(width + 2t, edge distance + width + t, wall length); effective depth is min(depth + 2t, wall height). Bearing capacity is fk/gammaM times effective area.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Wall length, height and thickness | m | required | Finite, > 0 | Works |
| Load width and depth | m | required | Finite, > 0 | Works |
| Edge distance | m | required | Finite, >= 0 | Works |
| Effective width and depth | m | 0.70 and 0.60 for centered load | Limited by edge and wall dimensions | Works |
| Effective area and capacity | m², N | width·depth and fk/gammaM·area | Utilization <= 1 | Works |

## Masonry coupling-beam checklist

Coupling beams use the same no-tension in-plane stress block as walls. Flexural resistance and shear resistance must each be satisfied; no additional interaction equation is assumed. What follows is of a beam of which nothing else is told; for the others see [What holds a masonry spandrel](#what-holds-a-masonry-spandrel).

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Beam length and thickness | m | required | Finite, > 0 | Works |
| Compression and shear strengths with gammaM | Pa, — | required | Finite, > 0 | Works |
| Axial compression and moment | N, N·m | Current demand | Finite; compression >= 0 | Works |
| Shear demand | N | Current demand | Finite; absolute value used | Works |
| Flexural domain | — | a=N/(fd·t), Mrd=N·(L-a)/2 | Flexural utilization <= 1 | Works |
| Shear capacity | N | fvk0/gammaM·L·t | Shear utilization <= 1 | Works |

## Inter-storey drift checklist

V06 computes absolute component-wise displacement differences, then dr/h. Usage classes I/II use the full limit; III/IV use two thirds. The largest component ratio governs. Multiple limit types are selected explicitly so the most restrictive applicable value can be chosen by the user.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Lower/upper displacement XYZ | m | Test values | Finite | Works |
| Storey height h | m | Test value 1 | Finite, > 0 | Works |
| Limit type | enum | DamageTolerant | Six documented types | Works |
| Usage class | enum | I | I, II, III, IV; III/IV use 2/3 limit | Works |
| Drift ratio and utilization | — | Maximum component | Finite, >= 0; satisfied when <= 1 | Works |

## Limits set where the code gives no number

| Rule | Limit used |
|---|---|
| NTC 2018 §4.1.2.3.5.1: no shear resistance without stirrups under a significant tension | Mean tension above fctd = 0.7 · fctm / γc, fctm of [11.2.3a] up to C50/60 and of [11.2.3b] above: the resistance is zero |

## Values without their text at hand

These values are used by the checks, but the standard or the paper they belong to was not available to compare them with. Compare them before relying on them.

| Values | Belong to |
|---|---|
| Strengths, moduli and densities of the timber classes C16 to GL32c | EN 338 and EN 14080 |
| Pile base and shaft factors of De Beer, Broms, Bowles, Kerisel-Caquot and Lancellotta | The papers of the authors |
| Effective-length factors of timber columns in frames | The formulas of Dumonteil |
| Rounding of proposed bar spacings to 25 mm | Our choice, not a rule of the code |

## What is refused by name

What is not checked, or refused, goes in the report among the checks not verified, under the name of its element, or in its notes; nothing here is passed over. Codes: N, NTC 2018; C, Circolare 7/2019; "none": no text gives a rule.

| Not checked | Missing text or datum |
|---|---|
| **Data of any element** | |
| A strength, a dimension, bars, a curve, a length or a class that a check asks for | The datum, named with its element |
| A shape whose data contradict its area and inertias, or that a check is not written for | A shape among those covered |
| A material of no kind of its own (generic) | Its kind: no check is written without |
| A rule that the code of the project does not give | The answer of its module: [codes](codes.md) says each and what is left without it |
| Isolators, results of a pushover in the ordinary checks, results in time | A check that reads them |
| A strengthening of a joint, an infill, a slab or a concrete wall | A check that reads it |
| **Seismic analysis** | |
| Drift, strength or ductility at a limit state without its spectrum | The spectrum of SLD, SLO, SLV or SLC |
| Mass of the modes under that asked, or modes left out | More modes |
| Lateral forces with a long period or an irregular building | The response spectrum, N §7.3.3.2 |
| A period beyond the spectrum | Its end: none beyond |
| θ over the limit of the linear analysis | A nonlinear analysis, N §7.3.1 |
| Drift and θ without storeys, or on one that cannot be followed | Levels with uprights between them |
| A load case with loads that is not among the actions | Its category |
| Loads and earthquake not apart, for the hierarchy of steel | An analysis of the seismic demand |
| **Pushover** | |
| Curve without a collapse, a control point or the storey forces of the modes | A run that ends; ends of the plan that move with the building; a modal analysis |
| Vertical component | A text for it in a pushover: none |
| Need of the adaptive distribution | The answer of the code |
| Hinges of an element that is not concrete, steel or masonry, or not of a shape covered | N §7.3.4, C §C8.7: none |
| Hinges out of the global axes, or without a shear span | An axis along X or Y; bending with shear |
| Hinges of a section that has no reserve, or of a masonry without compression | A section that yields before it breaks |
| Hinges of masonry out of its plane, or with a composite | A law in the text: none |
| Hinges of a new masonry | Its mean strengths |
| Hinges of a reinforced masonry | Its bars, all |
| Drift that limits the masonry at a limit state | The limit in the code |
| **Behaviour factor and secondary elements** | |
| Masonry of more systems in one building | N tab. 7.3.II: a q0 for one alone |
| New masonry with another structure that resists the earthquake, linear | N §7.8.5: a nonlinear analysis, or the datum that it is secondary |
| Existing masonry with another structure that resists | N §8.7.3, C §C8.7.3: none gives q |
| Existing timber or composite structures | C §C8.5.5: none gives q |
| Type of the joints of timber, frames beside concentric bracings | A datum: told by a note |
| A q already composed | Its q0 and αu/α1: told by a note |
| Share of the secondary elements in the strength against horizontal actions, 15 % | N §7.2.3: a capacity of each storey, that no check computes |
| Their connections, and what holds them up while they lean | N §7.2.3, §7.8.5: the data of the connections |
| Ductility of those that are not hinged at both ends, nor columns of dissipative concrete | N §7.3.6.2: the details of their material |
| Vertical loads of secondary shells in the displaced shape | A check of a shell out of its plane by the displacement |
| Regularity declared, with secondary elements | N §7.2.3: a judgement with them; it is a datum here |
| Existing building: secondary elements only where their contribution helps | C §C8.7.3: a comparison of the two analyses |
| Secondary elements in a pushover, or in an analysis of the project | Taken with their stiffness: they resist as the others |
| **Concrete** | |
| Concrete above C90/105 | N §4.1: no strengths |
| Chord rotation at the SLO | C §C8.7.2: none |
| Walls that cannot be followed from the foot to the head | A stack of members of one section and plane |
| Confinement, ductility and sliding of walls of shells; bars of their confined zones | The ends of the wall as data |
| Walls of shells with holes, or of thickness, material or cover that change in a row | A full rectangle of shells of four nodes |
| Shear with torsion of a dissipative wall | N §7.4.4.5: none for the two together |
| Position of bent-up bars in the drawings | The datum |
| Moment of a column or a beam of another material at a node | The hierarchy of nodes of two materials: none |
| Jacket of concrete: shear and torsion over a wrap, redesign, details but the thickness | N §8.7.4, C §C8.7.4.2.1: none |
| Steel jacket or wrap out of the limits of its formula, or on another shape | The datum named, or a formula |
| **Steel** | |
| Class 4 outside I sections, or in compression with bending; round tubes in class 4 | The effective section, EN 1993-1-5 and 1-6 |
| Steels over the grades of the overstrength and of the welds | N §7.5.1, §4.2.8.2: no number |
| Types of structure outside tab. 7.3.II | N tab. 7.3.II |
| Plates on the web panel of a joint | N §7.5.4.4: none; EN 1993-1-8 §6.2.4.1 not in its module |
| Forces of the columns of an inverted pendulum, its θ without storeys | N §7.5: none |
| Bracings leaning between two floors that are not of the kind of bracings; a cross without its other diagonal | The kind of the member; the diagonal in the model |
| Ductility of a member that is not a beam, a column or a bracing | N §7.5: none |
| Fillets of a weld of full penetration | N §4.2.8.2: none asked |
| Anchors: bearing on the concrete and pull-out other than by bond | EN 1992-4, not available |
| **Timber** | |
| Effective length of a beam under other loads | N §4.4: EN 1995-1-1 tab. 6.1 has no other row |
| Sway of a column | That the bracing is there: the datum |
| **Masonry** | |
| Confined masonry | N §7.8.4 sends to EN 1996-1-1 for the strengths, not available |
| Reinforced masonry of an existing building | N §8.7.1: none |
| Slenderness or eccentricity beyond tab. 4.5.III | N §4.5.6.2: not admitted |
| Bending or shear out of the plane without compression, or cracked with bars | N §7.8.2.2.3: a resistance without compression, none |
| Diameters, anchorages, laps and bars between of a reinforced masonry | The data |
| Shear by capacity of a reinforced masonry, when it is not declared | `masonry_capacity_design` |
| Spandrels between openings out of line, cut by a level, or that change along them | A span: none |
| Slabs, vaults and leaning walls of masonry shells; walls that are not a rectangle with rectangular openings | An upright rectangle |
| Composites on a stretch they do not cross, or together with other works or with what holds a spandrel | CNR-DT 200, CNR-DT 215: none for the sum |
| A technique without a number for its type | C tab. C8.5.II |
| **Foundations** | |
| Horizontal resistance of a pile that leans, is cut in more members, or in a ground that changes along it | The formulas of Broms: a straight pile in one ground |
| Differential rotation without the settlement of both footings | Ground and oedometric modulus of each |
| **Wind and snow** | |
| Roofs, canopies and round buildings outside the tables; the largest openings in a roof without its sides; two open faces | C §C3.3.8: the coefficients, or the blockage |
| Snow over the altitude of the zone, when its term is not given | The term in the file of the zone |

## Works on an existing masonry

Circolare 2019 §C8.5.3.1. Tab. C8.5.I gives eight types with their mean values (`masonry_reference`), Tab. C8.5.II the greatest coefficients (`masonry_improvement`). The strengths of the material are those of the type as it is, without what is told in the state.

| Rule | Where | Here |
|---|---|---|
| Good mortar: strengths and moduli; bricks by fm^0.35, fm over 2 N/mm² | Tab. C8.5.II and its text | Built; fm is `mortar_strength` |
| Courses: compression and diagonal shear alone | Text | Built; the shear that the checks read is along the joints, and stays |
| Connection across the wall: strengths, not moduli | Text | Built |
| Of these three at most the two greatest multiply | Text | Built |
| Injections: strengths and moduli, to be measured by tests | Text, note (*) | The coefficient of the table with a note, or the one of the engineer within it |
| Reinforced plaster: strengths and moduli; in place of the connection; not with the repointing; connections across the wall are needed | Text | Built. On one face or on a wall over 0.70 m the text asks for less without a number: the coefficient of the engineer is asked for |
| Reinforced repointing: strengths, half of the increase on the moduli; connections are needed | Text | Built; over 0.70 m as the plaster |
| Headers stiff in shear: the coefficient of the connection on the strengths; bars in tension: on the compression alone | Text | Built; neither counts on a wall that was connected already |
| Greatest coefficient of all together | Last column | Our reading: it holds the whole product, state and works, for each strength |
| A technique without a number in the table | Tab. C8.5.II | Refused by name |
| Less for wedges and thick joints | Notes of Tab. C8.5.I | Not built: the engineer has them in the strengths given |

The limit of the shear by the blocks does not grow with the works: without the strength of the blocks it is 0.065/0.7 times the bare strength of the wall. Composites together with these works are refused by name, and count alone.

Walls drawn with shells have the same state and works, by shell: `shell_masonry_states` and `shell_wall_reinforcements`, see V07k.

## What holds a masonry spandrel

A member has it in `MemberVerificationData::masonry_spandrel`, a shell in `shell_masonry_spandrels`, alike on all the shells of the spandrel.

| Rule | Where | Here |
|---|---|---|
| Compression that an element in tension balances: the least of its capacity and 0.4·fhd·h·t | NTC 2018 §7.8.2.2.4 | `masonry_tied_compression`. The capacity is a force, or area, yield strength and factor of the steel; an element not held at its ends does not count, and a note says so |
| Bending with it | [7.8.5] | The stress block of the walls with fhd. The printed page has fbd under the 0.85 and explains only fhd, in the lines below it: we read fhd, the strength along the axis of the beam |
| Shear of the masonry, h·t·fvd0 | [7.8.4] | Of a spandrel that a bond beam or a lintel resisting in bending carries, held at its ends: `carried`, or the kind of the element in tension. With a tie alone it is asked for by name |
| Shear of the bending at both ends; the least of the two | [7.8.6] | As without the tie |
| Axial force known from the model | §7.8.2.2.4 | Without a tie, as the panels. With one, a compression counts when it is more than what the tie balances; a pull is taken from the capacity of the tie first |
| Strength along the joints, fhk | §7.8.2.2.4, §C8.7.1.3.1.1 | `masonry_horizontal_strength`, of the masonry with its works. The texts give no value and no ratio to fk: asked for by name |
| Existing walls: tension at the ends, the least of fbtd/2 and fv0d + μ·σy/φ | Circolare 2019 [C8.7.1.15] | `masonry_interlocking_tension`, asked with `interlocking` = φ in the state of the masonry. fbt = 0.1·fb, μ = 0.577; σy is half of `pier_stress`, given, or for a spandrel of shells read from the piers beside the openings over and under it: the least of their mean stresses at mid-height in the same case, told in a note; fv0d is left out where Tab. C8.5.I has no fv0 |
| Bending with that tension | §C8.7.1.3.1.1 | Plane section with the axial force of the model. When the joints slide the tension is constant on the rest of the section, without a limit on its strain; when the blocks break the section is elastic up to the first crack, or cracked if that resists more |
| Existing walls beside an element in tension | §C8.7.1.3.1.1 | [7.8.5], and the blocks do not add to it |
| Existing walls: diagonal cracking | [C8.7.1.16] | `masonry_diagonal_shear`, with `masonry_diagonal_strength` = τ0 times the coefficient of the works; σ0 is the compression along the beam in the model, or zero. It takes the place of [7.8.4]. A regular masonry (Tab. C8.5.I gives it fv0) without τ0 goes by [C8.7.1.17] within [C8.7.1.18], `masonry_stepped_shear`, with φ of its state and fb; where both are given τ0 counts, that the text has as generally more cautious. An irregular one with φ asks for τ0 |
| Residual shear with a lintel, and limits of the rotation | §C8.7.1.3.1.1 | In the hinges of a pushover, see [below](#hinges-of-masonry); the linear checks do not count them |
| Shear and bending across the plane without compression | — | The texts say nothing: open by name |
| Composites on the same spandrel | — | Refused by name together with these data; alone they count as before |

## Diagonal cracking of the piers

§C8.7.1.3.1.1, for members and shells. Where τ0 is given, or φ and fb of a regular masonry, the shear in the plane is the least of the sliding of §7.8.2.2.2 and of the diagonal, the same [C8.7.1.16]–[C8.7.1.18] of the spandrels, with σ0 = N/(l·t) and b = h/l within 1 and 1.5; the row has the value of the diagonal too. h is the free height of the wall: of a pier of shells beside an opening that of the storey, on the safe side. Without those data the sliding stands alone, as before. The limit of the blocks is 0.065·fb/0.7, [C8.7.1.14]; before it was 0.065·fb, as for a new masonry, and existing walls held by it now resist more. Our readings with a composite: a mesh, or sheets with level strips, add to the least of the two; sheets that are only upright do not pass the diagonal.

## Hinges of masonry

`member_section_hinges` on a member of masonry, existing (in a building told as existing) or new; walls of shells have no hinges.

| Rule | Where | Here |
|---|---|---|
| Strengths of a nonlinear analysis: means over the confidence factor alone | §C8.7.1.3.1.1 | The partial factor is left out of the hinges only. Of the sliding the friction too is over the confidence factor, as over the partial one in the linear checks |
| Law: elastic, then level at the least of the mechanisms | §C8.7.1.3.1.1 | Moment of the end section, V·LV for the shears, with LV = M/V and the axial force as in A26. Piers: bending, sliding, diagonal; spandrels: bending with what holds them, diagonal. The hinge is a thousand times stiffer than the member: ours |
| Rotation of the chord at the SLC, [C8.7.1.13] | §C8.7.1.3.1.1 | `masonry_chord_rotation`: piers 0.01 in bending and 0.005 in shear; spandrels 0.02 with an element in tension, 0.015 without, 0.005 for the diagonal. For the diagonal each end is compared by itself, and the greater of the two counts. With `hollow_blocks` in the state, the modern hollow blocks, 0.004 for the diagonal |
| Residual shear of a spandrel | §C8.7.1.3.1.1 | `lintel` of its data: reinforced concrete or steel 60 %, timber 40 %, arch 10 %. When the diagonal is the least the law drops to that share at its limit rotation and keeps it up to 0.015; then nothing is left |
| New masonry: strengths | NTC 2018 §7.8.2.2.1, §7.8.2.2.2, §7.8.2.2.4 | Mean ones, without a partial factor: `masonry_mean_compression_strength` and, for a spandrel, `masonry_mean_horizontal_strength` are asked for by name, the text gives no ratio; `masonry_mean_shear_strength`, or fvk0/0.7; the limit of the blocks over 0.7 |
| New masonry: laws | The same, §C7.8.2.2.1 | Piers: bending up to 1.0 % of the height, within 1.25 %·(1 − ν), and sliding up to 0.5 %. Spandrels: [7.8.4]–[7.8.6] with an element in tension and a bond beam or a lintel, with the rotations of the piers by the analogy of §7.8.2.2.4; without them refused by name. ν goes by the axial force of the model |
| Reinforced masonry | §7.8.3.2.1, §7.8.3.2.2, §C7.8.3.2.1 | `masonry_reinforcement` of the member: bars at the two edges and horizontal ones, mean yield strength, 200 GPa where no modulus is given. Bending by plane sections, 0.0035 and 0.01, up to 1.6 % within 2.0 %·(1 − ν); shear [7.8.7]–[7.8.10] up to 0.8 %, with the horizontal bars from 0.04 % on (§4.5.7), and without the masonry in a pulled pier: the latter ours. Piers of new buildings alone. For the linear checks see [below](#reinforced-masonry) |
| Checks in the plane at the target | §C8.7.1.3.1 | Left to the hinges when both ends have them, and a note says so; the rotations of these hinges have no rows, the capacity is that of the building. Compression, bending and shear across the plane are checked with the partial factor too |

Not derived, with the reason: no mean strengths of a new masonry, bars not all given or on an existing masonry or a spandrel, no type given, no τ0 nor φ with fb, composites, bending out of the plane, no compression in a pier, data of the spandrel not complete. The kinematic checks of [C8.7.1.4], to which the confidence factor goes directly, are not built.

## Reinforced masonry

`masonry_reinforcement` of a pier of a new masonry, in the checks of an earthquake: §7.8.3.2 is of its chapter. In the other combinations, for a spandrel, an existing masonry or one with a composite, or without `characteristic_yield_strength`, the masonry is checked alone and a note says so. The section is that of the hinges, `ReinforcedWall`, with fd, fvk/γM and fyk/1.15.

| Rule | Where | Here |
|---|---|---|
| Bending in the plane | NTC 2018 §7.8.3.2.1 | Plane sections, 0.85·fd on 0.8 of the neutral axis, 0.0035 and 0.01; bars at the two edges, in compression too. An axial force that the section cannot carry is a failed check |
| Shear | §7.8.3.2.2 [7.8.7]–[7.8.10], §4.5.7 | σn on d·t. The horizontal bars count from their least share on. Pulled, the masonry gives nothing: ours |
| Shear by capacity | §7.8.1.6, §7.8.1.7, tab. 7.2.I | With `masonry_capacity_design` of the project, at the SLV of a dissipative structure: 1.5 times the shear with which the first end has its bending resistance, M/V being that of the analysis, and no less than the analysis. The bound of the non-dissipative demand is not taken. Without it a note says that the shear is that of the analysis |
| q0 of the building | §7.8.1.3, tab. 7.3.II | See "Behaviour factor of the building" |
| Bending out of the plane | §7.8.3.2.3 | The same section across, with half of the bars at `face_distance` from each face; without that datum the masonry alone, with a note. No eccentricity is added to the moment of the model. The slenderness stays in the compression |
| Shear out of the plane | — | The text gives none with bars: that of the masonry alone, and not verified where the moment leaves no compressed part |
| Least and greatest bars | §4.5.7, §7.8.6.2 | A row for each: horizontal 0.04–0.5 % and 60 cm, vertical 0.05–1.0 %, 2 cm² at each edge, 4 m between them. In every ultimate combination. Diameters, anchorages, laps and bars between the edges are not in the data: a note says it |

Confined masonry (§7.8.4) is not built: a building whose drift is that of a confined masonry has it among the checks not verified, with the text that is missing, and its panels are checked without what confines them. §C7.8.4 gives the ultimate displacements at the SLC, 1.2 % in bending with ν ≤ 0.2 and 0.5 % in shear, and sends to EN 1996-1-1 for the strengths, which is not available here. Its q0 is held as above: 2.0, or 3.0 with the capacity design, and αu/α1 of 1.6 or 1.3 without a nonlinear analysis.

## Behaviour factor of the building

At the SLV of a dissipative structure, once for the building and along both axes of `ProjectData::behaviour` (`behaviour.rs`). Beyond the greatest values the
seismic analysis is not verified, by name; a lesser q0 is admitted. αu/α1 over the value given without an analysis is told by a note, because only
a nonlinear analysis gives it.

| Building | Where | Here |
|---|---|---|
| New masonry | NTC 2018 §7.8.1.3, tab. 7.3.II | q0 up to 1.75 ordinary, 2.5 reinforced, 2.0 confined, 3.0 for the last two with `masonry_capacity_design`; αu/α1 1.7, 1.5, 1.6 and 1.3 without an analysis, never over 2.5; in an irregular plan half way to 1 (§7.3.1) |
| Existing masonry | Circolare 7/2019 §C8.5.5.1 | q0 up to 2.0 for stone and solid bricks, 1.75 for blocks with more than 15 % of holes: the least of the walls holds, and over 1.75 every wall must say its type. αu/α1 1.5. A quarter less when irregular in elevation, in place of 0.8. The text says nothing of the plan |
| Masonry of more systems | tab. 7.3.II | Not verified: the table has a q0 for one system alone |
| Masonry with another structure | NTC 2018 §7.8.5, §8.7.3 | Columns, walls and bracings of another material that can take the earthquake ask for a nonlinear analysis; a column hinged at both ends takes none. One storey over the masonry is admitted with q up to 2.5. An existing one is not verified: no text gives its q. What is declared secondary is left out: [secondary elements](#secondary-elements) |
| Concrete | §7.4.3.2, §7.3.1 | q0, αu/α1 and kw of the system, layout, class and walls declared |
| Steel and composite | §7.5.2.2 | Frames 5.0 and 4.0, other concentric bracings 4.0, V 2.5 and 2.0, pendulums 2.0; the bracings are those of the model. With concentric bracings αu/α1 over 1 is only for those together with frames: a note says that the data do not tell it |
| Timber | tab. 7.3.II | 5.0 and 3.0, the greatest of all; a note says that the data do not tell the type |
| Existing concrete and steel | Circolare §C8.5.5.2 | A note when q is over 3.0, to be justified; timber and composite not verified: the text gives none |

A q typed in, or given with the hazard of the site, does not say its q0: one note tells it for every new structure and for a masonry; for the existing ones
of concrete and steel it is compared. The q0 of a dissipative steel member (`steel_ductility`) asks for its class: where it differs from the greatest q0 of the
steel systems declared along X and Y it has a row, not satisfied when it is the lesser. A declaration whose material is not
in the model is told by a note. The type and the layout are those declared, not read from the model.

## Secondary elements

`MemberVerificationData::secondary` for a member and `secondary_shells` of the project for a shell say that they carry weight alone (NTC 2018 §7.2.3), as the columns of concrete beside a masonry that takes the whole earthquake (§7.8.5). In the response spectrum and in the lateral forces (`secondary.rs`):

| What the text asks | Here |
|---|---|
| Their stiffness may be left out | The earthquake is analysed with uprights that keep their axial stiffness alone, braces and shells with none; the vertical loads with the whole model. What a secondary wall of shells holds up stands on posts along its upright edges |
| Up to 15 % of the stiffness of the primary ones | A row for each storey, X and Y: their part of the storey shear over that of the others, when all have their stiffness, under forces that grow with mass and height |
| Vertical loads in the shape displaced at the SLC, §7.3.3.3 | Uprights: 1.25 times the displacement of the SLV, with its μd, between their ends, stretched to the storey when they are cut; N·δ is added to the bending in the checks of strength at the SLV, whole at each held end and none at a hinge |
| Details of the ends, §7.4.4, §7.4.6 | Those of every column of dissipative concrete, secondary too; the shear by capacity and the hierarchy are of the primary ones |
| Strength up to 15 %, connections, regularity, ductility of the others | Not verified, by name: [what is refused](#what-is-refused-by-name) |

In a pushover and in the cases and combinations of the project they are counted with the others, and the report says so.

## The curve of a building of masonry

Of every model with hinges in its masonry; the curves of the others are as before.

| Rule | Where | Here |
|---|---|---|
| Principal forces, new | NTC 2018 §7.3.4.2, §7.8.1.5.4 | In the shape of the fundamental mode from 60 % of the mass, not 75; else the storey forces of the linear dynamic analysis, due beyond 1.3·TC too. A note gives the forces and the mass of the mode |
| Principal forces, existing | §C8.7.1.3.1 | Those of the linear static analysis, the first of the group, whatever the mass of the mode; beyond 1.3·TC the storey forces, which the text does not lift |
| After its limit rotation a pier has no shear and keeps its axial force | §C8.7.1.3.1, §C7.8.1.5.4 | At the first end at its limit the moments of both fall, with the control point still, and the other hinges take what they can. Only of members whose two ends have the law of the section, or do not bend: otherwise, and for hinges given by the engineer or of other materials, the curve ends there |
| SLC: 80 % of the greatest base shear, or the limit rotation in all the piers of a storey in a wall | The same | The lesser. A wall is the piers in one vertical plane, within half of their thickness, and every wall counts. Piers without a law are left out of the condition: it comes sooner |
| The second condition left out | The same | `masonry_piers_left_out` of the project, with infinitely stiff floors or a single wall: told in a note |
| Bilinear curve | NTC 2018 §7.8.1.6; §C8.7.1.3.1 | Up to the SLC, through 0.7 of the greatest shear in a new building, through 0.6 in an existing one, whose text sends to §C7.3.4.2 |
| SLV | The same | Three quarters of the displacement at the SLC |
| SLD, existing | §C8.7.1.3.1 | The lesser of the elastic limit of the bilinear and the displacement at which all the piers of a storey in a wall have their strength, not before three quarters of the greatest shear. A pier has it when its first end yields |
| SLO, existing | §C8.7.1.3.1 | Two thirds of the SLD |
| SLD and SLO, new | §C7.8.1.5.4, §7.3.6.1 | The lesser of the displacement of the greatest shear and of that at which a storey first goes beyond the drift: 0.002 of its height, 0.003 where every member of masonry has bars, or the limit of the infills when it is less; two thirds of it at the SLO. A note gives the drift. Where the drift of a storey cannot be told it stays not verified |
| Hinges given by the engineer | The same | Their buildings too follow these rules since the curve of a masonry has its own: the end at 80 % of the greatest shear and not at 85, the displacements of each limit state and the rows of q*. **Reports made before with such hinges change**; the rotations keep their rows against the law given |
| q* within 4 at the SLC and 3 at the SLV | NTC 2018 §7.8.1.6, §C7.8.1.6, §C8.7.1.3.1 | A row of its own. For a new building the 3 is a recommendation: it is applied |
| Masonries both existing and new | — | The rules of the existing ones: ours |

## The strengths of an existing masonry

§C8.5.4 and §C8.7.1.3.1.1 start from mean values, over the partial factor and the confidence factor in a linear analysis. The strengths given for a material told as existing are taken as mean values, as given: nothing converts a characteristic one. `masonry_state::strengths` puts the confidence factor with the partial factor, once, and every check of the masonry takes it from there: compression, eccentricity, in-plane bending, shear with its limit on the blocks, spandrels, bearings, wrapped cores, reinforced plaster, meshes and sheets for the part of the masonry. The strengths of what is added are not divided. A note says so for each member. Projects saved with an existing masonry and a factor over 1 have lower resistances than before; a new material, or a factor of 1, changes nothing.

## Jackets on existing concrete

Circolare 2019 §C8.7.4.2.

| Rule | Where | Here |
|---|---|---|
| Steel: Vj with half of the yield strength, [C8.7.4.5] | §C8.7.4.2.2 | `steel_jacket_shear`, θ of the stirrups; the sum stays within the struts of the concrete: our reading, the text sets no limit |
| Steel: strength of the confined concrete, [C8.7.4.6], [C8.7.4.7] | §C8.7.4.2.2 | `steel_jacket_confinement`: the ratio fcc/fc, with fc the mean strength over the confidence factor, multiplies the design strength. It counts while the whole section is compressed: our reading, as for the composites |
| Steel: ultimate strain [C8.7.4.8] | §C8.7.4.2.2 | `steel_jacketed_concrete`, read by the hinges from the section (A26): the ultimate curvature with the confined concrete and 4 % for the bars gives θu by [C8.7.2.5] and [C8.7.2.6]. Our readings: the strain at which the stress stops growing is that of NTC 2018 [4.1.10], and the greater between this θu and the one of the formula without the jacket is kept, since the jacket takes nothing from the member. My and θy stay those without it |
| Steel: laps of the bars | §C8.7.4.2.2 | `steel_jacket_holds_lap`, from `WrappingData::steel_lap` (length of the jacket, rows of high-strength bolts): half of the lap beyond it, two rows within it, at the base of a column one at its top and one at a third. The text gives no tolerance for the rows: a twentieth of the lap is ours. Where bars are lapped and this is not met, θu is the one without the jacket and the report says so |
| Reinforced concrete: 0.9 of the shear, of My and of θy of the whole section, θu as it is | §C8.7.4.2.1, [C8.7.4.1]–[C8.7.4.4] | `concrete_jacket`, from `MemberVerificationData::concrete_jacket`; the member has the section, the material and the bars of the jacket, the datum those of the old column |
| Reinforced concrete: the lesser of the two concretes, or the new one where they differ little | §C8.7.4.2.1 | `alike_concretes`, told by the engineer: the text gives no measure |
| Reinforced concrete: old strengths over the confidence factor, and over the partial factor too where it is said | §C8.7.4.2.1 | The old bars have the partial factor in shear and not in bending, as we read the text; the concrete has it in both |
| Reinforced concrete: the permanent loads on the old part alone, the others on the whole section | §C8.7.4.2.1 | `permanent_compression` is asked for and used as given, without factors for the actions. The whole section is checked with the compression of the analysis and with that less the permanent one, and the old column under the permanent one alone |
| Reinforced concrete: the thickness lets the bars, the stirrups and an adequate cover in | §C8.7.4.2.1 | `concrete_jacket_thickness`: from the face to the inner side of the innermost bar, inside the cover given and the stirrups. The other limits on bars and stirrups are of columns of one casting, and the text does not extend them: not verified by name |
| Reinforced concrete: hierarchy at the nodes | [C8.7.4.2] | The column enters ΣMc with the capacity of its bending check, 0.9 of the whole section, the lesser with the compression of the analysis and with that less the permanent one |

In bending the bars of a jacketed column have one strength, the greater, and those of the weaker steel an area less by as much. For the rotations they keep their area with the lesser strength. Both are on the safe side.
