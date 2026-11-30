"""Case files of slipplane2d and D-Stability files (.stix), both ways.

`to_stix` writes a case of slipplane2d as a .stix file with Deltares
GEOLib, `from_stix` reads a .stix file back as a case, `results` reads
what D-Stability computed, and `dump_toml` writes a case as TOML.

Needs Python 3.11 and `pip install d-geolib` (written with 2.9.1).

What does not go over is refused with a message, never dropped in
silence; see `README.md` in this directory for the list.
"""

from __future__ import annotations

import math
import tomllib
from pathlib import Path

GAMMA_W = 9.81
EPS = 1e-9


class Unsupported(Exception):
    """The case has something the other program cannot hold."""


# ---------------------------------------------------------------- the case

STAGE_PARTS = ("polygon", "water", "load", "line_load", "consolidation", "forbidden_line")
TASKS = ("circle", "plane", "uplift_van", "search", "spencer_search", "uplift_van_search")


def load_case(path) -> dict:
    with open(path, "rb") as f:
        return tomllib.load(f)


def stages_of(case: dict) -> list[dict]:
    """The stages of a case, each complete, by the rule of the case file:
    a stage is a copy of the one before it with the parts it gives
    replaced whole, and the state belongs to the stage that gives it."""
    if "surface" in case or "layer" in case:
        raise Unsupported("layers under a surface: write the cross-section as [[polygon]] blocks")
    top = {k: case.get(k, {} if k == "water" else []) for k in STAGE_PARTS}
    if "water" not in case:
        top["water"] = None
    if "stage" not in case:
        return [dict(top, name="stage 1", state=case.get("state"))]
    out = []
    current = top
    for i, st in enumerate(case["stage"]):
        if "surface" in st or "layer" in st:
            raise Unsupported("layers under a surface in a stage")
        current = dict(current)
        for k in STAGE_PARTS:
            if k in st:
                current[k] = st[k]
        state = st.get("state", case.get("state") if i == 0 else None)
        out.append(dict(current, name=st.get("name", f"stage {i + 1}"), state=state))
    return out


def extent(stage: dict) -> tuple[float, float]:
    xs = [p[0] for poly in stage["polygon"] for p in poly["points"]]
    return min(xs), max(xs)


def area2(points) -> float:
    """Twice the signed area; positive is anticlockwise."""
    n = len(points)
    return sum(points[i][0] * points[(i + 1) % n][1] - points[(i + 1) % n][0] * points[i][1] for i in range(n))


def inside(points, x, y) -> bool:
    """Point in polygon, the boundary counts as inside."""
    n = len(points)
    odd = False
    for i in range(n):
        (x1, y1), (x2, y2) = points[i], points[(i + 1) % n]
        cross = (x2 - x1) * (y - y1) - (y2 - y1) * (x - x1)
        if abs(cross) < 1e-9 and min(x1, x2) - EPS <= x <= max(x1, x2) + EPS and min(y1, y2) - EPS <= y <= max(y1, y2) + EPS:
            return True
        if (y1 > y) != (y2 > y) and x < x1 + (y - y1) * (x2 - x1) / (y2 - y1):
            odd = not odd
    return odd


# ------------------------------------------------------------------ to .stix


def _strength(soil: dict):
    """Mohr-Coulomb, SHANSEP and table parameters of a soil, and the model
    above and below the phreatic line. D-Stability holds one set of each
    per soil."""
    below = soil["strength"]
    above = soil.get("strength_above", below)
    mc = su = table = None
    kinds = []
    for part in (above, below):
        model = part["model"]
        if model == "mohr_coulomb":
            this = (part.get("c", 0.0), part["phi"], part.get("psi", part["phi"]))
            if mc is not None and mc != this:
                raise Unsupported(f"soil {soil['name']}: two different Mohr-Coulomb sets in one soil")
            mc = this
            kinds.append("mc")
        elif model == "shansep":
            su = (part["s"], part["m"])
            kinds.append("shansep")
        elif model == "su_table":
            table = (part["table"], part.get("m", 1.0))
            kinds.append("table")
        elif model == "su":
            if part.get("increase", 0.0) != 0.0:
                raise Unsupported(f"soil {soil['name']}: su that grows with depth has no D-Stability model")
            # a flat table with m = 1 is a constant su
            table = ([[0.0, part["su"]], [1.0e4, part["su"]]], 1.0)
            kinds.append("table")
        else:
            raise Unsupported(f"soil {soil['name']}: strength model {model}")
    return mc, su, table, kinds


