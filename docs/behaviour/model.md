# Model and geometry

| ID | User action / model content | Expected result | Status | Test |
|---|---|---|---|---|
| M01 | Nodes with 3D coordinates | Six degrees of freedom per node, SI units | Works | `cantilever_tip_deflection_matches_euler_bernoulli_formula` |
| M02 | Spatial beams and columns | Two-node elastic member with six local actions | Works | `fixed_portal_under_a_uniform_load` |
| M02b | Turn of a member's section about its own axis | Local y and z turn by the angle, counter-clockwise seen from the end of the member | Works | `tests/member_angle.rs` |
| M02c | Turn, mirror and copy of a model | Angles of the sections, spans of the floors, loads and settlements follow; in a mirror moments, rotations and torques turn over and the faces of the shells stay. Supports, springs, masses, links and plastic hinges of one direction turn by right angles, and any other turn of them is refused. In a mirror the bars, the faces against the ground and the sections that are not the same on the two sides (angles, channels, polygons) change side, the section as a new one of the model; one known only by its numbers has no shape to reflect. A plastic hinge keeps its end and its law, the same in both senses; copies and blocks carry the hinges, and the cleaning keeps their laws. They carry too the reinforcement, the cover and the verification data that a member has of its own; without them it reads the defaults of the project it is in. A block brings the kind and strengths of its materials and the shapes of its sections: an equal material or section of the model with other data beside it stays, and the block adds its own, a material with a number after the name when this is taken. A block brings all that is on its elements, with the types it names of the other catalogues, joined to an equal one of the model; the settings of its project stay behind. Named, as not brought: the places of the sections of project elements, its own instances, a level that the model has not got at that height, and what it says otherwise of a load case already there | Works | `a_block_leaves_out_nothing_that_is_on_its_elements`, `tests/transforms.rs`, `tests/mirrored_sections.rs`, `tests/moved_hinges.rs`, `tests/moved_members.rs`, `oblong_sections_follow_a_turn_and_a_mirror`, `a_turned_floor_loads_the_same_beams`, `a_torque_and_its_couple_agree_in_the_mirror` |
| M02f | Model derived again from the project | `project_store::rebind`: every stored index goes to the element with the same identity, whatever the order; see [below](#a-model-derived-again) | Works | `tests/rebind.rs`, `tests/project_store.rs` |
| M02g | Removal of what no element uses | `cleanup_model`: materials, sections, levels, layers, laws, stiffness factors and stratigraphies that nothing names go, and whoever names one of the others names the same one after; a type of a new project that no element has does not hold a section | Works | `tests/cleanup.rs` |
| M02d | Shear areas of a section | `Section::shear_areas`, A/κ along y and z: stiffness, loads, deformed shape, masses, buckling and second order follow Timoshenko's beam, a compressed one as Engesser's; without them the results are those of the slender member | Works | `tests/shear_flexibility.rs` |
| M02e | Shear areas from the shape | `SectionShape::deflection_shear_areas`: 5/6 and 9/10 of a rectangle and a circle, I²/∮(S²/t)ds of an I and a rectangular tube, 6(1 + m²)²/(7(1 + m²)² + 20m²) of a round tube with m the ratio of the radii; none for the other shapes | Works | `the_shear_areas_of_the_deflection_follow_the_shape` |
| M03 | Fixed, pinned and custom supports | Supported degrees of freedom are eliminated | Works | `a_pinned_column_buckles_at_pi` |
| M04 | Spatial rigid body | Slave displacement = master displacement + θ × r, one transformation for stiffness, loads, masses and reactions; a support on a slave moved by a free master is refused | Works | `a_rigid_arm_carries_an_eccentric_force_to_the_column`, `support_rotation_propagates_through_a_rigid_body` |
| M05 | Plan rigid diaphragm | UX, UY and RZ follow the master; distances remain constant. A level declared rigid ties its nodes in the same way, with the links already drawn; where supports or links prevent it the analysis is refused | Works | `tests/level_diaphragms.rs`, `a_level_declared_rigid_is_rigid`, `a_rigid_diaphragm_moves_as_one_on_its_columns`, `an_eccentric_force_turns_the_floor_counter_clockwise`, `every_mode_moves_the_floor_as_a_rigid_plate` |
| M06 | Rectangular and circular sections | Area and inertias are available in SI units; the torsion constant of a rectangle b × t is b·t³·[1/3 − 0.21·t/b·(1 − t⁴/12b⁴)] | Works | `torsion_constant_of_a_square`, `fixed_portal_under_a_uniform_load`, `circular_section_properties_match_hand_calculation`, `circular_section_axial_response_matches_ea_over_l` |
| M07 | Material with E, nu, rho and thermal coefficient | Mechanical properties are validated before solving | Works | `zero_length_member_returns_a_typed_error` |
| M07b | Grade of a material named in a text, and its partial factors | `class_of` and `MaterialData::with_factors` ask the code of the project (`MaterialRules`) and the project stores the values: NTC 2018 has grades, B450C, γM, γc, γs and timber solid 1.50 or glued laminated 1.45; the Italian annex of the Eurocodes has the factors and not the grades; the general Eurocodes have neither, and refuse by name. A new material has no factor until one is given or proposed, and the checks name the missing one | Works | `the_materials_are_those_of_the_code_and_the_project_stores_them`, `the_checks_are_those_of_the_code_of_the_project` |
| M08 | Member end releases | Local rotations are statically condensed: a released end neither bends nor holds its joint, and geometric stiffness and mass follow the same shape. A joint rotation that nothing resists carries no moment; a moment on it is a typed error. A truss has no torsion | Works | `a_truss_member_has_no_torsion`, `a_hinged_beam_leaves_the_columns_as_cantilevers`, `a_joint_of_hinged_bars_alone_is_solved_and_takes_no_moment`, `buckling_follows_the_shape_of_the_hinged_column` |
| M10 | Walls and slabs | Shell or grillage elements | Works | `triangular_membrane_matches_plane_stress_constitutive_law`, `quadrilateral_plate_shear_follows_mindlin_constitutive_law` |
| M11 | Six nodal springs | Translational and rotational stiffness is added and free spring reactions are reported | Works | `nodal_spring_adds_stiffness_and_reports_its_reaction` |
| M12 | Beam on elastic foundation | Normal and tangential Winkler springs use modulus × contact width | Works | `winkler_beam_has_the_expected_uniform_settlement` |
| M13 | Distributed foundation rotational springs | Explicit persistent selection of the six contact faces; Gauss-integrated translations, rotations and coupling; static Gazetas components and rigid-reference transport are available separately | Works for explicit contact and static homogeneous-halfspace models; automatic soil-contact detection and dynamic curves are not simulated | `selected_contact_faces_remove_only_their_integrated_contributions`, `embedded_rectangular_foundation_matches_reference_vector`, `impedance_transport_is_symmetric_and_conserves_a_local_reference` |
| M13b | Explicit rectangular foundation with all six contact faces | Gauss-integrated 12×12 normal/tangent stiffness for translations and rotations; zero height preserves M12 | Works | `six_face_translations_match_hand_integrated_areas`, `six_face_torsion_matches_hand_integrated_lever_arms` |
| M14 | Three-node isotropic membrane | Constant-strain plane-stress stiffness and F11/F22/F12 in N/m | Works | `triangular_membrane_matches_plane_stress_constitutive_law`, `triangular_shell_reproduces_linear_displacement_fields` |
| M15 | Three-node plate bending and transverse shear | Mindlin-Reissner plate with tied transverse shear strains (Lee and Bathe 2004), M and V resultants | Works | `triangular_plate_shear_follows_mindlin_constitutive_law`, `triangular_shell_reproduces_linear_displacement_fields`, `a_constant_curvature_passes_through_an_irregular_patch`, `a_triangulated_cantilever_strip_deflects_as_the_beam_formula_says`, `a_triangulated_simply_supported_slab_follows_the_navier_series` |
| M16 | Four-node membrane | Isoparametric Q4 membrane with 2x2 Gauss integration | Works | `quadrilateral_membrane_matches_isoparametric_constitutive_law` |
| M17 | Four-node plate bending and transverse shear | Mindlin-Reissner plate with tied transverse shear strains (Dvorkin and Bathe 1984) | Works | `quadrilateral_plate_shear_follows_mindlin_constitutive_law` |
| M18 | Shell on elastic soil | Normal and tangential Winkler springs use integrated shape-function tributary areas | Works | `shell_winkler_foundation_has_expected_settlement`, `quadrilateral_foundation_uses_consistent_shape_springs` |
| M19 | Symmetric I/H section | Area, flexural inertias and thin-walled torsion constant from flange/web dimensions | Works | `symmetric_i_section_properties_match_hand_calculation`, `symmetric_i_section_bending_matches_euler_bernoulli` |
| M20 | T section | Centroid, centroidal flexural inertias and thin-walled torsion constant | Works | `tee_section_properties_match_centroid_hand_calculation`, `tee_section_bending_matches_euler_bernoulli` |
| M21 | New catalogue entry without its values | Zero reads as not given and the entry is refused | Works | `an_entry_without_its_values_is_not_valid` |
| M22 | Nominal cover | Circolare 2019 Tab. C4.1.IV plus 10 mm, by environment, class, element and nominal life | Works | `nominal_covers_are_those_of_the_table_plus_the_tolerance` |
| M22b | Cover or design life that the project does not give | Zero reads as not given and the code of the project proposes it (`DurabilityRules`): the cover for the concrete of the element, the life for the kind of construction (NTC 2018 Tab. 2.4.I). A silent code leaves the checks that need the place of the bars open by name. | Works | `a_cover_that_the_project_does_not_give_is_of_the_code`, `each_concrete_check_is_refused_on_its_own` |
| M23 | Bolted joint: holes and weld factor | Hole allowance of NTC 2018 §4.2.8.1.1 unless given; βw by steel grade, §4.2.8.2.4 | Works | `hole_follows_the_code_unless_an_allowance_is_given`, `welds_go_by_the_grade` |

## A model derived again

`project_store::rebind(stored, fresh)` puts the stored calculation data on a model just derived from the project.

An element is the same when it has the same identity: a member its project element, or its two nodes without one; a node its
position; a shell its nodes; a material, a section and a level its name. Sections are compared by their numbers first.

| | What | How |
|---|---|---|
| Keeps | Load cases, combinations, settings and catalogues | As stored, with their indices: the cases of the seismic analysis, of the snow and of the wind stay the same |
| Keeps | Values of the materials, shapes and shear areas of the sections | Stored; geometry, levels and the sections of the members are those of the project |
| Keeps | Restraints, springs and masses of the nodes that are still there | Stored |
| Keeps | Links, joints and what is assigned to an element | Stored, or those of the project where nothing is stored. A node tied to two masters follows the one of the project |
| Keeps | A material or a section that only a catalogue names | Comes along, after those of the project |
| Moves | Data of an element whose index has changed | To the new index |
| Moves | Plastic hinges and hinges of the section of a member cut or trimmed otherwise | An end of the element stays its end; a hinge between two pieces stays there while there is a cut |
| Moves | Point loads, distributed loads, bars, stirrups and ribs of a member cut or trimmed otherwise | At their distance along the element, on the piece that is there now; a panel of the ribs that is cut stays as wide and as stiffened as in the whole element |
| Moves | Stiffness factors, covers, strengthening, temperature and strains of a member cut otherwise | On each piece; where pieces are joined each piece has those of the old one it covers most, and those of the others are dropped |
| Changes | A member longer than it was | Loads and bars go on with the values of the nearest end; the panel of the ribs goes on without transverse ones |
| Changes | Pieces with different stirrups now joined | The stirrups of the longest one, at the spacing each stretch had |
| Drops | A torsion or a moment per length that a single member cannot carry | Left out |
| Drops | What falls on a stretch that is no longer there | Left out |
| Drops | Data of an element that is gone; a block instance that lacks an element; the outcomes of checks on members cut otherwise | Left out; a control node that is gone is refused when the analysis is run |
| Drops | Stored values of materials that differ under one name and that no material of the project has | The values of the project stay |

What changes or is dropped is named, element by element, with the field that held it:

| Field of `Rebound` | Names | Message |
|---|---|---|
| `adapted` | Members that have grown, with the data that go past the old end | `adapted_message` |
| `unplaced` | All that is dropped, the stirrups that give way and the torsions left out too | `unplaced_message` |
| `homonyms` | Materials that differ under one name | `homonyms_message` |
| `dropped_loads`, `dropped_assignments` | How many loads, and how many stiffness factors and stratigraphies, are among the dropped | — |

The control node of an analysis never set goes without a word.

## Parameter checklist

| Parameter | Unit | Default | Valid range | Status |
|---|---|---|---|---|
| Node X, Y, Z | m | 0 | Finite values | Works |
| Support UX…RZ | boolean | Free | Six independent flags | Works |
| E | Pa | None | Finite, > 0 | Works |
| nu | — | None | -1 < nu < 0.5 | Works |
| Density | kg/m³ | None | Finite, >= 0 | Works |
| Thermal expansion | 1/K | 1e-5 | Finite | Works |
| A, Iy, Iz, J | m², m⁴ | None | Finite, > 0 | Works |
| Circular radius R | m | 0.15 in the test bench | Finite, > 0 | Works |
| I/H width, height and thicknesses | m | 0.20, 0.40, 0.02, 0.01 in the test bench | Finite, > 0; height > 2·flange thickness; web < width | Works |
| T width, height and thicknesses | m | Same editor values | Finite, > 0; height > flange thickness; web < width | Works |
| Rigid-link master/slave | node index | None | Existing, distinct, acyclic nodes | Works |
| Angle of the section | rad | 0 | Finite | Works |
| End releases MX, MY, MZ | boolean | Fixed | Independent flags at each end; Truss releases all rotations | Works |
| Nodal spring stiffness | N/m or N·m | 0 | Finite, >= 0 | Works |
| Winkler normal/tangent modulus | N/m³ | 0 | Finite, >= 0 | Works |
| Foundation contact width | m | 1 in the test bench | Finite, > 0 when a modulus is nonzero | Works |
| Full-contact foundation height | m | 0 (M12 behavior) | Finite, >= 0; positive activates the six-face alternative | Differs |
| Shell thickness | m | 0.20 in the test bench | Finite, > 0 | Works |
| Shell Winkler modulus | N/m³ | 0 | Finite, >= 0 | Works |
