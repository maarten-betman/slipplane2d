#!/usr/bin/env python3
"""Write the comparison cases twice: as case files of slipplane2d in
`cases/` and, with Deltares GEOLib, as D-Stability files in `stix/`.

    python3 validation/dstability/make_cases.py            # both
    python3 validation/dstability/make_cases.py --toml     # case files only (no GEOLib needed)

The .stix files are not in the repository (`stix/` is ignored by git):
run this script to make them, open them in D-Stability, calculate, save,
and read the results with `read_results.py`.

Soil parameters are illustrative, not site data.
"""

from __future__ import annotations

import copy
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import stix  # noqa: E402

# ------------------------------------------------------------------- soils


def mc(name, gamma_unsat, gamma_sat, c, phi):
    return {"name": name, "gamma_unsat": gamma_unsat, "gamma_sat": gamma_sat, "strength": {"model": "mohr_coulomb", "c": c, "phi": phi}}


FILL = mc("fill", 18.0, 20.0, 2.0, 30.0)
FIRM = mc("firm clay", 18.0, 18.0, 10.0, 20.0)
SAND = mc("sand", 18.0, 20.0, 0.0, 32.5)
CLAY = {
    "name": "clay",
    "gamma_unsat": 15.0,
    "gamma_sat": 15.0,
    "strength": {"model": "shansep", "s": 0.25, "m": 0.8},
    "strength_above": {"model": "mohr_coulomb", "c": 2.0, "phi": 22.0},
}
TABLE_CLAY = {
    "name": "clay",
    "gamma_unsat": 15.0,
    "gamma_sat": 15.0,
    "strength": {"model": "su_table", "table": [[0.0, 5.0], [50.0, 15.0], [200.0, 45.0]], "m": 0.8},
    "strength_above": {"model": "mohr_coulomb", "c": 2.0, "phi": 22.0},
}

# -------------------------------------------------------------- geometries
# A slope of 1:2, 5 m high: ground at 0 left of x = 10, crest at +5 right
# of x = 20. It slides to the left.

BODY = [[10.0, 0.0], [20.0, 5.0], [40.0, 5.0], [40.0, 0.0]]
GROUND = [[-20.0, -10.0], [40.0, -10.0], [40.0, 0.0], [10.0, 0.0], [-20.0, 0.0]]
UPPER = [[-20.0, -6.0], [40.0, -6.0], [40.0, 0.0], [10.0, 0.0], [-20.0, 0.0]]
LOWER = [[-20.0, -10.0], [40.0, -10.0], [40.0, -6.0], [-20.0, -6.0]]
# the same ground with a ditch of 1.5 m at the toe
DITCH_GROUND = [[-20.0, -10.0], [40.0, -10.0], [40.0, 0.0], [10.0, 0.0], [8.0, 0.0], [6.5, -1.5], [4.5, -1.5], [3.0, 0.0], [-20.0, 0.0]]

CIRCLE = {"xc": 11.0, "yc": 11.0, "r": 14.0}
DEEP_CIRCLE = {"xc": 10.0, "yc": 9.0, "r": 14.0}
PLANE = {"points": [[4.0, 0.0], [9.0, -2.5], [16.0, -2.5], [24.0, 5.0]]}


def homogeneous(ground=GROUND):
    return {"soil": [FIRM], "polygon": [{"soil": "firm clay", "points": BODY}, {"soil": "firm clay", "points": ground}]}


def on_clay(clay=CLAY):
    return {
        "soil": [FILL, clay, SAND],
        "polygon": [{"soil": "fill", "points": BODY}, {"soil": "clay", "points": UPPER}, {"soil": "sand", "points": LOWER}],
        "water": {"phreatic_level": -0.5},
    }


POP = {"kind": "pop", "point": [{"x": -10.0, "y": -3.0, "value": 15.0}]}

# ------------------------------------------------------------------- cases

CASES = {}


def case(name, about, base, **parts):
    c = copy.deepcopy(base)
    c.update(copy.deepcopy(parts))
    CASES[name] = (about, c)


SETTINGS = {"max_slice_width": 0.25, "direction": "left"}
BISHOP = dict(SETTINGS, method="bishop")
SPENCER = dict(SETTINGS, method="spencer")
UPLIFT = dict(SETTINGS, method="uplift_van")