def _soil(soil: dict):
    from geolib.soils import MohrCoulombParameters, ShearStrengthModelTypePhreaticLevel as Kind, Soil, SoilWeightParameters, SuTablePoint, UndrainedParameters

    mc, su, table, kinds = _strength(soil)
    name = {"mc": Kind.MOHR_COULOMB, "shansep": Kind.SHANSEP, "table": Kind.SUTABLE}
    out = Soil(name=soil["name"], code=soil["name"])
    out.soil_weight_parameters = SoilWeightParameters(unsaturated_weight=soil["gamma_unsat"], saturated_weight=soil["gamma_sat"])
    c, phi, psi = mc if mc else (0.0, 0.0, 0.0)
    out.mohr_coulomb_parameters = MohrCoulombParameters(cohesion=c, friction_angle=phi, dilatancy_angle=psi)
    undrained = {}
    if su:
        undrained.update(shear_strength_ratio=su[0], strength_increase_exponent=su[1])
    if table:
        undrained.update(su_table=[SuTablePoint(stress=p[0], su=p[1]) for p in table[0]])
        if not su:
            undrained.update(strength_increase_exponent=table[1])
        elif abs(su[1] - table[1]) > EPS:
            raise Unsupported(f"soil {soil['name']}: SHANSEP and a table with different m in one soil")
    out.undrained_parameters = UndrainedParameters(**undrained)
    out.shear_strength_model_above_phreatic_level = name[kinds[0]]
    out.shear_strength_model_below_phreatic_level = name[kinds[1]]
    return out


def _points(line):
    from geolib.geometry.one import Point

    return [Point(x=float(p[0]), z=float(p[1])) for p in line]


def _degrees(per_soil: dict, layers: list[tuple[int, str]]):
    from geolib.models.dstability.loads import Consolidation

    return [Consolidation(layer_id=i, degree=float(per_soil.get(soil, 100.0))) for i, soil in layers]


def _write_stage(model, stage: dict, scenario: int, index: int) -> None:
    from geolib.models.dstability.loads import LineLoad, UniformLoad
    from geolib.models.dstability.reinforcements import ForbiddenLine
    from geolib.models.dstability.states import DStabilityStateLinePoint, DStabilityStatePoint, DStabilityStress

    where = dict(scenario_index=scenario, stage_index=index)
    layers = []  # (layer id, soil), in the order of the polygons
    for n, poly in enumerate(stage["polygon"]):
        pts = [list(map(float, p)) for p in poly["points"]]
        if area2(pts) > 0.0:
            pts.reverse()  # GEOLib wants clockwise
        layers.append((model.add_layer(_points(pts), poly["soil"], label=f"{poly['soil']} {n + 1}", **where), poly["soil"]))

    water = stage["water"]
    if water is not None:
        if water.get("suction", False):
            raise Unsupported("suction above the phreatic line")
        x0, x1 = extent(stage)
        phreatic = water.get("phreatic") or [[x0, water["phreatic_level"]], [x1, water["phreatic_level"]]]
        model.add_head_line(_points(phreatic), label="phreatic line", is_phreatic_line=True, **where)
        for n, ref in enumerate(water.get("reference_line", [])):
            above = ref.get("head_above", ref.get("head"))
            below = ref.get("head_below", ref.get("head"))
            top = model.add_head_line(_points(above), label=f"head above line {n + 1}", **where)
            bottom = top if above == below else model.add_head_line(_points(below), label=f"head below line {n + 1}", **where)
            model.add_reference_line(_points(ref["line"]), bottom_headline_id=bottom, top_head_line_id=top, label=f"line {n + 1}", **where)

    state = stage.get("state")
    if state:
        kind = state["kind"]

        def stress(value, kind=kind):
            if kind == "pop":
                return DStabilityStress(pop=float(value), state_type="Pop")
            if kind == "ocr":
                return DStabilityStress(ocr=float(value), state_type="Ocr")
            return DStabilityStress(state_type="YieldStress")

        added = []
        for p in state.get("point", []):
            hit = [i for (i, _), poly in zip(layers, stage["polygon"]) if inside(poly["points"], p["x"], p["y"])]
            if not hit:
                raise Unsupported(f"state point ({p['x']}, {p['y']}) lies in no polygon")
            own = p.get("kind", kind)
            if own == "yield_stress" and not p.get("at_point", False):
                # in D-Stability a yield stress holds at the point, not in the whole layer
                raise Unsupported("a state point with a yield stress without `at_point = true`")
            sid = model.add_state_point(DStabilityStatePoint(layer_id=hit[0], point=_points([[p["x"], p["y"]]])[0], stress=stress(p["value"], own)), **where)
            if own == "yield_stress":
                added.append((str(sid), p["value"]))
        lines = []
        if state.get("line") and not state.get("extend", False):
            # D-Stability holds the value of the outer lines above and below them
            raise Unsupported("state lines without `extend = true` in [state]")
        for line in state.get("line", []):
            below = line.get("value_below", line["value"])
            if [v[0] for v in below] != [v[0] for v in line["value"]]:
                raise Unsupported("a state line whose value and value_below have different x")
            values = [DStabilityStateLinePoint(above=stress(a[1]), below=stress(b[1]), x=float(a[0])) for a, b in zip(line["value"], below)]
            lines.append((model.add_state_line(_points(line["line"]), values, **where), [(a[1], b[1]) for a, b in zip(line["value"], below)]))
        # GEOLib has no argument for the yield stress: set it in what it made
        states = model._get_state(scenario, index)
        for sp in states.StatePoints:
            for sid, value in added:
                if sp.Id == sid:
                    sp.Stress.YieldStress = float(value)
        if kind == "yield_stress":
            for made, vals in lines:
                for v, (above, below) in zip(made.Values, vals):
                    v.Above.YieldStress = float(above)
                    v.Below.YieldStress = float(below)

    for n, load in enumerate(stage["load"]):
        model.add_load(
            UniformLoad(label=f"load {n + 1}", start=load["x_start"], end=load["x_end"], magnitude=load["q"], angle_of_distribution=load.get("spread", 0.0)),
            _degrees(load.get("consolidation", {}), layers),
            **where,
        )
    for n, load in enumerate(stage["line_load"]):
        # By equations (9.1) and (9.2) of the D-Stability manual a positive angle
        # leans towards -x; in the case file it leans towards +x.
        model.add_load(
            LineLoad(label=f"line load {n + 1}", location=_points([[load["x"], load["y"]]])[0], angle=-float(load.get("angle", 0.0)), magnitude=load["force"], angle_of_distribution=load.get("spread", 0.0)),
            _degrees(load.get("consolidation", {}), layers),
            **where,
        )
    soils = {soil for _, soil in layers}
    for entry in stage["consolidation"]:
        for key in ("load", "soil"):
            if entry[key] not in soils:
                raise Unsupported(f"consolidation names {entry[key]}, which has no polygon in stage {stage['name']}")
    for lid, soil in layers:
        per_soil = {e["soil"]: e["degree"] for e in stage["consolidation"] if e["load"] == soil}
        if per_soil:
            # D-Stability has no degree for the weight of a layer in the layer itself
            if soil in per_soil and per_soil[soil] != 100.0:
                raise Unsupported(f"a degree of consolidation of {soil} under its own weight")
            others = [(i, s) for i, s in layers if i != lid]
            # not `add_soil_layer_consolidations`: GEOLib 2.9.1 looks the layer up by
            # the stage index alone and fails in any scenario but the first
            model._get_loads(scenario, index).add_layer_load(lid, _degrees(per_soil, others))

    for n, line in enumerate(stage["forbidden_line"]):
        pts = line["points"]
        if len(pts) != 2:
            raise Unsupported("a forbidden line of more than two points")
        a, b = _points(pts)
        model.add_reinforcement(ForbiddenLine(label=f"forbidden line {n + 1}", start=a, end=b), **where)


