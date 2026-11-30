# Requirements

Requirements, coupling design and validation plan of slipplane2d. The work
packages and the open decisions are in [`PLAN.md`](https://github.com/maarten-betman/slipplane2d/blob/main/PLAN.md).

## 1. Purpose and scope

The package computes the factor of safety of a soft-soil cross-section by limit equilibrium, and can take its geometry, pore pressure and undrained shear strength from an [isotache1d](https://github.com/maarten-betman/isotache1d) run at any time. It closes the "No stability" limitation of isotache1d: every load stage of a settlement calculation gets a stability check on the state the settlement model itself computed.

It is built like isotache1d: a Rust core without third-party dependencies, a CLI with TOML case files, Python bindings, a documentation site, and a test for every feature against a closed form or an independent calculation. D-Stability (Deltares) is the reference for scope and for comparison, as D-Settlement was for isotache1d.

In scope:

- Bishop, Uplift-Van and Spencer, each with a search for the critical slip plane
- Drained (Mohr-Coulomb) and undrained (SHANSEP, Su table) shear strength
- Pore pressure from head lines, from degrees of consolidation, or from a field computed elsewhere
- Construction stages, loads, constraints on the slip plane
- Coupling with isotache1d: settled geometry, pore pressure and yield stress per time
- Monte Carlo over strength parameters

Not in scope: finite elements, 3D, deformations, and a user interface. Section 8 lists what is left for later.

## 2. Reference: what D-Stability does

D-Stability covers three limit-equilibrium methods, three strength models, a head-line water model and a reliability module; the table says which of these the package takes over. The list comes from the [D-Stability user manual 2024.01](https://iplo.nl/publish/pages/169760/d-stability-gebruikershandleiding-2024-01.pdf), the newest version that could be opened when this was written (November 2026). Only its first 100 pages (through section 6.2) were read in full; chapters 7 to 15 are known from the table of contents. Check for a newer release before the comparison work starts.

| D-Stability capability | Manual | In this package | Work package |
| --- | --- | --- | --- |
| Bishop, grid of centres and tangent lines, brute force, grid moves when the optimum is on its edge | 7.4, 8.4 | Yes | WP4 |
| Uplift-Van: two circles joined by a horizontal part, particle swarm search | 7.5, 8.6 | Yes | WP9 |
| Spencer: free slip plane, genetic algorithm, thrust line as output | 7.6, 8.5 | Yes; the optimiser may differ | WP8 |
| Single slip plane given by the user | 8.3 | Yes | WP4 |
| Constraints: minimum depth and length, entry and exit zones, forbidden lines; for Spencer the thrust line and the angle between slices | 8.2, 3.25 | Yes | WP10 |
| Mohr-Coulomb, classic and advanced (dilatancy angle) | 6.1 | Yes | WP3 |
| SHANSEP undrained strength | 6.2 | Yes | WP3 |
| Su table | 6.3 | Yes | WP3 |
| State: POP, OCR or yield stress at state points and along state lines | 3.9, 6.2.1 | Yes, and from isotache1d | WP3, WP7 |
| Head lines and reference lines, linear interpolation, phreatic line | 5.1 | Yes | WP2 |
| Degree of consolidation per layer and load | 5.2, 5.3 | Yes; replaced by the computed pore pressure in a coupled run | WP10 |
| Uniform and line loads | 9.1, 9.2 | Yes | WP10 |
| Earthquake | 5.4, 9.3 | Later | |
| Tree on slope with wind | 9.4 | No | |
| Geotextiles | 10.1 | Later | |
| Nails | 10.2 | No | |
| Stages and scenarios, berms and excavations | 3.10 | Yes | WP10 |
| Design values and partial factors | 14 | Later | |
| FORM, Monte Carlo, importance sampling, model factor | 15, 3.17 | Monte Carlo first; FORM is an open decision | WP13 |
| Fragility curves | 3.20 | Open decision | |
| Waternet Creator for dikes | 11.1 | No | |
| Safety overview of all slip planes that were tried | 3.13 | Yes | WP4 |
| `.stix` files, import of `.sti` | 3.2 | Read-only import of `.stix`, later, for the comparison | WP12 |

One addition that D-Stability does not have: an undrained strength given directly, constant or linear with elevation. Most published benchmarks are stated that way.

## 3. Functional requirements

Each requirement has an identifier so that tests, work packages and the limitations page can refer to it. Units are those of isotache1d: m, kPa, kN/m3, elevation `y` positive upwards.

### Geometry

| ID | Requirement |
| --- | --- |
| G1 | A cross-section is a set of closed polygons, each with one soil. Layers given as base polylines, as in an isotache1d case file, are accepted and converted. |
| G2 | Validation rejects overlapping polygons, gaps between them, self-intersections and a surface that folds back. |
| G3 | Each stage has its own geometry, so fill, berms and excavations are stages. |
| G4 | The slip direction is left, right or both; both gives the lower factor of safety. |
| G5 | Slice boundaries fall on every vertex, every crossing of the slip plane with a layer boundary or the phreatic line, and every load edge; a maximum slice width refines the rest. |

### Shear strength and state

| ID | Requirement |
| --- | --- |
| S1 | Mohr-Coulomb with `c'` and `phi'` on the effective normal stress at the slice base; the advanced form with a dilatancy angle as in the D-Stability manual, section 6.1. |
| S2 | SHANSEP: `su = S * sigma_v' * (sigma_y' / sigma_v')^m`, zero when `sigma_v'` is zero or less. |
| S3 | Su table: `su` as a table against effective vertical stress or yield stress. |
| S4 | `su` given directly: constant, or linear with elevation. |
| S5 | A soil may have one model above the phreatic line and another below it, and has an unsaturated and a saturated unit weight. |
| S6 | Yield stress from state points and state lines as POP, OCR or a stress, interpolated between them and not extrapolated. |
| S7 | Yield stress is carried through the stages: a later stage never has a lower yield stress than the effective vertical stress an earlier stage reached at full consolidation. |
| S8 | `su` and yield stress may come from a field on verticals and depths (section 4) instead of S2 and S6. |

### Water

| ID | Requirement |
| --- | --- |
| W1 | Phreatic line, head lines and reference lines; the head between two reference lines is interpolated linearly along the vertical. |
| W2 | Pore pressure above the phreatic line is zero unless suction is switched on. |
| W3 | Excess pore pressure from a degree of consolidation per layer and per load, and per layer for the weight of layers placed in the stage. |
| W4 | Pore pressure may come from a field on verticals and depths, which then replaces W1 and W3 inside the soils it covers. |
| W5 | Free water on the surface acts as a pressure normal to the surface. |

### Loads

| ID | Requirement |
| --- | --- |
| L1 | Uniform load on part of the surface, with a spread angle and a degree of consolidation per layer. |
| L2 | Line load with an angle and a spread angle. |
| L3 | Fill is soil, not a load: it has weight and strength and the slip plane passes through it. |

### Methods

| ID | Requirement |
| --- | --- |
| M1 | Bishop's simplified method on a circle. |
| M2 | Uplift-Van: two circular parts with a horizontal part between them, horizontal force equilibrium between the three. |
| M3 | Spencer: force and moment equilibrium on any slip plane, with one inclination of the interslice forces. |
| M4 | One factor of safety definition for all methods: available over mobilised shear strength, the same along the whole slip plane. |
| M5 | Per slice the result gives width, weight, base angle, total and effective vertical stress, pore pressure, normal and shear stress, the strength used and the model it came from. Spencer adds the interslice forces and the thrust line. |
| M6 | How tension, a negative effective normal stress and steep negative base angles in Bishop are handled is fixed in the conventions and reported per slice when it happens. |

### Search

| ID | Requirement |
| --- | --- |
| Q1 | Bishop: every combination of a grid of centres and a set of tangent lines is computed; the grid moves when the minimum lies on its edge. |
| Q2 | Uplift-Van and Spencer: a global optimiser with a seed. The same seed gives the same slip plane on any number of threads. |
| Q3 | Constraints: minimum depth and length of the slip plane, entry and exit zones, forbidden lines; for Spencer a minimum share of the thrust line inside the slices and a minimum angle between slice bases. |
| Q4 | The safety overview holds every slip plane that was computed with its factor of safety, so the zone below a given value can be drawn. |
| Q5 | A search that ends on a bound or a constraint says so in the result. |

### Stages and coupled runs

| ID | Requirement |
| --- | --- |
| T1 | A case holds stages; each stage has geometry, water, loads and state, and gives its own result. |
| T2 | A coupled run makes one stage per requested time of an isotache1d run and gives the factor of safety against time. |
| T3 | A coupled run adds the times just after every load step and at the end of every ramp, because the minimum is expected there. |

### Probabilistic

| ID | Requirement |
| --- | --- |
| P1 | Monte Carlo over strength parameters per soil (`S`, `m`, `c'`, `phi'`, `su`, POP), with a seed, in the way of isotache1d: all numbers drawn up front in a fixed order. |
| P2 | In a coupled run one realisation drives both models, so a soil that is weak is also the soil that settled as computed for that realisation. |
| P3 | Output: P5, P50 and P95 of the factor of safety and the share of realisations below 1.0, per stage. |

### Input and output

| ID | Requirement |
| --- | --- |
| IO1 | TOML case file; `run`, `check` and `mc` on the command line; `check` and `run` reject the same files. |
| IO2 | Output as CSV or JSON: the critical slip plane, the slice table, the safety overview, factor of safety per stage. |
| IO3 | Python module with the same case as a dict and results as NumPy arrays; the calculation releases the GIL. |
| IO4 | A plot script draws the cross-section, the water lines, the slip plane and the slices from the output files. |

## 4. Coupling with isotache1d

Three things pass from the settlement run to a stability stage: where the layers are, what the pore pressure is, and how strong the undrained soils are. All three follow from the cell state that isotache1d already has; it needs a few small additions to hand them over (4.5).

```mermaid
flowchart LR
    run["isotache1d run<br/>per vertical, time and cell:<br/>current depth, excess pore pressure,<br/>effective vertical stress, creep strain"]
    geo["Settled geometry<br/>layer boundaries moved down,<br/>fill as soil, unit weights updated"]
    pp["Pore pressure field<br/>initial plus excess pressure,<br/>interpolated between verticals"]
    su["Undrained strength field<br/>yield stress from creep strain,<br/>then SHANSEP per cell"]
    stage["Stability stage<br/>one per requested time and after every load step<br/>Bishop, Uplift-Van or Spencer with a search<br/>factor of safety in time"]
    run --> geo --> stage
    run --> pp --> stage
    run --> su --> stage
```

The three fields in the middle are computed per time from the same cell state, so geometry, water and strength of a stage always belong together.

### 4.1 What isotache1d gives today

Per vertical and per output time a profile holds, per cell: original depth `z0`, current depth, excess pore pressure `u`, effective vertical stress `sig_eff`, strain `eps` and creep strain `eps_vp` (`CellState` in `column.rs`). The verticals are independent. Fill is a strip load in kPa; its height is only implied as `q / gamma_unsat`.

Missing for the coupling: the soil of a cell, its initial pore pressure, its total stress, and its yield stress. A profile between two time steps is a linear interpolation, which smears the jump at a load step.

### 4.2 Settled geometry

| ID | Requirement |
| --- | --- |
| C1 | Every point of a layer boundary moves down by the settlement of that material point, taken from `z0` and the current depth of the cells of its vertical. |
| C2 | Between verticals the displacement is interpolated linearly in x. A stability case whose slip zone reaches outside the verticals is rejected; it does not extrapolate. |
| C3 | The coupled run adds verticals at every kink of the surface and of the fill, at toes and crests, and at a maximum spacing. |
| C4 | Fill becomes a soil polygon between the settled original surface and the top of the fill. The top is the settled surface plus `q(x, t) / gamma_unsat`, the height isotache1d itself assumes for submergence. |
| C5 | A design profile for the top of the fill may be given instead. The package then reports where the fill it draws is heavier or lighter than the load the settlement was computed with, and stops above a tolerance. |
| C6 | The unit weight of a compressed soil follows from mass conservation: the solids stay, the expelled water leaves. For a saturated cell with linear volumetric strain `eps_lin` the formula below applies. |
| C7 | Water table and submergence are those of the settlement run. Fill that settled below the water table gets its saturated weight and buoyancy, as in isotache1d with `submergence` on. |
| C8 | Under a wide uniform load the total vertical stress of the stability model at the base of the soft layers equals that of isotache1d within a stated tolerance. This is a test, and a check that every coupled run reports. |

```math
\gamma_{sat}' = \frac{\gamma_{sat} - \varepsilon_{lin}\,\gamma_w}{1 - \varepsilon_{lin}}, \qquad \varepsilon_{lin} = 1 - e^{-\varepsilon_{nat}}
```

### 4.3 Pore pressure

| ID | Requirement |
| --- | --- |
| C9 | Pore pressure in a coupled stage is the initial pore pressure plus the excess pore pressure of the cells, interpolated in the settled coordinates: linear along the vertical between cell centres, linear in x between verticals. |
| C10 | Soils outside the settlement model (fill, sand below the base) get their pore pressure from the phreatic line and head lines of the stability case. |
| C11 | With drains, `u` is the average over the unit cell (Hansbo). It is used as it is. |

### 4.4 Yield stress and undrained shear strength

isotache1d has no preconsolidation stress as a state: the creep strain is its only memory. The yield stress that belongs to a state is the effective stress at which the creep rate equals the reference rate `c / tau0`. From the creep law `rate = (c/tau0) * (sigma'/sigma_p0)^((b-a)/c) * exp(-eps_vp/c)`:

```math
\sigma'_y = \sigma'_{p0}\,\exp\!\left(\frac{\varepsilon_{vp}}{b - a}\right)
```

This yield stress grows with consolidation and also with time at constant stress, so strength gain by ageing comes out without an extra rule.

| ID | Requirement |
| --- | --- |
| C12 | Yield stress per cell is `sigp0 * exp(eps_vp / (b - a))`, computed in isotache1d by the constitutive model and written to the profile. |
| C13 | `su` of an undrained soil is SHANSEP with the effective vertical stress and the yield stress of the cell, both from isotache1d: `su = S * sig_eff * (sigma_y / sig_eff)^m`. The stability model uses it as a field (S8). |
| C14 | As an option the effective vertical stress is taken from the stability model instead (slice weight minus pore pressure), as D-Stability does. Both values are in the slice table, so the difference is visible. |
| C15 | `S` and `m` belong to a strain rate. The yield stress of C12 belongs to `tau0`. The case states the reference time of the strength parameters; when it differs from `tau0` the yield stress is shifted along the isotaches by `(tau0 / tau_ref)^(c/(b-a))`. |
| C16 | Drained soils (Mohr-Coulomb) use the pore pressure of 4.3 and the slice stresses of the stability model. |
| C17 | After unloading, `sig_eff` drops and the yield stress stays, so the soil is overconsolidated in SHANSEP without extra input. |

Why C13 is the default and not C14: the excess pore pressure of isotache1d balances the stress increase from elastic load spreading (Flamant), not the weight of the slice above. Mixing a slice weight with that pore pressure gives an effective stress that neither model computed. Under the middle of a wide embankment the two agree; near the toe and under a narrow fill they do not.

### 4.5 Changes needed in isotache1d

1. `CellState` gets the yield stress (C12), the initial pore pressure, the total vertical stress and the index of the soil. Results without the new columns stay bit-for-bit the same.
2. A profile can be requested at a break point of the time grid (just before and just after a load step) without interpolation, so the state right after a load step is exact. This must not change the time grid.
3. A state file per time (JSON or CSV: verticals, cells, the fields above, and the load per x) that the CLI writes and Python returns, so the coupling also works without linking the two crates.
4. Test for C12: for a normally consolidated cell held at constant stress for a time `t`, the yield stress ratio follows the closed form of the equivalent age already tested in `reference_time.rs`.

### 4.6 What the coupling cannot do

- **No lateral deformation.** The geometry moves only vertically. A low factor of safety is exactly where isotache1d underestimates settlement and where the real toe moves outwards.
- **One way.** A factor of safety below 1 does not change the settlement run.
- **Verticals are independent.** There is no horizontal flow, so the pore pressure under the slope is a row of 1D results.
- **Load spreading.** Flamant on the original geometry in isotache1d, slice weights on the settled geometry here (see C13 and C14).

## 5. Non-functional requirements

The rules of isotache1d's `CLAUDE.md` apply unchanged; the list below adds what is specific to stability. The numerical conventions are in [`CLAUDE.md`](https://github.com/maarten-betman/slipplane2d/blob/main/CLAUDE.md).

| ID | Requirement |
| --- | --- |
| N1 | The core crate has no third-party dependencies. Dependencies are allowed in the CLI, the bindings and the coupling crate. |
| N2 | No `unwrap()` or `panic!` on user input. Core functions that take input return `Result<_, Error>`; every input field has a validation rule and a test. |
| N3 | Every feature has a test against a closed form or an independent calculation, not only a regression number. |
| N4 | Tolerances are set from the precision of the reference before the test is run and are never loosened. A case that does not come out goes into a not-reproduced table with its cause. |
| N5 | An option that is off leaves results bit-for-bit unchanged. |
| N6 | A seed gives the same result on any number of threads, for the searches and for Monte Carlo. |
| N7 | A number in the documentation comes from a script in the repository. A published value names its source and says when it was read from a figure. |
| N8 | A change in behaviour or input updates the user guide and the limitations page. |
| N9 | Soil parameters in examples and tests are illustrative unless a validation case names their source. |
| N10 | Speed: a Bishop grid of 100 000 circles on the example section in a few seconds on a laptop; searches run in parallel threads. |
| N11 | Licence MIT, as isotache1d. |

## 6. Architecture

A separate repository with its own Cargo workspace, and one crate that depends on both models. The stability core does not know isotache1d: it reads fields on verticals (S8, W4), which any other source can also supply.

| Crate | Contents | Depends on |
| --- | --- | --- |
| `core` | Geometry, slices, water, strength models, the three methods, the searches, Monte Carlo, errors | nothing |
| `couple` | Builds stages from an isotache1d result: settled geometry, pore pressure field, `su` field; the run over time | `core`, `isotache1d` |
| `cli` | TOML schema, `run`, `check`, `mc`, `coupled`, output files | `core`, `couple`, serde, toml, clap |
| `py` | PyO3 bindings: `run`, `coupled`, `monte_carlo` | `core`, `couple` |

Files and folders follow isotache1d: `PLAN.md`, `CLAUDE.md`, `benchmarks/README.md`, `validation/<id>/` with case files, reference values as CSV with their origin and a `plot.py`, `docs/` with theory, user guide, validation and limitations, and CI that builds the documentation and tests the Python package.

A coupled case is two files: the isotache1d case as it is, and a stability case that adds strength parameters per soil name, the search settings and the times. Soil names link the two. Geometry is not entered twice.

isotache1d has to be usable as a dependency: either a git dependency on a tag, or a release of the core on crates.io. The changes of 4.5 are a work package in the isotache1d repository and get a tag before the coupling crate starts.

## 7. Validation plan

Validation has five tiers, from exact solutions to field failures and coupled cases; each tier has its own acceptance rule. The literature below was listed from memory: titles, years and reference values are checked against the source when a case is built, and no reference value goes into a test before that.

### Tier 1: closed forms and identities

| Check | Reference | Covers |
| --- | --- | --- |
| Weight and centroid of the slices of a triangle, a trapezium and a circular segment | Geometry | Slices, G5 |
| One circle through uniform `su`: resisting over driving moment by hand | Hand calculation with the circular segment | Bishop, S4 |
| `phi = 0` slopes: stability numbers for several slope angles and depth factors | Taylor (1937) | Bishop with search; for `phi = 0` every circle method reduces to the same moment equation |
| Infinite slope: dry, with `c'`, with seepage parallel to the slope, submerged | Closed form `F = tan(phi) / tan(beta)` and its variants | Spencer on a long plane parallel to the slope |
| Equal water on both sides of a `phi = 0` slope leaves `F` unchanged | Identity | Free water (W5), pore pressure |
| Uplift-Van with equal radii and no horizontal part equals Bishop | Identity | Uplift-Van |
| Spencer on a circle: equilibrium residuals below tolerance; `F` close to Bishop | Identity, and the known closeness of the two | Spencer |
| SHANSEP in a single layer with hydrostatic water and a POP: `su` profile by hand | Hand calculation | S2, S6 |
| Head between two reference lines; excess pore pressure from a degree of consolidation | Hand calculation | W1, W3 |
| The optimisers find the brute-force minimum on small problems, for ten seeds | Brute force | Q2 |
| `F` against slice width converges; the default width is within a stated distance of the limit | Own convergence study | G5, N10 |

Acceptance: tolerance from the arithmetic, typically 0.1 % for single slip planes and the search resolution for searches.

### Tier 2: published benchmark problems

| Source | What it tests |
| --- | --- |
| ACADS slope stability review, Donald and Giam (1989, 1992): problems 1 to 5 with referee answers | Homogeneous and layered slopes, a weak seam, pore pressure, a load, circular and non-circular planes |
| Fredlund and Krahn (1977), comparison of methods | One slope with and without a weak layer and a piezometric line, results per method |
| Spencer (1967) | Charts for the factor of safety and the interslice inclination |
| Arai and Tagyo (1985), Greco (1996) | Search for a non-circular critical plane |
| Duncan, Wright and Brandon, *Soil Strength and Slope Stability* | Worked examples, including undrained strength that grows with depth |
| Ladd (1991), Terzaghi lecture on staged construction | Undrained strength gain during consolidation; also used in tier 5 |

Acceptance: the published value within its printed precision for the same method and the same slip plane; for a search, a factor of safety not above the published minimum plus the precision.

### Tier 3: D-Stability

D-Stability is free to use, so the owner can run every case and export full results, which was not possible with D-Settlement.

- The tutorials of the user manual and the example `.stix` files that come with the installation.
- Own cases written twice by one `make_cases.py`: as a TOML case and as a `.stix` file through Deltares GEOLib. The owner runs D-Stability; the results go into `validation/<id>/` as CSV that names the file they came from.
- Comparison on three levels: stresses and strength per slice on a fixed slip plane, factor of safety on that plane, and factor of safety and position after the search.

Acceptance: per slice 0.5 %, factor of safety on a fixed plane 0.005, after a search 0.01 or the difference explained. Differences are recorded, and the code is not tuned to match without knowing the cause.

### Tier 4: failures and full-scale tests

A limit-equilibrium model is right when it gives a factor of safety near 1.0 for a slope that failed. Candidates, to be reduced to three or four for which geometry, strength data and the failure are published in enough detail:

| Case | Why |
| --- | --- |
| Muar trial embankment, Malaysia (built to failure, 1989) | Soft clay, staged fill, many published predictions; also a settlement case for tier 5 |
| Saint-Alban test embankment, Quebec (La Rochelle and others, 1974) | Sensitive clay, well documented failure |
| James Bay dykes (Christian, Ladd and Baecher, 1994) | Staged construction and a probabilistic reference |
| Bergambacht field test, the Netherlands (2001) | Uplift failure: the case Uplift-Van was made for |
| IJkdijk macrostability test (2008), Eemdijk test (2018), Leendert de Boerspolder (2015) | Dutch dikes on clay and peat brought to failure |
| Lodalen slide, Norway (Sevaldson, 1956) | Drained analysis of a natural slope |

As in isotache1d, each case is run blind with the published parameters first and calibrated second, and both results are reported.

### Tier 5: coupled with isotache1d

| Check | Reference |
| --- | --- |
| Wide load on one clay layer: the `su` field at several times equals SHANSEP by hand with the effective stress of the settlement run | Hand calculation; with Terzaghi consolidation and no creep the effective stress has a closed form |
| Yield stress after a time at constant stress (C12) | Equivalent age, closed form |
| Total stress of the settled geometry against isotache1d (C8) | isotache1d itself |
| Mass: the weight per metre of each layer before and after settlement differs only by the expelled water | Bookkeeping |
| Same case by two routes: a coupled run, and a plain stability case with state points and degrees of consolidation set to the values of the settlement run | The package itself, and D-Stability on the second route |
| Factor of safety against time for a staged embankment: lowest just after each lift, rising in between | Ladd (1991) for the pattern; own example for the numbers |
| Muar: settlement with isotache1d up to failure, then stability on the settled state | Published failure height and time |
| One isotache1d validation case with drains (Ballina or Bloemendalerpolder): the fill was stable, so the factor of safety must stay above 1.0 through construction | Published construction history |

### Reporting

A validation index page gives, per case: source, what was compared, the result, and blind or calibrated. `benchmarks/README.md` keeps the table of benchmarks that could not be reproduced, with the reason.

## 8. Out of scope and later

Not planned:

- Finite elements and strength reduction, 3D slip surfaces, deformations
- Feedback from stability to settlement, and lateral squeeze
- Nails, tree loads, the Waternet Creator, a seepage calculation
- A user interface

Later, not planned in detail:

- Earthquake loads and geotextiles
- Design values with partial factors, FORM, fragility curves against the water level
- Undrained strength that depends on the direction of the slip plane (compression, simple shear, extension)
- Strain softening and progressive failure
- Rapid drawdown procedures

## Sources

- [D-Stability user manual 2024.01](https://iplo.nl/publish/pages/169760/d-stability-gebruikershandleiding-2024-01.pdf), Deltares: capability list of section 2 and the formulas of S1 and S2. Opened in part (see section 2).
- [isotache1d repository](https://github.com/maarten-betman/isotache1d), read at the merge of pull request 52: `CLAUDE.md`, `PLAN.md`, `docs/guide/limitations.md`, `crates/core/src/column.rs`, `material.rs` and `section.rs`.
- The literature of section 7 was listed from memory and has not been opened.
