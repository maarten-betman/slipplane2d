"""Writes settlement.toml: a marine reclamation on soft clay, seabed at -7 m CD.

Run from the repository root:

    python3 examples/marine-reclamation/make_case.py

Needs numpy and the Python package of isotache1d (`isotache_settlement`).
The fill is placed to levels, not to thicknesses, so the thickness of
every stage depends on the settlement, and the settlement on the
thickness. The script runs the settlement model a few times until the two
fit, and then writes the case. Soil parameters are illustrative, not site
data.

The design has two targets: +3 m CD at the end of the life of 50 years,
and at most 0.30 m of settlement in those 50 years. The level of the
surcharge, the spacing of the drains and the waiting period decide the
second; scan.py shows how.

Fill placed in water is a load of its submerged weight, without `fill`;
fill placed above water is a load with `fill`. A stage that crosses the
water level is split in two loads, the part in water first.
"""
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent

SEABED, WATER = -7.0, 0.0                  # m CD
G_UNSAT, G_SAT, GW = 18.0, 20.0, 9.81
X_LEFT, X_RIGHT = -120.0, 150.0            # ends of the model; x = 0 is the final crest
BOTTOM = -19.0                             # base of the clay

# construction: slopes of 1:SLOPE; the +1 m platform reaches past the final toe
SLOPE = 8.0
PLATFORM, X_PLATFORM = 1.0, 34.0           # level and crest of the platform the drains are installed from
SURCHARGE, X_SURCHARGE = 4.5, 4.0         # level and crest of the last lift
SPRAY_TOP, LAYER, INTERVAL = -1.5, 0.5, 3.0  # sprayed in layers of 0.5 m, one every 3 days, until -1.5 m CD
# final: +3 m CD with a slope of 1:3 from x = 0
FINAL, FINAL_SLOPE = 3.0, 3.0
X_TOE = (FINAL - SEABED) * FINAL_SLOPE     # 30 m: the final toe, and the end of the drains

# schedule [day], counted from the end of the stage before
WAIT_SPRAY = 14.0                          # after the last sprayed layer
PLACE_PLATFORM = 20.0
WAIT_DRAINS = 7.0                          # drains one week after the platform
WAIT_LIFT = 21.0                           # the lift starts three weeks after the drains
PLACE_LIFT = 90.0
WAIT_TRIM = 300.0                          # waiting period with the surcharge
PLACE_TRIM = 20.0
LIFE = 50 * 365.0                          # after trimming: the level of +3 m CD holds at the end of it
RESIDUAL = 0.30                            # most settlement allowed in that period [m]
SPACING = 1.0                              # of the drains [m], triangular

X = np.unique(np.concatenate([np.arange(X_LEFT, X_RIGHT + 0.1, 2.5), [X_TOE, X_PLATFORM, X_SURCHARGE]]))
X_REF = -60.0                              # where the level of the sprayed fill is read


def outer(x):
    """The outer slope of the construction stages [m CD]."""
    return PLATFORM - (x - X_PLATFORM) / SLOPE


def level_spray(x):
    return np.minimum(SPRAY_TOP, outer(x))


def level_platform(x):
    return np.minimum(PLATFORM, outer(x))


def level_surcharge(x):
    return np.maximum(level_platform(x), np.minimum(SURCHARGE, SURCHARGE - (x - X_SURCHARGE) / SLOPE))


def level_final(x):
    return np.where(x > X_TOE, SEABED, np.minimum(FINAL, FINAL - x / FINAL_SLOPE))


def thickness(level, settlement):
    """Fill needed to reach a level on a seabed that has settled; none where the level is the seabed."""
    return np.where(level > SEABED + 1e-9, level - SEABED + settlement, 0.0)


def schedule(n_layers):
    t = {"spray_end": (n_layers - 1) * INTERVAL + 1.0}
    t["platform"] = t["spray_end"] + WAIT_SPRAY
    t["platform_end"] = t["platform"] + PLACE_PLATFORM
    t["drains"] = t["platform_end"] + WAIT_DRAINS
    t["lift"] = t["drains"] + WAIT_LIFT
    t["lift_end"] = t["lift"] + PLACE_LIFT
    t["trim"] = t["lift_end"] + WAIT_TRIM
    t["trim_end"] = t["trim"] + PLACE_TRIM
    t["life"] = t["trim_end"] + LIFE
    return t