def _range(r) -> tuple[float, float, int]:
    if isinstance(r, dict):
        return float(r["min"]), float(r["max"]), int(r["n"])
    return float(r), float(r), 1


def _pair(b) -> tuple[float, float]:
    return (float(b[0]), float(b[1])) if isinstance(b, list) else (float(b), float(b))


def _analysis(case: dict):
    from geolib.models.dstability import analysis as a

    settings = case.get("settings", {})
    size = a.DStabilitySlipPlaneConstraints(
        is_size_constraints_enabled=settings.get("min_depth", 0.0) > 0.0 or settings.get("min_length", 0.0) > 0.0,
        minimum_slip_plane_depth=settings.get("min_depth", 0.0),
        minimum_slip_plane_length=settings.get("min_length", 0.0),
    )
    if "entry_zone" in settings or "exit_zone" in settings:
        raise Unsupported("entry and exit zones: which of zone A and zone B of D-Stability is which was not checked")
    genetic = a.DStabilityGeneticSlipPlaneConstraints(
        is_enabled=settings.get("min_base_angle", 0.0) > 0.0 or settings.get("min_thrust_inside", 0.0) > 0.0,
        minimum_angle_between_slices=settings.get("min_base_angle", 0.0),
        minimum_thrust_line_percentage_inside_slices=100.0 * settings.get("min_thrust_inside", 0.0),
    )
    method = settings.get("method", "bishop")
    if "circle" in case:
        c = case["circle"]
        if method == "spencer":
            raise Unsupported("Spencer on a circle: give the slip plane as [plane] points")
        return a.DStabilityBishopAnalysisMethod(circle=a.DStabilityCircle(center=_points([[c["xc"], c["yc"]]])[0], radius=c["r"]))
    if "search" in case:
        s = case["search"]
        (x0, x1, nx), (y0, y1, ny), (t0, t1, nt) = _range(s["xc"]), _range(s["yc"]), _range(s["tangent"])
        dx = (x1 - x0) / (nx - 1) if nx > 1 else None
        dy = (y1 - y0) / (ny - 1) if ny > 1 else None
        if dx and dy and abs(dx - dy) > 1e-9:
            raise Unsupported(f"a search grid with a spacing of {dx:g} in x and {dy:g} in y: D-Stability has one spacing")
        return a.DStabilityBishopBruteForceAnalysisMethod(
            extrapolate_search_space=s.get("move_grid", True),
            search_grid=a.DStabilitySearchGrid(bottom_left=_points([[x0, y0]])[0], number_of_points_in_x=nx, number_of_points_in_z=ny, space=dx or dy or 1.0),
            slip_plane_constraints=size,
            bottom_tangent_line_z=t0,
            number_of_tangent_lines=nt,
            space_tangent_lines=(t1 - t0) / (nt - 1) if nt > 1 else 1.0,
        )
    if "plane" in case:
        return a.DStabilitySpencerAnalysisMethod(slipplane=_points(case["plane"]["points"]), slip_plane_constraints=genetic)
    if "spencer_search" in case:
        pts = case["spencer_search"]["point"]
        return a.DStabilitySpencerGeneticAnalysisMethod(
            slip_plane_a=_points([p["from"] for p in pts]), slip_plane_b=_points([p["to"] for p in pts]), slip_plane_constraints=genetic
        )
    if "uplift_van" in case:
        u = case["uplift_van"]
        return a.DStabilityUpliftVanAnalysisMethod(
            first_circle=a.DStabilityCircle(center=_points([u["left"]])[0], radius=u["left"][1] - u["tangent"]), second_circle_center=_points([u["right"]])[0]
        )
    if "uplift_van_search" in case:
        u = case["uplift_van_search"]

        def area(rect):
            (xa, xb), (ya, yb) = _pair(rect["x"]), _pair(rect["y"])
            return a.DStabilitySearchArea(top_left=_points([[xa, yb]])[0], width=xb - xa, height=yb - ya)

        t0, t1 = _pair(u["tangent"])
        return a.DStabilityUpliftVanParticleSwarmAnalysisMethod(
            search_area_a=area(u["left"]), search_area_b=area(u["right"]), slip_plane_constraints=size, tangent_area_height=t1 - t0, tangent_area_top_z=t1
        )
    raise Unsupported("the case has no slip plane and no search")