case("bishop-dry", "Bishop on one circle: one soil with cohesion and friction, no water.", homogeneous(), settings=BISHOP, circle=CIRCLE)
case(
    "bishop-water",
    "Bishop on one circle: a phreatic line through the slope and 1 m of free water at the toe.",
    homogeneous(),
    water={"phreatic": [[-20.0, 1.0], [12.0, 1.0], [25.0, 3.5], [40.0, 3.5]]},
    settings=BISHOP,
    circle=CIRCLE,
)
case(
    "bishop-heads",
    "Bishop on one circle: a head of +3 m in the sand, which reaches 3 m into the clay (two reference lines).",
    on_clay(mc("clay", 15.0, 15.0, 3.0, 22.0)),
    water={
        "phreatic_level": -0.5,
        "reference_line": [
            {"line": [[-20.0, -3.0], [40.0, -3.0]], "head": [[-20.0, -0.5], [40.0, -0.5]]},
            {"line": [[-20.0, -6.0], [40.0, -6.0]], "head": [[-20.0, 3.0], [40.0, 3.0]]},
        ],
    },
    settings=BISHOP,
    circle=DEEP_CIRCLE,
)
case(
    "bishop-shansep",
    "Bishop on one circle: SHANSEP below the phreatic line, Mohr-Coulomb above it, a POP of 15 kPa by a state point.",
    on_clay(),
    state=POP,
    settings=BISHOP,
    circle=DEEP_CIRCLE,
)
case(
    "bishop-state-lines",
    "Bishop on one circle: SHANSEP with OCR from two state lines, 2.0 at -0.5 m and 1.2 at -6 m, held above and below them.",
    on_clay(),
    state={
        "kind": "ocr",
        "extend": True,
        "line": [
            {"line": [[-20.0, -0.5], [40.0, -0.5]], "value": [[-20.0, 2.0], [40.0, 2.0]]},
            {"line": [[-20.0, -6.0], [40.0, -6.0]], "value": [[-20.0, 1.2], [40.0, 1.2]]},
        ],
    },
    settings=BISHOP,
    circle=DEEP_CIRCLE,
)
case(
    "bishop-yield-stress",
    "Bishop on one circle: SHANSEP with a yield stress of 60 kPa measured at 3 m depth in the clay; "
    "the clay gets the POP that gives it there. Under the fill the clay has no state: a second polygon.",
    {
        "soil": [FILL, CLAY, SAND],
        "polygon": [
            {"soil": "fill", "points": BODY},
            {"soil": "clay", "points": [[-20.0, -6.0], [10.0, -6.0], [10.0, 0.0], [-20.0, 0.0]]},
            {"soil": "clay", "points": [[10.0, -6.0], [40.0, -6.0], [40.0, 0.0], [10.0, 0.0]]},
            {"soil": "sand", "points": LOWER},
        ],
        "water": {"phreatic_level": -0.5},
    },
    state={"kind": "yield_stress", "point": [{"x": -10.0, "y": -3.0, "value": 60.0, "at_point": True}]},
    settings=BISHOP,
    circle=DEEP_CIRCLE,
)
case(
    "bishop-su-table",
    "Bishop on one circle: undrained strength from a table against the yield stress, m = 0.8, no state.",
    on_clay(TABLE_CLAY),
    settings=BISHOP,
    circle=DEEP_CIRCLE,
)
case(
    "bishop-load",
    "Bishop on one circle: a uniform load of 13 kPa on the crest, spread at 30 degrees, 30 % consolidated in the clay.",
    on_clay(),
    state=POP,
    load=[{"x_start": 21.0, "x_end": 30.0, "q": 13.0, "spread": 30.0, "consolidation": {"clay": 30.0}}],
    settings=BISHOP,
    circle=DEEP_CIRCLE,
)
case(
    "bishop-line-load",
    "Bishop on one circle: a vertical line load of 50 kN/m on the crest, spread at 30 degrees, 30 % consolidated in the clay.",
    on_clay(),
    state=POP,
    line_load=[{"x": 22.0, "y": 5.0, "force": 50.0, "spread": 30.0, "consolidation": {"clay": 30.0}}],
    settings=BISHOP,
    circle=DEEP_CIRCLE,
)
case(
    "bishop-stages",
    "Bishop on one circle, three stages: the ground with its POP, the fill placed with 20 % consolidation in the clay, the fill consolidated. "
    "The first stage is level ground and has no slip plane; it is there for the yield stress.",
    {"soil": [FILL, CLAY, SAND], "water": {"phreatic_level": -0.5}},
    settings=BISHOP,
    circle=DEEP_CIRCLE,
    stage=[
        {
            "name": "ground",
            "polygon": [{"soil": "clay", "points": [[-20.0, -6.0], [40.0, -6.0], [40.0, 0.0], [-20.0, 0.0]]}, {"soil": "sand", "points": LOWER}],
            "state": POP,
        },
        {
            "name": "fill placed",
            "polygon": [{"soil": "fill", "points": BODY}, {"soil": "clay", "points": UPPER}, {"soil": "sand", "points": LOWER}],
            "consolidation": [{"load": "fill", "soil": "clay", "degree": 20.0}],
        },
        {"name": "fill consolidated", "consolidation": []},
    ],
)
case(
    "bishop-search",
    "Bishop with the grid search on the case of bishop-shansep: 21 x 17 centres at 0.5 m, 9 tangent lines.",
    on_clay(),
    state=POP,
    settings=dict(BISHOP, min_depth=1.0),
    search={"xc": {"min": 4.0, "max": 14.0, "n": 21}, "yc": {"min": 6.0, "max": 14.0, "n": 17}, "tangent": {"min": -6.0, "max": -2.0, "n": 9}},
)
case(
    "bishop-ditch",
    "Bishop with the grid search on a slope with a ditch at the toe: a circle can cut off two bodies, and the programs choose differently between them.",
    homogeneous(DITCH_GROUND),
    settings=dict(BISHOP, min_depth=1.0),
    search={"xc": {"min": 4.0, "max": 14.0, "n": 21}, "yc": {"min": 6.0, "max": 14.0, "n": 17}, "tangent": {"min": -6.0, "max": -1.0, "n": 11}},
)
case("spencer-dry", "Spencer on a slip plane of four points: one soil, no water.", homogeneous(), settings=SPENCER, plane=PLANE)
case(
    "spencer-water",
    "Spencer on the same slip plane with a phreatic line through the slope and free water at the toe. "
    "The programs treat the water on the sides of a slice differently.",
    homogeneous(),
    water={"phreatic": [[-20.0, 1.0], [12.0, 1.0], [25.0, 3.5], [40.0, 3.5]]},
    settings=SPENCER,
    plane=PLANE,
)
case(
    "spencer-search",
    "Spencer with its search on the case of spencer-dry: four points, the two in the middle free on vertical lines.",
    homogeneous(),
    settings=SPENCER,
    spencer_search={
        "seed": 1,
        "point": [
            {"from": [-2.0, 0.0], "to": [9.0, 0.0]},
            {"from": [9.5, -0.5], "to": [9.5, -6.0]},
            {"from": [16.0, -0.5], "to": [16.0, -6.0]},
            {"from": [20.5, 5.0], "to": [34.0, 5.0]},
        ],
    },
)