def stages(n_layers, settlement):
    """(name, start, end, thickness of fill in place at the end) of every stage.

    `settlement[moment]` is the settlement of the seabed at the points X
    in the run before, at the moments of NO_SETTLEMENT.
    """
    t = schedule(n_layers)
    cap = outer(X) - SEABED
    out = []
    for k in range(1, n_layers + 1):
        start = (k - 1) * INTERVAL
        out.append((f"sprayed layer {k}", start, start + 1.0, np.clip(np.minimum(k * LAYER, cap), 0.0, None)))
    sprayed = out[-1][3]
    platform = np.maximum(sprayed, thickness(level_platform(X), settlement["platform_end"]))
    out.append(("fill to +1 m CD", t["platform"], t["platform_end"], platform))
    lifted = level_surcharge(X) > level_platform(X) + 1e-9
    lift = np.where(lifted, np.maximum(platform, thickness(level_surcharge(X), settlement["trim"])), platform)
    out.append((f"surcharge to {SURCHARGE:+g} m CD", t["lift"], t["lift_end"], lift))
    final = np.minimum(lift, thickness(level_final(X), settlement["life"]))
    out.append(("trimmed to 1:3 and +3 m CD", t["trim"], t["trim_end"], final))
    return out, t


def wet(thick):
    """Load of the part of the fill placed in water [kPa]. Rounded, so that what is trimmed is exactly what was placed."""
    return np.round((G_SAT - GW) * np.minimum(thick, WATER - SEABED), 3)


def dry(thick):
    """Load of the part of the fill placed above water [kPa]."""
    return np.round(G_UNSAT * np.maximum(thick - (WATER - SEABED), 0.0), 3)


def loads(stage_list):
    """The loads of the case: per stage the change of the part in water and of the part above it."""
    out, before = [], np.zeros_like(X)
    for name, start, end, thick in stage_list:
        parts = [(wet(thick) - wet(before), False), (dry(thick) - dry(before), True)]
        if thick.sum() < before.sum():
            parts.reverse()                         # trimming: the fill above water goes first
        parts = [(q, fill) for q, fill in parts if np.abs(q).max() > 1e-6]
        total = sum(np.abs(q).sum() for q, _ in parts)
        t0 = start
        for q, fill in parts:
            t1 = t0 + (end - start) * np.abs(q).sum() / total
            keep = np.flatnonzero(np.abs(q) > 1e-9)
            i0, i1 = max(keep[0] - 1, 0), min(keep[-1] + 1, X.size - 1)
            points = [[float(a), round(float(b), 3)] for a, b in zip(X[i0:i1 + 1], q[i0:i1 + 1])]
            if i0 == 0:
                points.insert(0, [X_LEFT - 300.0, points[0][1]])   # the reclamation goes on to the left of the model
            load = {"name": name + (", above water" if fill else ", in water"), "time": round(t0, 3), "t_end": round(t1, 3), "points": points}
            if fill:
                load["fill"] = {"gamma_unsat": G_UNSAT, "gamma_sat": G_SAT}
            out.append(load)
            t0 = t1
        before = thick
    return out


def case(n_layers, settlement, drains_to=X_TOE):
    stage_list, t = stages(n_layers, settlement)
    times = sorted({t["spray_end"], t["platform"], t["drains"], t["lift"], t["trim"] - 1.0, t["trim_end"] + 1.0,
                    t["trim_end"] + 180.0, t["trim_end"] + 365.0, t["trim_end"] + 5 * 365.0, t["life"]})
    return {
        "surface": [[X_LEFT, SEABED], [X_RIGHT, SEABED]],
        "phreatic_level": WATER,
        "settings": {"strain": "natural", "bottom": "drained", "dz": 0.2, "submergence": True, "yield_stress": "max-stress"},
        "soil": [
            {"name": "upper marine clay", "gamma_unsat": 14.5, "gamma_sat": 14.5, "a": 0.020, "b": 0.180, "c": 0.008,
             "kv": 8.64e-5, "kh": 1.728e-4, "ck": 0.5, "pop": 5.0, "shansep": {"s": 0.25, "m": 0.8}},
            {"name": "lower marine clay", "gamma_unsat": 16.0, "gamma_sat": 16.0, "a": 0.012, "b": 0.120, "c": 0.005,
             "kv": 4.32e-5, "kh": 8.64e-5, "ck": 0.5, "pop": 15.0, "shansep": {"s": 0.25, "m": 0.8}},
        ],
        "layer": [
            {"soil": "upper marine clay", "base": [[X_LEFT, -11.0], [X_RIGHT, -11.0]]},
            {"soil": "lower marine clay", "base": [[X_LEFT, BOTTOM], [X_RIGHT, BOTTOM]]},
        ],
        "drains": {"x_min": X_LEFT, "x_max": drains_to, "spacing": SPACING, "pattern": "triangular", "dw": 0.066, "ds": 0.132,
                   "kh_ks": 2.0, "length": SEABED - BOTTOM, "t_install": t["drains"]},
        "load": loads(stage_list),
        "output": {"xs": [float(v) for v in X], "times": times},
    }, stage_list, t