def to_stix(case: dict, path) -> list[str]:
    """Write `case` as a .stix file. A case with stages becomes one
    scenario per stage, holding that stage and all before it, with one
    calculation: D-Stability then gives every stage its factor of safety
    with the history before it. Returns the labels of the scenarios."""
    from geolib.models.dstability import DStabilityModel

    stages = stages_of(case)
    model = DStabilityModel()
    for soil in case["soil"]:
        model.add_soil(_soil(soil))
    method = _analysis(case)
    labels = []
    for k, last in enumerate(stages):
        if k == 0:
            scenario = 0
            model.datastructure.scenarios[0].Label = last["name"]
        else:
            scenario = model.add_scenario(label=last["name"])
            scenario = len(model.datastructure.scenarios) - 1
        labels.append(last["name"])
        for j, stage in enumerate(stages[: k + 1]):
            if j > 0:
                model.add_stage(scenario_index=scenario, label=stage["name"])
            else:
                model.datastructure.scenarios[scenario].Stages[0].Label = stage["name"]
            _write_stage(model, stage, scenario, j)
        if k > 0 and not model.datastructure.scenarios[scenario].Calculations:
            model.add_calculation(scenario_index=scenario, label="Calculation 1")
        model.set_model(method, scenario_index=scenario, calculation_index=0)
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    model.serialize(path)
    return labels


# ---------------------------------------------------------------- from .stix


def parse(path):
    from geolib.models.dstability import DStabilityModel

    model = DStabilityModel()
    model.parse(Path(path))
    return model


def _by_id(items, ident):
    for item in items:
        if item.Id == ident:
            return item
    raise Unsupported(f"the file names id {ident}, which it does not hold")


def _xy(p) -> list[float]:
    return [float(p.X), float(p.Z)]


def _soil_back(s) -> dict:
    out = {"name": s.Code, "gamma_unsat": s.VolumetricWeightAbovePhreaticLevel, "gamma_sat": s.VolumetricWeightBelowPhreaticLevel}

    def part(kind):
        kind = kind.value
        if kind == "MohrCoulombAdvanced":
            m = s.MohrCoulombAdvancedShearStrengthModel
            return {"model": "mohr_coulomb", "c": m.Cohesion, "phi": m.FrictionAngle, "psi": m.Dilatancy}
        if kind == "MohrCoulombClassic":
            m = s.MohrCoulombClassicShearStrengthModel
            # the classic model is the one with dilatancy equal to the friction angle
            return {"model": "mohr_coulomb", "c": m.Cohesion, "phi": m.FrictionAngle, "psi": m.FrictionAngle}
        if kind == "Su":
            m = s.SuShearStrengthModel
            return {"model": "shansep", "s": m.ShearStrengthRatio, "m": m.StrengthIncreaseExponent}
        if kind == "SuTable":
            t = s.SuTable
            return {"model": "su_table", "table": [[p.EffectiveStress, p.Su] for p in t.SuTablePoints], "m": t.StrengthIncreaseExponent}
        raise Unsupported(f"soil {s.Code}: strength model {kind}")

    below = part(s.ShearStrengthModelTypeBelowPhreaticLevel)
    above = part(s.ShearStrengthModelTypeAbovePhreaticLevel)
    out["strength"] = below
    if above != below:
        out["strength_above"] = above
    return out


