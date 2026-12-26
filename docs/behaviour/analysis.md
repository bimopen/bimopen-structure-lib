# Analysis

| ID | User action / model content | Expected result | Status | Test |
|---|---|---|---|---|
| A01 | Linear-static spatial-frame analysis | Sparse equilibrium solution with displacements, reactions and member forces | Works | `fixed_portal_under_a_uniform_load` |
| A02 | Model with thousands of nodes | No dense global matrix; scalable sparse solve | Works | `sparse_axial_chain_with_two_thousand_nodes` |
| A03 | Invalid references or non-finite values | Typed localized error, no panic | Works | `zero_length_member_returns_a_typed_error` |
| A04 | Singular or unrestrained model | Typed error with the node and the direction that nothing holds | Works | `unrestrained_model_returns_a_typed_error`, `unconnected_node_reports_the_singular_global_dof`, `a_bar_that_spins_on_itself_names_the_node_and_the_global_direction` |
| A05 | Isolated member Euler check | Critical load and multiplier for documented end conditions | Works | `a_cantilever_column_buckles_at_half_pi`, `a_fixed_pinned_column_buckles_at_the_first_root_of_tan_x_equals_x`, `a_pinned_column_buckles_at_pi`, `a_column_fixed_at_both_ends_buckles_at_two_pi` |
| A06 | General-frame buckling | Elastic/geometric sparse eigenproblem, critical multiplier, normalized mode and equivalent member lengths | Works | `a_cantilever_column_buckles_at_twice_its_height`, `tests/shell_buckling.rs`, `a_fixed_pinned_column_buckles_at_the_first_root_of_tan_x_equals_x`, `a_pinned_column_buckles_at_its_height`, `global_fixed_fixed_without_lateral_mode_returns_a_typed_error`, `global_buckling_requires_compressive_axial_force` |
| A07 | Modal analysis of frame models | Consistent-mass eigenproblem, frequencies, periods, mass-normalized modes and directional participation | Works | `single_axial_mode_matches_hand_calculation_and_participation`, `two_axial_modes_are_ordered_and_partition_total_mass`, `fixed_free_bending_mode_matches_consistent_mass_determinant`, `a_square_cantilever_has_its_modes_in_equal_pairs`, `zero_requested_modes_returns_a_typed_error` |
| A08 | Seismic response-spectrum analysis | User-supplied spectrum interpolation, modal nodal responses and CQC-combined displacements in three directions | Works | `spectrum_interpolates_and_uses_endpoint_values`, `single_mode_response_matches_hand_calculation`, `cqc_correlation_and_sum_match_hand_calculation` |
| A09 | Member response and accidental torsion from spectrum | Recover member, shell and elastic-support internal forces, then compute base shear and torsion from the given share of the orthogonal plan dimension | Works | `cantilever_forces_match_stiffness_times_prescribed_displacement`, `member_response_and_accidental_torsion_match_base_shear_formula`, `shell_base_shear_includes_supported_nodal_internal_forces`, `nodal_spring_base_shear_is_included` |
| A10a | Concentrated nodal masses and rotary inertias | Add six nodal mass components to modal analysis with validation and participation | Works | `nodal_mass_controls_single_axial_mode_and_participation`, `nodal_mass_adds_to_consistent_member_mass`, `nodal_rotary_inertia_controls_torsional_mode`, `negative_nodal_mass_returns_a_typed_error` |
| A10b | Consistent membrane mass of T3 and Q4 shells | Assemble shell mass with stiffness and constraints, then compute modal frequencies and participation | Works | `triangular_shell_mass_matches_static_stiffness_and_participation`, `quadrilateral_shell_mass_matches_static_stiffness_and_participation` |
| A11 | Shell resultant recovery from response spectrum | Recover membrane forces, plate moments and transverse shear for every shell in each seismic direction | Works | `triangular_shell_spectrum_forces_match_constitutive_law`, `quadrilateral_shell_spectrum_forces_match_constitutive_law` |
| A12 | Equivalent static seismic analysis | Compute base shear and height-distributed nodal forces from model weight and spectrum | Works | `static_seismic_matches_base_shear_and_height_distribution`, `the_period_is_that_of_the_main_mode_of_the_direction`, `a_lambda_that_the_code_does_not_give_refuses_the_lateral_forces_alone` |
| A18 | Duncan–Chang nonlinear nodal foundation springs | Linearize each assigned spring with tangent stiffness and the equilibrium offset `Kt·u = P − (q0 − Kt·u0)`, solve the full model and converge on relative displacement and normalized force residual. A −30 kN spring matches the inverse response; elastic models return directly and invalid data/non-convergence are typed errors. | Works for monotone springs with one selected DOF per node; hysteresis, cyclic response and nonlinear combinations are not included | `nonlinear_foundation_solver_matches_inverse_duncan_chang`, `elastic_node_returns_directly_and_invalid_nonlinear_data_is_rejected`, `nonlinear_foundation_reports_nonconvergence` |
| A19 | Accidental eccentricity | Torque of each level, lateral force times the share of the dimension across it that the code gives (`accidental_eccentricity`), as nodal forces without resultant | Works | `the_eccentricity_is_a_torque_without_resultant`, `the_accidental_eccentricity_loads_the_corner_columns` |
| A20 | Force, drift and θ of a storey, shell walls included | Force through a section of the storey, mean drift of its floors, θ = P·dEr/(V·h); 1/(1 − θ) on the horizontal effects where the code asks for it (NTC 2018: from 0.1) | Works | `a_storey_of_shell_walls_carries_what_is_above_it`, `lateral_forces_become_combinations_that_the_checks_can_run` |
| A21 | Spectra of a site and causes of the vertical component | Soil categories, shapes, ordinates, the longest period and limits of q are answers of the selected code (`SeismicRules`); a building whose main horizontal mode is slower than its spectrum is not verified (`a_spectrum_ends_where_the_code_says`, `a_building_slower_than_the_spectrum_is_not_verified`); a category or a q it does not have is refused by name, and the Eurocodes give no spectra. `SeismicAction::from_project` takes the code of the spectra (`spectrum_code`: the id given for them, else that of the project). The limits beyond which the vertical component is due are of the code too, their causes read from the members; a silent code leaves it not verified. A structural behaviour of the project (`structural_behaviours`) bounds q at the SLV. `SeismicSite` gives the analyses the spectra of the hazards saved in the project (`site_hazards`), and the checks of walls and infills the elastic one of the SLV | Works | `the_vertical_spectrum_and_the_limits_of_q`, `the_spectra_are_those_of_the_code_of_the_project`, `the_demand_of_a_project_takes_the_spectra_of_its_site`, `a_structural_behaviour_bounds_the_q_of_the_project_and_agrees_with_its_checks`, `a_code_silent_on_the_vertical_component_leaves_it_not_verified`, `long_spans_cantilevers_and_floating_columns_ask_for_the_vertical_component` |
| A22 | Seismic masses of the loads | One function for modes and static analysis: loads on nodes, along and at points of members by the lever rule, on shells and their edges, downward only; shells weigh in any position. In the seismic demand the code gives the part of each action that is a mass (`seismic_mass_factor`): NTC 2018 [2.5.7] counts no prestress, the Eurocodes want φ and refuse the variable loads without it | Works | `tests/seismic_masses.rs`, `a_two_way_floor_has_its_mass`, `a_hung_load_has_its_mass_in_the_static_analysis` |
| A23 | Capacity curve of plastic hinges | Forces in a fixed pattern after the vertical loads, driven by the displacement of the control point from one hinge event to the next: the curve descends with the hinges, and ends at the end of a hinge's law, but for the panels of masonry that it goes on without ([The curve of a building of masonry](checks.md#the-curve-of-a-building-of-masonry)), or at the share of the strength that the code gives (NTC 2018: 0.85, masonry 0.80) | Works | `one_storey_follows_the_descending_branch_to_its_target`, `two_storeys_have_two_distributions_and_a_soft_storey` |
| A24 | Seismic pushover (`SeismicMethod::Pushover`) | NTC 2018 §7.3.4.2: a principal distribution (mode shape; storey forces of the modes above 1.3·TC or below 75 % of the mass; a building of masonry has [its own rule](checks.md#the-curve-of-a-building-of-masonry)) and uniform accelerations, both senses, both sides of the accidental eccentricity; the displacement followed is that of the centre of mass of the last level and, where the plan has a depth, of its two edges, and the checks take the worst. A turret (less than half the plan of the level below and, with what is above, less than a tenth of the mass) is not the last level | Works | `two_storeys_have_two_distributions_and_a_soft_storey`, `a_long_period_asks_for_the_storey_forces_of_the_modes`, `the_accidental_eccentricity_loads_one_side_first`, `the_worst_control_point_of_the_last_level_is_taken`, `an_edge_that_goes_back_gives_no_curve`, `a_turret_is_not_the_last_level` |
| A25 | Equivalent bilinear system and target displacement | The secant and the strength left of the bilinear system, the demand of the inelastic one and when the adaptive distribution is due are of the code (NTC 2018: Circolare 7/2019 [C7.3.3]-[C7.3.8], method A), on the elastic spectrum of each limit state; with a silent code the pushover is not run and the report says so | Works | `tests/sample_pushover.rs`, `a_pushover_on_which_the_code_is_silent_is_not_run_and_not_verified`, `the_bilinear_system_of_a_curve_that_descends`, `one_storey_follows_the_descending_branch_to_its_target` |
| A26 | Hinge laws from the section (`member_section_hinges`) | Piers and spandrels of masonry: see [Hinges of masonry](checks.md#hinges-of-masonry). Reinforced concrete: Circolare 7/2019 §C8.7.2.3, rectangular beams and columns: φy and My with the bars at yield, θy [C8.7.2.7a], θu [C8.7.2.1] with [C8.7.2.2]-[C8.7.2.4], checked at the SLC, the SLV and the SLD and not verified at the SLO, of which the text says nothing; for the axial force of the full gravity combination and LV = M/V of uniform horizontal accelerations on the elastic structure; the given strengths count as means, over the confidence factor. The hinge gives what the elastic member does not, LV/3EI and, with shear areas, 1/(G·As·LV) for a unit moment. The law does not follow the axial force of the pushover: when at the target of a run My or θu for that force differ by a tenth or more from those used, or the section gives no law there, the member is reported with the force and the change; the tenth is a convention of ours. Jackets of steel and of reinforced concrete enter the law, see [Jackets on existing concrete](checks.md#jackets-on-existing-concrete); where they cannot, the member is reported. An end that the horizontal accelerations do not bend, like a free head, has no hinge. Walls, other shapes and steel, whose ultimate rotation the text leaves to another standard, are reported | Works | `tests/section_hinges.rs` |
| A27 | Earthquake of a saved project | `verify_project_seismic`: spectra of the hazards of the site (A21), factors, share of the components, eccentricity and masses of the code of the project, choices of `seismic_analysis` (load cases by kind, category of use and, for the codes that reduce the masses by storey, φ of EN 1998-1 (4.2) as given: without it the general Eurocodes and the Italian annex in force refuse, and only the draft annex of 2024, that calls itself a draft, has its own 1.00; method, modes, infills); what is missing is refused by name, and so is a load case listed twice or that the project does not have; one that has loads and is not listed is left out and the report names it. The program runs it beside the static checks when the project has `site_hazards`; without them it stays on the static checks, and `seismic_demand` takes the spectra it is given | Works | `a_saved_project_is_verified_for_the_earthquake_of_its_site`, `a_loaded_case_that_nobody_listed_is_named`, `a_case_listed_twice_or_out_of_range_is_refused_by_name`, `the_shares_and_the_masses_are_those_of_the_code`, `the_storey_factor_of_a_load_reaches_the_masses_of_the_eurocodes`, `the_draft_alone_has_a_storey_factor_of_its_own`, `a_saved_project_with_the_hazards_of_its_site_is_checked_for_the_earthquake` |

## Parameter checklist

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Load case | index | 0 | Existing case | Works |
| Solver tolerance | relative residual | 1e-10 | Finite, > 0 | Works |
| Maximum iterations | count | 100000 | > 0 | Works |
| P–Delta displacement tolerance | relative increment | 1e-6 | Finite, > 0 | Works |
| P–Delta maximum iterations | count | 50 | > 0 | Works |
| P–Delta formulation | enum | Chord | Chord or Frame | Works |
| Shell membrane initial stress | N/m | Current P–Delta iteration | T3 constant field; Q4 at each 2×2 Gauss point; compression positive | Works |
| Frame-pushover control node/DOF | index | 0 / UX | Existing node; UX…RZ | Works |
| Frame-pushover maximum factor | — | 2 | Finite, > 0 | Works |
| Plastic-hinge member/end | index | Selected / I | Existing member; I or J; more than one for each member | Works |
| Plastic-hinge rotation | global DOF | RY | RX, RY or RZ | Works |
| Plastic-hinge material | index | 0 | Existing bilinear uniaxial material | Works |
| Link P–Delta formulation | enum | None | None, Chord or Frame; applied at each nonlinear iteration | Works |
| Fibre-derived hinge capacity | moment, rotation | Initial/final branch intersection | Non-negative post-yield slope below initial; positive yield before last point | Works |
| Nonlinear foundation DOF | index | UZ | UX…RZ | Works |
| Nonlinear foundation ultimate force | N | 100000 | Finite, > 0 | Works |
| Nonlinear foundation initial stiffness | N/m, N·m/rad | 1e6 | Finite, > 0 | Works |
| Nonlinear foundation displacement/force tolerances | relative | 1e-6 | Finite, > 0 | Works |
| Nonlinear foundation maximum iterations | count | 50 | > 0 | Works |
| Nonlinear time-history tolerances | relative | 1e-8 | Finite, > 0; checked on displacement increment and residual | Works |
| Nonlinear time-history maximum iterations | count | 50 | > 0; committed state advances only after convergence | Works |
| Applied compression | N | None | Finite, > 0 | Works |
| Cyclic deformation history | deformation | Five-point tension/compression cycle | Finite values separated by spaces, commas or semicolons | Works |
| Cyclic post-yield tangent | response/deformation | From the points at yield and at the end | 0 <= K2 < E; no softening | Works |
| Cyclic-link control node/DOF | index | Link end / UX | Existing node; UX…RZ; imposed displacement | Works |
| Cyclic-link history | displacement | Five-step tension/compression cycle | Finite prescribed values; plastic state committed after convergence | Works |

## General-frame buckling checklist

A06 covers frame members and shells. Elastic stiffness, releases, elastic supports, elastic links and rigid-link transformations are one assembly, shared with the static solver and the modes (`an_elastic_link_props_a_column_that_buckles`, `an_elastic_link_stiffens_the_modes`); the reactions of a spectrum count the links that reach a support (`an_elastic_link_to_the_ground_has_its_share_of_the_reactions`). Geometric stiffness uses the member axial force from the selected static case, with the standard Euler-beam matrix for frame members and the translational matrix for trusses; a shell adds the one of its membrane forces, thermal ones included, on the three translations, shared with the second-order analysis. The buckling of plates is that of the mesh given: a bent half wave needs several elements. Null-geometric rigid-body rows receive a small elastic regularization without changing Kg. The critical multiplier and its mode come from block Lanczos on K⁻¹·Kg with one skyline LDL^T factor of K; a Sturm count confirms that no smaller positive multiplier exists. Equivalent length is sqrt(pi²·E·Imin/(alpha_cr·N)) for members in compression.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Static load case | index | Current case | Existing solved case | Works |
| Axial force per member | N | Static member end forces | Finite; compression positive in Kg | Works |
| Elastic and geometric matrices | Sparse | Condensed and transformed like static stiffness | No dense global matrix | Works |
| Critical multiplier alpha_cr | — | Block Lanczos, Sturm count | Finite, > 0; vector error 1e-9 in the norm of K | Works |
| Normalized buckling mode | nodal DOF vector | Maximum absolute component = 1 | Same constraints as static model | Works |
| Equivalent member lengths | m | sqrt(pi²·E·Imin/(alpha_cr·N)) | Only members with N > 0 | Works |
| Shell geometric stiffness | N/m | Membrane forces of the static case | Triangles and quadrilaterals; compression positive in Kg | Works |

## Modal analysis checklist

A07 covers frame models without shells. Consistent member mass includes axial, torsional and bending contributions, the transverse mass once, from the shape of the deflection, and is condensed/transformed with the same releases and constraints as stiffness. The modes come from block Lanczos on K⁻¹·M with one skyline LDL^T factor of K; a Sturm count confirms that none is missing, repeated ones included. A part that nothing holds has a mode at frequency zero, exactly: its strain energy cancels within rounding. The response spectrum, the static seismic analysis and the seismic demand refuse it and name the node and the direction that move most (`free_motion.rs`). Joints that only spin, as those of hinged members and trusses do, move nothing: they are no mode and no refusal (`idle_spins.rs`). Frequencies use f = sqrt(lambda)/(2 pi), periods T = 1/f and directional participation Gamma²/M_total after normalization phi^T M phi = 1.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Consistent member mass | kg, kg·m² | rho·A·L and section inertias | Positive definite after condensation | Works |
| Eigenvalues and residual | rad²/s², — | Block Lanczos, Sturm count | lambda >= 0; vector error 1e-9 in the norm of K | Works |
| Frequency and period | Hz, s | sqrt(lambda)/(2 pi), 1/f | Frequency >= 0; infinite period at zero | Works |
| Mass-normalized mode shapes | nodal DOF vector | phi^T M phi = 1 and M-orthogonal | Same constraints as static model | Works |
| Directional participation | — | Gamma_x/y/z²/M_total_x/y/z | Cumulative values in 0…1 within tolerance | Works |
| Shell and concentrated nodal masses | — | Not covered by A07 | Separate behaviour rows | Works |

## Response-spectrum checklist

A08 uses the frame modes from A07. Spectrum ordinates are project data with linear interpolation in period and constant endpoint extrapolation. Each modal nodal response is phi·Gamma·Sa(T)/omega². CQC uses rho_ij = 8·xi²·(1+beta)·beta^1.5 / [(1-beta²)² + 4xi²·beta·(1+beta²) + 8xi²·beta²] and combines every nodal displacement component independently.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Spectrum points | s, m/s² | Two or more project points | Strictly increasing finite periods; finite ordinates | Works |
| Spectrum interpolation | m/s² | Linear in period | Constant outside endpoint range | Works |
| Modal participation factors Gamma | — | A07 output | Finite | Works |
| Modal nodal response | m, rad | phi·Gamma·Sa/omega² | Same constraints as modes | Works |
| CQC nodal displacement | m, rad | sqrt(sum_i,j rho_ij·u_i·u_j) | Independent per direction and DOF | Works |
| Member-force response and accidental torsion | — | Covered by A09 | Separate behaviour rows | Works |

## Member response and accidental-torsion checklist

A09 recovers member end forces from CQC displacements with the same local stiffness, release recovery and coordinate transforms as the static solver. Accidental torsion is reported separately as base shear times the given eccentricity times the orthogonal plan dimension; A19 applies it storey by storey.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| CQC displacement vector | nodal DOF vector | A08 output | Same mesh and constraints | Works |
| Local and global member end forces | N, N·m | k_local·u_recovered | Same release recovery as static analysis | Works |
| Base shear by direction | N | Sum of supported-node internal forces | Finite | Works |
| Plan dimensions | m | Bounding box of model nodes | Finite, >= 0 | Works |
| Accidental torsion | N·m | e·D_orthogonal·base_shear | Reported separately, no member redistribution | Works |

## Concentrated nodal-mass checklist

A10a adds six nodal values to the global mass matrix: translational masses in kg and rotary inertias in kg·m². Values are node data, zero when not given, and included in modal participation and response spectrum.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Nodal masses MX/MY/MZ | kg | 0 | Finite, >= 0 | Works |
| Nodal rotary inertias IX/IY/IZ | kg·m² | 0 | Finite, >= 0 | Works |
| Mass matrix contribution | diagonal DOF | Added to global mass before constraint transform | Same constraints as static model | Works |
| Modal frequencies and participation | Hz, — | A07 output with nodal mass | Hand-calculated one-DOF cases | Works |
| Invalid negative values | kg, kg·m² | Typed error | No panic or silent clamp | Works |

## Shell-mass checklist

A10b assembles consistent membrane mass in all three translation axes, alongside the existing shell stiffness and foundations. T3 uses rho·t·A/12 with diagonal 2 and off-diagonal 1. Q4 integrates rho·t·Ni·Nj·det(J) with the bilinear shape functions at the same 2×2 Gauss points used for stiffness. Modal frequencies are checked against static stiffness and one free DOF, and participation against the total mass.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Shell area and thickness | m², m | Existing T3/Q4 data | Finite, > 0 | Works |
| T3 mass matrix | kg | rho·t·A/12·[2,1,1] | Symmetric positive | Works |
| Q4 mass matrix | kg | 2×2 integration of rho·t·Ni·Nj·det(J) | Symmetric positive | Works |
| Constraint and foundation handling | — | Same as static analysis | Same DOF transformation | Works |
| Modal frequencies and participation | Hz, — | Static stiffness and one free DOF | Hand-calculated cases | Works |
| Shell force recovery in spectrum | — | Covered by A11 | Separate behaviour row | Works |

## Shell response-spectrum checklist

A11 uses the same recovery convention as A09: shell resultants are evaluated from each directional CQC displacement vector with the static local constitutive matrices and no thermal load. Every shell has one result per seismic direction; member recovery remains available when the same model contains shells.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Directional CQC displacement | m, rad | A08 output | Same mesh and constraints | Works |
| Membrane forces F11/F22/F12 | N/m | Static T3/Q4 constitutive recovery | Finite | Works |
| Plate moments M11/M22/M12 | N·m/m | Static T3/Q4 bending recovery | Finite | Works |
| Transverse shear V13/V23 | N/m | Static T3/Q4 Mindlin recovery | Finite | Works |
| Mixed member-and-shell models | — | Both element result arrays | Same model indices | Works |

## Equivalent static seismic checklist

A12 uses Fh = Sd(T1)·W·lambda/g and Fi = Fh·zi·Wi/sum(zj·Wj). Weights include self weight, permanent nodal/distributed/surface loads and concentrated nodal masses. Sd already holds q. Period comes from input or from the mode with the greatest mass along the direction, computed with the masses of the weight case; modes are added until none of those left out can carry more. Without a lambda given or a code that gives it the analysis is refused, and with it the seismic demand by lateral forces or with accidental torques. The NTC 2018 and Eurocode plugins supply 0.85 when T1 < 2·TC and at least three levels exist, otherwise 1.0; along Z it is 1.0 whatever the code (NTC 2018 §7.3.3.2 reduces the horizontal action); an explicit manual override always wins. Equal-height distributions use weight proportions when the height denominator is zero.

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Seismic direction | enum | X | X, Y or Z | Works |
| Period T1 | s | First computed mode | Finite, > 0 | Works |
| Characteristic period TC | s | 1.0 when lambda is 1.0 | Finite, > 0 | Works |
| Lambda override | — | Active normative plugin, 1.0 with an issue when it gives none; 1.0 along Z | Finite, > 0 | Works |
| Weight case | index | Active case | Existing case | Works |
| Total weight and base shear | N | Model and spectrum | Finite, > 0 | Works |
| Height distribution | N per node | z·weight / sum(z·weight), or weight fraction at equal height | Sum equals base shear | Works |