MOMENTS = ("spray_end", "platform_end", "trim", "trim_end", "life")


def solve(drains_to=X_TOE, log=print):
    """The case whose fill thicknesses fit its own settlement, with its stages and its schedule."""
    import isotache_settlement as iso

    n_layers = int(np.ceil((SPRAY_TOP - SEABED) / LAYER))
    settlement = {m: np.zeros_like(X) for m in MOMENTS}
    for it in range(15):
        c, stage_list, t = case(n_layers, settlement, drains_to)
        res = iso.run(strip(c))
        series = [res.timeseries(ix) for ix in range(X.size)]
        new = {m: np.array([np.interp(t[m], s["t"], s["settlement"]) for s in series]) for m in MOMENTS}
        change = max(np.abs(new[m] - settlement[m]).max() for m in ("platform_end", "trim", "life"))
        top = SEABED + n_layers * LAYER - np.interp(X_REF, X, new["spray_end"])
        log(f"run {it + 1}: {n_layers} sprayed layers, top at x = {X_REF:g} m is {top:.2f} m CD at day {t['spray_end']:g}; "
            f"largest change of settlement {change:.3f} m")
        settlement = new
        if top < SPRAY_TOP:
            n_layers += 1
        elif change < 0.002:
            break
    # settlement of the platform (x <= 0) between the end of trimming and the end of the life
    t["residual"] = float((settlement["life"] - settlement["trim_end"])[X <= 0.0].max())
    return c, stage_list, t


def strip(c):
    """The case without the names of the loads, which the case file has as comments."""
    return dict(c, load=[{k: v for k, v in load.items() if k != "name"} for load in c["load"]])


def toml(c, t):
    """The case as a case file of isotache1d."""
    def table(d):
        return "{ " + ", ".join(f"{k} = {table(v) if isinstance(v, dict) else fmt(v)}" for k, v in d.items()) + " }"

    def fmt(v):
        if isinstance(v, bool):
            return "true" if v else "false"
        if isinstance(v, str):
            return f'"{v}"'
        if isinstance(v, list):
            return "[" + ", ".join(fmt(a) for a in v) + "]"
        return repr(float(v))

    out = f"""# Settlement case of the marine reclamation example, in the format of
# isotache1d. Written by make_case.py; change that script, not this file.
# Seabed at {SEABED:g} m CD, water at {WATER:g} m CD, x = 0 at the final crest.
# Fill placed in water is a load of its submerged weight ({G_SAT - GW:.2f} kN/m3)
# without `fill`; fill placed above water is a load with `fill`. The
# thicknesses make up for the settlement. Run it together with coupling.toml:
#
#   slipplane coupled examples/marine-reclamation/settlement.toml examples/marine-reclamation/coupling.toml
#
# Soil parameters are illustrative, not site data.

surface = {fmt(c["surface"])}
phreatic_level = {fmt(c["phreatic_level"])}

[settings]
"""
    out += "".join(f"{k} = {fmt(v)}\n" for k, v in c["settings"].items())
    for soil in c["soil"]:
        out += "\n[[soil]]\n" + "".join(f"{k} = {table(v) if isinstance(v, dict) else fmt(v)}\n" for k, v in soil.items())
    for layer in c["layer"]:
        out += "\n[[layer]]\n" + "".join(f"{k} = {fmt(v)}\n" for k, v in layer.items())
    out += f"\n# installed from the platform at +1 m CD at day {t['drains']:g}, up to the toe of the final slope\n[drains]\n"
    out += "".join(f"{k} = {fmt(v)}\n" for k, v in c["drains"].items())
    for load in c["load"]:
        out += f"\n# {load['name']}\n[[load]]\n"
        out += "".join(f"{k} = {table(v) if isinstance(v, dict) else fmt(v)}\n" for k, v in load.items() if k != "name")
    out += "\n[output]\n" + "".join(f"{k} = {fmt(v)}\n" for k, v in c["output"].items())
    return out


if __name__ == "__main__":
    c, _, t = solve()
    (HERE / "settlement.toml").write_text(toml(c, t))
    print("schedule [day]:", ", ".join(f"{k} {v:g}" for k, v in t.items() if k != "residual"))
    print(f"settlement of the platform in the {LIFE / 365:g} years after trimming: {t['residual']:.3f} m (at most {RESIDUAL:g} m)")