def _without_islands(polygons: list[dict]) -> list[dict]:
    """D-Stability lets a layer lie inside another one, as an island. A
    polygon of slipplane2d has no holes: the layer around an island is
    cut in two by a vertical line through the island."""
    from shapely.geometry import LineString, Polygon
    from shapely.ops import split

    shapes = [Polygon(p["points"]) for p in polygons]
    out = []
    for i, (poly, shape) in enumerate(zip(polygons, shapes)):
        islands = [other for j, other in enumerate(shapes) if j != i and shape.contains(other.representative_point()) and shape.buffer(1e-6).contains(other)]
        if not islands:
            out.append(poly)
            continue
        pieces = [shape]
        for island in islands:
            pieces = [p.difference(island) for p in pieces]
            x = island.centroid.x
            _, y0, _, y1 = shape.bounds
            cut = LineString([(x, y0 - 1.0), (x, y1 + 1.0)])
            pieces = [part for p in pieces for g in (p.geoms if hasattr(p, "geoms") else [p]) for part in split(g, cut).geoms]
        for part in pieces:
            if part.interiors:
                raise Unsupported(f"an island in layer {poly['soil']} that one vertical cut does not open")
            if part.area > 1e-9:
                out.append({"soil": poly["soil"], "points": [[round(x, 9), round(y, 9)] for x, y in list(part.exterior.coords)[:-1]]})
    return out


def _span(line, x0, x1):
    """A line of D-Stability holds its end values beyond its ends; a line
    of the case file must reach over the whole model."""
    line = sorted(([float(x), float(y)] for x, y in line), key=lambda p: p[0])
    # an end within a micrometre of the edge is the edge
    if abs(line[0][0] - x0) < 1e-6:
        line[0][0] = x0
    if abs(line[-1][0] - x1) < 1e-6:
        line[-1][0] = x1
    if line[0][0] > x0:
        line.insert(0, [x0, line[0][1]])
    if line[-1][0] < x1:
        line.append([x1, line[-1][1]])
    return line