# A river dike on soft clay over sand with a high head: examples/uplift.toml.
DIKE = {
    "soil": [mc("dike", 18.0, 18.0, 2.0, 27.5), mc("crust", 15.0, 15.0, 8.0, 25.0), mc("clay", 15.0, 15.0, 0.0, 22.0), SAND],
    "polygon": [
        {"soil": "dike", "points": [[5.0, 0.0], [40.0, 0.0], [25.0, 5.0], [20.0, 5.0]]},
        {"soil": "crust", "points": [[-50.0, -2.0], [60.0, -2.0], [60.0, 0.0], [40.0, 0.0], [5.0, 0.0], [-50.0, 0.0]]},
        {"soil": "clay", "points": [[-50.0, -5.0], [60.0, -5.0], [60.0, -2.0], [-50.0, -2.0]]},
        {"soil": "sand", "points": [[-50.0, -12.0], [60.0, -12.0], [60.0, -5.0], [-50.0, -5.0]]},
    ],
    "water": {
        "phreatic": [[-50.0, -0.5], [5.0, -0.5], [22.0, 3.0], [28.0, 4.0], [60.0, 4.0]],
        "reference_line": [
            {"line": [[-50.0, -3.5], [60.0, -3.5]], "head": [[-50.0, -0.5], [5.0, -0.5], [22.0, 3.0], [28.0, 4.0], [60.0, 4.0]]},
            {"line": [[-50.0, -5.0], [60.0, -5.0]], "head": [[-50.0, 2.2], [5.0, 2.5], [28.0, 4.0], [60.0, 4.0]]},
        ],
    },
}
case(
    "uplift-van",
    "Uplift-Van on one slip plane of two circles: the dike of examples/uplift.toml, the horizontal part along the base of the clay.",
    DIKE,
    settings=UPLIFT,
    uplift_van={"left": [-8.0, 4.0], "right": [14.0, 12.0], "tangent": -5.0},
)
case(
    "uplift-van-search",
    "Uplift-Van with its search on the same dike. The passive centre may not come below +5 m, "
    "so that the search does not end on the bound described in docs/theory/uplift-van.md.",
    DIKE,
    settings=UPLIFT,
    uplift_van_search={"left": {"x": [-30.0, 15.0], "y": [5.0, 20.0]}, "right": {"x": [-5.0, 26.0], "y": [5.0, 25.0]}, "tangent": [-7.0, -2.0], "seed": 1},
)


def main() -> int:
    only_toml = "--toml" in sys.argv[1:]
    (HERE / "cases").mkdir(exist_ok=True)
    for name, (about, c) in CASES.items():
        header = f"{name}: comparison with D-Stability.\n{about}\nWritten by validation/dstability/make_cases.py; change the script, not this file.\nSoil parameters are illustrative, not site data."
        (HERE / "cases" / f"{name}.toml").write_text(stix.dump_toml(c, header))
        if not only_toml:
            # the options of our own searches have no place in a .stix file
            scenarios = stix.to_stix(c, HERE / "stix" / f"{name}.stix")
            print(f"{name}: {len(scenarios)} scenario(s)")
    print(f"{len(CASES)} cases written to {HERE / 'cases'}" + ("" if only_toml else f" and {HERE / 'stix'}"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
