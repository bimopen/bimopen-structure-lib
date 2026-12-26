<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# BIMopen Structure

A structural analysis and code-checking library written in Rust. It has no user interface and does
not need BIMopen: any program can build a model, solve it and read the results.

> **Experimental.** Not for design work yet. Results have to be checked by a qualified engineer
> against an independent calculation.

## What it does

- **Model:** 3D frames, quadrilateral shells, elastic soil, rigid links and diaphragms, end releases.
- **Analysis:** linear static, buckling, modal, response spectrum, equivalent static seismic,
  second order, pushover and time history.
- **Loads:** self weight, nodal, line and surface loads, temperature, settlements, snow, wind and
  combinations.
- **Checks:** formulas for reinforced concrete, steel, timber, masonry, joints, foundations and piles;
  only part of them is reached by the automatic verification of a model.
- **Standards:** Italian NTC 2018 and Eurocodes with national annex data; Italian annex of 2012 and its 2024 draft, each in its own crate.

## What is in it

| Crate | Content |
|---|---|
| `crates/structure` | Model, analyses, loads and checks |
| `crates/structure-mechanics` | Section mechanics on plain data, for the engine and the codes |
| `crates/structure-norm-api` | What a building standard has to provide |
| `crates/structure-norm-module` | The interface file of a code of practice loaded at run time, and what turns a compiled one into a module |
| `crates/structure-norm-host` | Loads those modules; only this crate needs the WebAssembly engine |
| `modules` | Codes of practice built as modules |
| `crates/structure-norm-ntc2018` | Italian NTC 2018 |
| `crates/structure-norm-eurocode` | Eurocodes with national annex data |
| `crates/structure-norm-sample` | Invented numbers and clauses, for the tests and as a model of a module: not for design |
| `apps/bimopen-structure-cli` | A small command-line demo |

`docs/behaviour` lists what is expected of each function and the test that proves it.

## Known defects and limits

Limits:

- The response spectrum and the lateral forces reach the checks through the seismic demand
  (`seismic_demand`, `verify_seismic`); so does the pushover of a model with plastic hinges;
  buckling, second order and time history do not.
- Class 4 steel plates outside I sections, and shapes a check is not written for, are reported as not
  verified.
- The limits and details of bars and stirrups are checked on reinforced concrete beams, columns and dissipative
  walls only.
- The bars of the reinforced zones of a wall drawn with shells are weighed and not counted by the checks. The punching of a
  slab is checked at interior columns only.
- Isolators and dampers have no model of their own: an isolated structure takes the laws of its links, and the ordinary
  checks do not read it. The earth behind a wall, the corrosion of the bars and a strengthening of joints, infills, slabs and
  concrete walls have no calculation: a work declared on an element without a check is not verified under its name.
- Dimensions, strengths and reinforcement have no default: zero means "not given" and is refused.
- The buckling of a whole model is overestimated when a column is a single member: divide it into
  several.
- Members slide in shear only where their section has `shear_areas`, which the constructors leave empty; the inertia
  of the sections as they turn is not among the masses. The deflection check of concrete leaves shear out.
- The seismic pushover is of first order (θ of 0.1 or more is reported), without the adaptive distribution;
  its hinges have one law for both senses, the weaker one when it comes from the section, for the axial force
  of the vertical loads: where that of a run changes My or θu by a tenth or more it is reported. What a turret
  is and this tenth are conventions of ours.
- The shear strength of masonry is held to 0.065 times the strength of the wall (over 0.7 in an existing one) where that of its blocks is not
  given: less than the standard allows, and a note says it.
- Polymer sheets and reinforced mortars are read on concrete beams and columns and on masonry walls,
  members or shells, not on concrete walls. A vault with polymer sheets has no check of its own; one with reinforced mortar has.
- Masonry walls of shells are checked where, between two levels, they fill a rectangle, less rectangular openings:
  by piers, bands and spandrels, and by parts where thickness, material, state or works change along straight lines.
  Other outlines, spandrels between openings out of line or cut by a level, and composites on a stretch that they do
  not cross up to both levels are not verified, with the reason. Slabs, vaults and leaning walls of masonry shells
  have no check.
- A masonry spandrel without compression along its axis resists in bending only with what holds it: an element in
  tension, or the blocks of an existing wall. The strength of the masonry along its joints is asked for, never assumed.
  In a pushover the hinges of masonry are those of piers and spandrels drawn as members, not as shells; a new masonry asks for
  its mean strengths. The bars of a reinforced masonry count in new piers drawn as members, in an earthquake alone;
  confined masonry has no checks: the text of its strengths is missing.
- Steel jackets better the compression, the shear and the ultimate rotation of rectangular concrete columns and beams.
  Jackets of reinforced concrete are read on rectangular columns, in bending, shear and rotation, in the
  hierarchy at the nodes and for the thickness that holds the bars: the other details, the service checks and the
  redesign of those columns are not verified, and neither is a wrap over the jacket.
- The works of tradition on a masonry (injections, plaster, headers, repointing) better its strengths when its type
  is given; the moduli of the analysis stay those of the material.
- Members and shells declared secondary are left out of the linear seismic analyses, and their weight is checked in the displaced shape for uprights
  drawn as members. Their strength against horizontal actions, their connections and the regularity with them are not verified, by name.
- q0 and αu/α1 are held against the structure declared; a q already composed is not, and a note says it.
- All that is refused, with the missing text or datum, is in [one table](docs/behaviour/checks.md#what-is-refused-by-name).
- No complete real building has been compared with an independent program yet.

## Try it

```bash
cargo run --release -p bimopen-structure-cli
```

With `--project <file>` it opens the calculation data of a project (`project_store::to_bytes`) instead of the sample, and with
`--cache <file>` it writes results and checks. With `--code <file>` the checks follow the code of practice of a file, whatever
the project says: see [codes of practice loaded at run time](docs/behaviour/codes.md).

```bash
cargo test -p bimopen-structure
```

Units are SI everywhere: metres, newtons, pascals and radians. Messages and reports are written in
Italian, English, German, French, Spanish and Arabic.

## Licence

AGPL-3.0-or-later (`LICENSE`), REUSE-compliant. See `CONTRIBUTING.md` before sending a change.

Developed with the help of artificial intelligence.