def _stage_back(ds, stage, without=()) -> dict:
    soil_code = {s.Id: s.Code for s in ds.soils.Soils}
    geometry = _by_id(ds.geometries, stage.GeometryId)
    soil_of = {sl.LayerId: soil_code[sl.SoilId] for sl in _by_id(ds.soillayers, stage.SoilLayersId).SoilLayers}
    out = {"name": stage.Label or "stage"}
    out["polygon"] = _without_islands([{"soil": soil_of[layer.Id], "points": [_xy(p) for p in layer.Points]} for layer in geometry.Layers])

    net = _by_id(ds.waternets, stage.WaternetId)
    if net.UnitWeightWater is not None and abs(net.UnitWeightWater - GAMMA_W) > 1e-9:
        raise Unsupported(f"a unit weight of water of {net.UnitWeightWater}: slipplane2d has 9.81")
    out["water"] = None
    x0, x1 = extent(out)
    if net.PhreaticLineId:
        heads = {h.Id: _span([_xy(p) for p in h.Points], x0, x1) for h in net.HeadLines}
        water = {"phreatic": heads[net.PhreaticLineId]}
        refs = []
        for ref in net.ReferenceLines:
            line = _span([_xy(p) for p in ref.Points], x0, x1)
            top, bottom = heads.get(ref.TopHeadLineId), heads.get(ref.BottomHeadLineId)
            if top is None or bottom is None:
                raise Unsupported("a reference line without a head line above or below")
            refs.append({"line": line, "head": top} if top == bottom else {"line": line, "head_above": top, "head_below": bottom})
        # the case file wants them from the top down
        refs.sort(key=lambda r: -sum(p[1] for p in r["line"]) / len(r["line"]))
        if refs:
            water["reference_line"] = refs
        out["water"] = water

    loads = _by_id(ds.loads, stage.LoadsId)
    if loads.Trees and "trees" not in without:
        raise Unsupported("a tree load (leave it out with --without trees)")
    quake = loads.Earthquake
    if quake and any(abs(float(v or 0.0)) > 0.0 for v in (quake.HorizontalFactor, quake.VerticalFactor)):
        raise Unsupported("an earthquake")

    def per_soil(consolidations):
        degrees = {}
        for c in consolidations or []:
            soil = soil_of[c.LayerId]
            if degrees.setdefault(soil, float(c.Degree)) != float(c.Degree):
                raise Unsupported(f"two polygons of {soil} with different degrees of consolidation")
        return {k: v for k, v in degrees.items() if v != 100.0}

    out["load"] = []
    for load in loads.UniformLoads or []:
        entry = {"x_start": float(load.Start), "x_end": float(load.End), "q": float(load.Magnitude), "spread": float(load.Spread)}
        if per_soil(load.Consolidations):
            entry["consolidation"] = per_soil(load.Consolidations)
        out["load"].append(entry)
    out["line_load"] = []
    for load in loads.LineLoads or []:
        entry = {"x": float(load.Location.X), "y": float(load.Location.Z), "force": float(load.Magnitude), "spread": float(load.Spread)}
        if float(load.Angle) != 0.0:
            entry["angle"] = -float(load.Angle)  # see `_write_stage` for the sign
        if per_soil(load.Consolidations):
            entry["consolidation"] = per_soil(load.Consolidations)
        out["line_load"].append(entry)
    pairs = {}
    for ll in loads.LayerLoads or []:
        for soil, degree in per_soil(ll.Consolidations).items():
            key = (soil_of[ll.LayerId], soil)
            if pairs.setdefault(key, degree) != degree:
                raise Unsupported(f"two polygons of {key[0]} with different degrees of consolidation in {soil}")
    out["consolidation"] = [{"load": a, "soil": b, "degree": d} for (a, b), d in pairs.items()]

    reinforcements = _by_id(ds.reinforcements, stage.ReinforcementsId)
    if (reinforcements.Geotextiles or reinforcements.Nails) and "reinforcements" not in without:
        raise Unsupported("geotextiles or nails (leave them out with --without reinforcements)")
    out["forbidden_line"] = [{"points": [_xy(f.Start), _xy(f.End)]} for f in reinforcements.ForbiddenLines]

    decorations = _by_id(ds.decorations, stage.DecorationsId)
    if decorations.Excavations or decorations.Elevations:
        raise Unsupported("excavations or berms as decorations")

    states = _by_id(ds.states, stage.StateId)
    points, lines, line_kinds = [], [], set()

    def value(stress):
        kind = stress.StateType.value if stress.StateType else "Pop"
        return {"Pop": stress.Pop, "Ocr": stress.Ocr, "YieldStress": stress.YieldStress}[kind], {"Pop": "pop", "Ocr": "ocr", "YieldStress": "yield_stress"}[kind]

    for sp in states.StatePoints or []:
        v, kind = value(sp.Stress)
        point = {"x": float(sp.Point.X), "y": float(sp.Point.Z), "value": v, "kind": kind}
        if kind == "yield_stress":
            # D-Stability gives the layer the POP that makes this yield stress at the point
            point["at_point"] = True
        points.append(point)
    for sl in states.StateLines or []:
        line = _span([_xy(p) for p in sl.Points], x0, x1)
        above, below = [], []
        for v in sorted(sl.Values or [], key=lambda v: float(v.X)):
            (a, ka), (b, kb) = value(v.Above), value(v.Below)
            line_kinds.update((ka, kb))
            above.append([float(v.X), a])
            below.append([float(v.X), b])
        if not above:
            continue
        # D-Stability holds the first and the last value to the ends of the line
        for vals in (above, below):
            if vals[0][0] > line[0][0]:
                vals.insert(0, [line[0][0], vals[0][1]])
            if vals[-1][0] < line[-1][0]:
                vals.append([line[-1][0], vals[-1][1]])
        entry = {"line": line, "value": above}
        if below != above:
            entry["value_below"] = below
        lines.append(entry)
    out["state"] = None
    if points or lines:
        if len(line_kinds) > 1:
            raise Unsupported("state lines of different kinds (POP, OCR, yield stress) in one stage")
        kind = line_kinds.pop() if line_kinds else points[0]["kind"]
        state = {"kind": kind}
        if lines:
            lines.sort(key=lambda entry: -sum(p[1] for p in entry["line"]) / len(entry["line"]))
            state["extend"] = True
            state["line"] = lines
        for p in points:
            if p["kind"] == kind:
                del p["kind"]
        if points:
            state["point"] = points
        out["state"] = state
    return out


def _task_back(settings) -> tuple[str, str, dict, dict]:
    """(method, table name, table, settings of the case file)."""
    kind = settings.AnalysisType.value
    extra = {}

    def size(c):
        if c and c.IsSizeConstraintsEnabled:
            extra.update(min_depth=c.MinimumSlipPlaneDepth, min_length=c.MinimumSlipPlaneLength)
        if c and (c.IsZoneAConstraintsEnabled or c.IsZoneBConstraintsEnabled):
            raise Unsupported("zone A or zone B constraints")

    def genetic(c):
        if c and c.IsEnabled:
            extra.update(min_base_angle=c.MinimumAngleBetweenSlices, min_thrust_inside=c.MinimumThrustLinePercentageInsideSlices / 100.0)

    if kind == "Bishop":
        c = settings.Bishop.Circle
        return "bishop", "circle", {"xc": float(c.Center.X), "yc": float(c.Center.Z), "r": float(c.Radius)}, extra
    if kind == "BishopBruteForce":
        b = settings.BishopBruteForce
        g, t = b.SearchGrid, b.TangentLines
        size(b.SlipPlaneConstraints)

        def rng(lo, n, space):
            return {"min": lo, "max": lo + (n - 1) * space, "n": n} if n > 1 else lo

        table = {
            "xc": rng(float(g.BottomLeft.X), g.NumberOfPointsInX, g.Space),
            "yc": rng(float(g.BottomLeft.Z), g.NumberOfPointsInZ, g.Space),
            "tangent": rng(float(t.BottomTangentLineZ), t.NumberOfTangentLines, t.Space),
            "move_grid": bool(b.GridEnhancements.ExtrapolateSearchSpace) if b.GridEnhancements else True,
        }
        return "bishop", "search", table, extra
    if kind == "Spencer":
        genetic(settings.Spencer.SlipPlaneConstraints)
        return "spencer", "plane", {"points": [_xy(p) for p in settings.Spencer.SlipPlane]}, extra
    if kind == "SpencerGenetic":
        g = settings.SpencerGenetic
        genetic(g.SlipPlaneConstraints)
        a, b = [_xy(p) for p in g.SlipPlaneA], [_xy(p) for p in g.SlipPlaneB]
        if len(a) != len(b):
            raise Unsupported("slip planes A and B of the Spencer search with a different number of points")
        return "spencer", "spencer_search", {"point": [{"from": p, "to": q} for p, q in zip(a, b)]}, extra
    if kind == "UpliftVan":
        s = settings.UpliftVan.SlipPlane
        left = _xy(s.FirstCircleCenter)
        return "uplift_van", "uplift_van", {"left": left, "right": _xy(s.SecondCircleCenter), "tangent": left[1] - float(s.FirstCircleRadius)}, extra
    if kind == "UpliftVanParticleSwarm":
        u = settings.UpliftVanParticleSwarm
        size(u.SlipPlaneConstraints)

        def rect(area):
            x, y = _xy(area.TopLeft)
            return {"x": [x, x + area.Width], "y": [y - area.Height, y]}

        top = float(u.TangentArea.TopZ)
        return "uplift_van", "uplift_van_search", {"left": rect(u.SearchAreaA), "right": rect(u.SearchAreaB), "tangent": [top - u.TangentArea.Height, top]}, extra
    raise Unsupported(f"analysis type {kind}")


def from_stix(path, scenario: int = 0, calculation: int = 0, without=()) -> dict:
    """One scenario of a .stix file as a case: its stages, and the slip
    plane or search of one of its calculations. D-Stability computes the
    last stage of a scenario; a case of slipplane2d computes every stage,
    and its last result is the one to compare. `without` names what may
    be left out although the file has it: "trees", "reinforcements"."""
    model = path if hasattr(path, "datastructure") else parse(path)
    ds = model.datastructure
    sc = ds.scenarios[scenario]
    stages = [_stage_back(ds, st, without) for st in sc.Stages]
    used = {poly["soil"] for st in stages for poly in st["polygon"]}
    case = {"soil": [_soil_back(s) for s in ds.soils.Soils if s.Code in used]}

    def parts(st, previous=None):
        out = {}
        for k in STAGE_PARTS:
            v = st[k]
            if previous is not None and v == previous[k]:
                continue
            if v is None or (v == [] and previous is None):
                continue
            out[k] = v
        if st["state"]:
            out["state"] = st["state"]
        return out

    if len(stages) == 1:
        case.update(parts(stages[0]))
    else:
        case["stage"] = []
        for i, st in enumerate(stages):
            if i > 0 and st["water"] is None and stages[i - 1]["water"] is not None:
                raise Unsupported("a stage without water after a stage with water")
            entry = {"name": f"{i + 1} {st['name']}".replace("/", " ").replace(",", " ")}
            entry.update(parts(st, stages[i - 1] if i else None))
            case["stage"].append(entry)
    settings = _by_id(ds.calculationsettings, sc.Calculations[calculation].CalculationSettingsId)
    if settings.CalculationType and settings.CalculationType.value != "Deterministic":
        raise Unsupported(f"a calculation of type {settings.CalculationType.value}")
    method, name, table, extra = _task_back(settings)
    case["settings"] = {"method": method, **extra}
    case[name] = table
    return case


# ------------------------------------------------------------------- results

SLICE_COLUMNS = [
    ("x", None),
    ("width", "Width"),
    ("y_base", None),
    ("alpha_deg", "BottomAngle"),
    ("weight", "Weight"),
    ("sigma_v", "TotalStress"),
    ("u", "TotalPorePressure"),
    ("sigma_v_eff", "EffectiveStress"),
    ("sigma_n_eff", "NormalStress"),
    ("tau", "ShearStress"),
    ("yield_stress", "YieldStress"),
    ("load_stress", "LoadStress"),
    ("su", "SuOutput"),
]


def _number(v) -> float:
    try:
        return float(v)
    except (TypeError, ValueError):
        return math.nan


def results(path) -> list[dict]:
    """What D-Stability computed, per scenario and calculation that has a
    result: the factor of safety, the slip plane and the slices."""
    model = path if hasattr(path, "datastructure") else parse(path)
    ds = model.datastructure
    info = ds.projectinfo
    out = []
    for i, sc in enumerate(ds.scenarios):
        for j, calc in enumerate(sc.Calculations or []):
            if not calc.ResultId:
                continue
            try:
                res = model.get_result(i, j)
            except ValueError:
                continue  # the file names a result it does not hold
            if not hasattr(res, "FactorOfSafety"):
                continue  # a probabilistic calculation
            settings = _by_id(ds.calculationsettings, calc.CalculationSettingsId)
            if settings.CalculationType and settings.CalculationType.value != "Deterministic":
                continue  # design values: other soil parameters than those in the file
            entry = {
                "scenario": sc.Label,
                "stage": sc.Stages[-1].Label,
                "calculation": calc.Label,
                "scenario_index": i,
                "calculation_index": j,
                "kind": type(res).__name__.replace("Result", ""),
                "fos": _number(res.FactorOfSafety),
                "application": info.ApplicationModified or info.ApplicationCreated or "",
            }
            if getattr(res, "Circle", None) is not None:
                entry["circle"] = {"xc": float(res.Circle.Center.X), "yc": float(res.Circle.Center.Z), "r": float(res.Circle.Radius)}
            if getattr(res, "LeftCenter", None) is not None:
                entry["uplift_van"] = {"left": _xy(res.LeftCenter), "right": _xy(res.RightCenter), "tangent": float(res.TangentLine)}
            if getattr(res, "SlipPlane", None):
                entry["plane"] = {"points": [_xy(p) for p in res.SlipPlane]}
            slices = []
            for s in res.Slices or []:
                row = {}
                for name, field in SLICE_COLUMNS:
                    if field:
                        row[name] = _number(getattr(s, field))
                row["x_left"], row["x_right"] = float(s.BottomLeft.X), float(s.BottomRight.X)
                row["x"] = 0.5 * (row["x_left"] + row["x_right"])
                row["y_base"] = 0.5 * (float(s.BottomLeft.Z) + float(s.BottomRight.Z))
                slices.append(row)
            entry["slices"] = slices
            out.append(entry)
    return out


# ---------------------------------------------------------------------- TOML


def _value(v) -> str:
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, float):
        if not math.isfinite(v):
            raise Unsupported("a value that is not a number")
        s = repr(round(v, 10))
        return s if ("." in s or "e" in s) else s + ".0"
    if isinstance(v, str):
        return '"' + v.replace("\\", "\\\\").replace('"', '\\"') + '"'
    if isinstance(v, dict):
        return "{ " + ", ".join(f"{_key(k)} = {_value(x)}" for k, x in v.items()) + " }"
    if isinstance(v, (list, tuple)):
        if v and all(isinstance(x, dict) for x in v):
            return "[\n" + "".join(f"    {_value(x)},\n" for x in v) + "]"
        return "[" + ", ".join(_value(x) for x in v) + "]"
    raise Unsupported(f"a value of type {type(v).__name__}")


def _key(k: str) -> str:
    return k if k.replace("_", "").replace("-", "").isalnum() else _value(k)


def _is_tables(v) -> bool:
    return isinstance(v, list) and bool(v) and all(isinstance(x, dict) for x in v)


def dump_toml(case: dict, header: str = "") -> str:
    """A case as TOML: tables at the top level, their lists of tables as
    `[[table.list]]`, everything deeper inline."""
    out = [f"# {line}".rstrip() for line in header.splitlines()]
    if out:
        out.append("")
    for k, v in case.items():
        if not isinstance(v, dict) and not _is_tables(v):
            out.append(f"{_key(k)} = {_value(v)}")
    for k, v in case.items():
        if isinstance(v, dict):
            out.append(f"\n[{_key(k)}]")
            for kk, vv in v.items():
                if not _is_tables(vv):
                    out.append(f"{_key(kk)} = {_value(vv)}")
            for kk, vv in v.items():
                if _is_tables(vv):
                    for item in vv:
                        out.append(f"\n[[{_key(k)}.{_key(kk)}]]")
                        out.extend(f"{_key(a)} = {_value(b)}" for a, b in item.items())
        elif _is_tables(v):
            for item in v:
                out.append(f"\n[[{_key(k)}]]")
                out.extend(f"{_key(a)} = {_value(b)}" for a, b in item.items())
    text = "\n".join(out).lstrip("\n") + "\n"
    while "\n\n\n" in text:
        text = text.replace("\n\n\n", "\n\n")
    return text
