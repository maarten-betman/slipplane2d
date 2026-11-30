"""Smoke tests of the Python module: every function, the shapes of the
arrays, the error types, and the numbers of the examples that the Rust
tests hold."""

import threading
import tomllib
from pathlib import Path

import numpy as np
import pytest

import slipplane_stability as sp

REPO = Path(__file__).resolve().parents[4]
EMBANKMENT = REPO / "examples" / "embankment.toml"


def as_dict(path):
    with open(path, "rb") as fh:
        return tomllib.load(fh)


def test_run_from_a_file():
    res = sp.run(EMBANKMENT)
    assert res.fs == pytest.approx(1.287, abs=1e-3)
    assert (res.name, res.method, res.direction) == ("stage 1", "bishop", "right")
    assert res.slip_plane == {"xc": 9.0, "yc": 5.5, "r": 10.5}
    assert res.reason is None and not res.on_bound
    assert "factor of safety  1.287" in res.summary()
    assert repr(res) == "StageResult('stage 1', bishop, fs=1.287)"


def test_a_dict_gives_the_same_as_the_file():
    a, b = sp.run(EMBANKMENT), sp.run(as_dict(EMBANKMENT))
    assert a.fs == b.fs
    assert sp.run(str(EMBANKMENT)).fs == a.fs
    assert sp.check(EMBANKMENT) == ["stage 1"]


def test_the_state_options_of_a_d_stability_file():
    # the tutorial of D-Stability as a case: state lines with a jump that hold
    # beyond the lines, and a yield stress at a state point (D-Stability: 1.2851)
    case = as_dict(REPO / "validation" / "dstability" / "public" / "Tutorial_v2024_1" / "daily-conditions--bishop-single.toml")
    state = case["state"]
    assert state["extend"] and "value_below" in state["line"][0]
    assert any(p.get("at_point") for p in state["point"])
    assert sp.run(case).fs == pytest.approx(1.2851, abs=1e-3)
    # without `at_point` the yield stress holds in the whole polygon
    for p in state["point"]:
        p.pop("at_point", None)
    assert sp.run(case).fs == pytest.approx(1.270, abs=2e-3)


def test_slices_are_arrays():
    res = sp.run(EMBANKMENT)
    s = res.slices
    n = len(s["soil"])
    assert n > 20 and len(s["model"]) == n
    for key in ("x_left", "x_right", "width", "weight", "sigma_v", "u", "sigma_v_eff", "tau", "alpha_deg", "sigma_y"):
        assert isinstance(s[key], np.ndarray) and s[key].shape == (n,) and s[key].dtype == np.float64
    assert np.allclose(s["x_right"] - s["x_left"], s["width"])
    assert np.allclose(s["sigma_v"] - s["u"], s["sigma_v_eff"])
    # drained fill has no yield stress, the undrained peat and clay have one
    assert np.isnan(s["sigma_y"][[m == "mohr_coulomb" for m in s["model"]]]).all()
    assert np.isfinite(s["sigma_y"][[m == "shansep" for m in s["model"]]]).all()
    # the slip plane: the ends of the slice bases, on the circle
    plane = res.plane
    assert plane.shape == (n + 1, 2) and np.array_equal(plane[:-1, 0], s["x_left"])
    c = res.slip_plane
    assert np.allclose(np.hypot(plane[:, 0] - c["xc"], plane[:, 1] - c["yc"]), c["r"])
    assert res.thrust is None


def test_overview_and_cross_section():
    res = sp.run(EMBANKMENT)
    o = res.overview
    assert o["fs"].shape == o["xc"].shape == (33 * 25 * 15,)
    assert np.nanmin(o["fs"]) == res.fs and np.isnan(o["fs"]).any()
    best = np.nanargmin(o["fs"])
    assert (o["xc"][best], o["yc"][best], o["r"][best]) == (9.0, 5.5, 10.5)
    names = [name for name, _ in res.polygons]
    assert names == ["peat", "clay", "sand", "fill"]
    assert all(points.ndim == 2 and points.shape[1] == 2 for _, points in res.polygons)
    assert res.surface.shape[1] == 2 and res.surface[:, 1].max() == 3.0
    # one circle: no overview
    case = as_dict(EMBANKMENT)
    del case["search"]
    case["circle"] = {"xc": 9.0, "yc": 5.5, "r": 10.5}
    one = sp.run(case)
    assert one.overview is None and one.fs == res.fs


def test_uplift_van():
    res = sp.run(REPO / "examples" / "uplift.toml")
    assert res.method == "uplift_van" and res.fs == pytest.approx(1.064, abs=2e-3)
    p = res.slip_plane
    assert p["tangent"] == pytest.approx(-5.0, abs=0.05) and p["r_left"] == pytest.approx(p["yl"] - p["tangent"])
    assert p["force_left"] > 0 and p["force_right"] > 0
    parts = res.slices["part"]
    assert parts[0] == "left" and parts[-1] == "right" and "middle" in parts
    assert res.overview["fs"].shape == (40 * 81,) and res.on_bound


def test_spencer():
    res = sp.run(REPO / "validation" / "acads" / "3b.toml")
    assert res.method == "spencer" and res.fs == pytest.approx(1.278, abs=2e-3)
    assert res.slip_plane["points"].shape == (4, 2) and res.slip_plane["theta_deg"] == pytest.approx(10.7, abs=0.1)
    assert res.thrust.shape[1] == 2 and len(res.thrust) > 50
    s = res.slices
    assert s["e_left"][0] == 0.0 and abs(s["e_right"][-1]) < 1e-6 * np.abs(s["e_right"]).max()
    assert res.overview is None


def test_stages():
    path = REPO / "examples" / "stages.toml"
    stages = sp.run_stages(path)
    assert [s.name for s in stages] == sp.check(path)
    assert stages[1].name == "lift 1 placed"
    fs = [s.fs for s in stages]
    assert fs[1:] == pytest.approx([1.064, 1.559, 1.000, 1.165, 1.004], abs=2e-3)
    assert len(stages[0].polygons) == 3 and len(stages[5].polygons) == 5
    with pytest.raises(ValueError, match="6 stages; use run_stages"):
        sp.run(path)
    # one stage is a list of one
    assert [s.fs for s in sp.run_stages(EMBANKMENT)] == [sp.run(EMBANKMENT).fs]


def test_a_stage_without_a_slip_plane():
    case = as_dict(EMBANKMENT)
    del case["search"]
    case["circle"] = {"xc": 0.0, "yc": 30.0, "r": 5.0}
    with pytest.raises(RuntimeError, match="does not pass below the surface"):
        sp.run(case)
    # with stages it is reported, not raised
    case["stage"] = [{"name": "a"}, {"name": "b"}]
    a, _ = sp.run_stages(case)
    assert a.fs is None and "does not pass below the surface" in a.reason
    assert repr(a).startswith("StageResult('a', bishop, no result")
    with pytest.raises(RuntimeError, match="stage 'a' has no result"):
        a.slices


def test_errors():
    case = as_dict(EMBANKMENT)
    case["soil"][0]["gamma_unsat"] = -1.0
    with pytest.raises(ValueError, match="gamma_unsat"):
        sp.run(case)
    with pytest.raises(ValueError):
        sp.check(case)
    case = as_dict(EMBANKMENT)
    case["settings"]["speed"] = 3
    with pytest.raises(ValueError, match="speed"):
        sp.run(case)
    with pytest.raises(OSError):
        sp.run(REPO / "examples" / "no_such_case.toml")
    with pytest.raises(ValueError, match="dict or the path"):
        sp.run(42)


def test_coupled():
    folder = REPO / "examples" / "coupled"
    res = sp.coupled(folder / "settlement.toml", folder / "coupling.toml")
    n = len(res)
    assert n == 10 and res.times.shape == res.fs.shape == res.fs_other.shape == res.max_settlement.shape == (n,)
    assert res.circles.shape == (n, 3) and len(res.moments) == n
    assert set(res.moments) <= {"time", "ramp_end", "after_load"}
    lowest = int(np.nanargmin(res.fs))
    assert res.fs[lowest] == pytest.approx(1.165, abs=2e-3) and res.times[lowest] == pytest.approx(140.0, abs=0.5)
    assert np.all(np.diff(res.times) >= 0) and res.xs.ndim == 1
    assert "lowest fs=1.165" in repr(res)
    stage = res.stage(lowest)
    assert stage.fs == res.fs[lowest] and stage.method == "bishop"
    assert tuple(res.circles[lowest]) == tuple(stage.slip_plane[k] for k in ("xc", "yc", "r"))
    assert len(stage.polygons) > 50, "the settled cross-section in pieces"
    with pytest.raises(IndexError):
        res.stage(n)
    # dicts work as well, and a bad coupling is a ValueError
    coupling = as_dict(folder / "coupling.toml")
    coupling["coupling"]["times"] = [140.0]
    short = sp.coupled(as_dict(folder / "settlement.toml"), coupling)
    assert len(short) < n and np.nanmin(short.fs) < 1.3
    coupling["coupling"]["max_spacing"] = -1.0
    with pytest.raises(ValueError, match="spacing"):
        sp.coupled(folder / "settlement.toml", coupling)


def test_coupled_with_another_method_and_a_load():
    folder = REPO / "examples" / "coupled"
    coupling = as_dict(folder / "coupling.toml")
    coupling["coupling"]["times"] = [400.0]
    coupling["settings"]["method"] = "spencer"
    del coupling["search"]
    coupling["spencer_search"] = {
        "point": [
            {"from": [-4.0, 0.0], "to": [4.0, 0.0]},
            {"from": [3.0, -1.0], "to": [3.0, -8.0]},
            {"from": [10.0, -1.0], "to": [10.0, -8.0]},
            {"from": [11.0, 0.0], "to": [25.0, 0.0]},
        ],
        "seed": 1,
        "population": 16,
        "generations": 15,
    }
    coupling["load"] = [{"x_start": -2.0, "x_end": 2.0, "q": 13.0, "consolidation": {"peat": 0.0, "clay": 0.0}}]
    res = sp.coupled(folder / "settlement.toml", coupling)
    assert res.method == "spencer" and np.isnan(res.circles).all()
    last = res.stage(len(res) - 1)
    assert last.method == "spencer" and last.fs == res.fs[-1] and 0.8 < last.fs < 2.0
    assert last.slip_plane["points"].shape == (4, 2) and last.thrust is not None
    coupling["load"][0]["consolidation"] = {"loam": 0.0}
    with pytest.raises(ValueError, match="loam"):
        sp.coupled(folder / "settlement.toml", coupling)


def test_monte_carlo():
    res = sp.monte_carlo(EMBANKMENT)
    assert res.names == ["stage 1"] and res.times is None and not res.search
    assert res.realisations == 2000 and res.values.shape == (1, 2000)
    assert res.fs[0] == pytest.approx(1.287, abs=1e-3)
    assert (res.p5[0], res.p50[0], res.p95[0]) == pytest.approx((1.082, 1.281, 1.522), abs=2e-3)
    assert res.below_one[0] == pytest.approx((res.values[0] < 1.0).mean())
    assert res.mean[0] == pytest.approx(res.values[0].mean())
    assert np.percentile(res.values[0], 50) == pytest.approx(res.p50[0])
    assert repr(res) == "MonteCarloResult(1 stages, 2000 realisations)"
    # a dict, another seed, fewer realisations
    case = as_dict(EMBANKMENT)
    case["monte_carlo"] = {"realisations": 50, "seed": 9}
    small = sp.monte_carlo(case)
    assert small.values.shape == (1, 50) and small.p50[0] == pytest.approx(res.p50[0], rel=0.05)
    for soil in case["soil"]:
        soil.pop("variation", None)
    with pytest.raises(ValueError, match="no soil has a variation"):
        sp.monte_carlo(case)


def test_coupled_monte_carlo():
    folder = REPO / "examples" / "coupled"
    coupling = as_dict(folder / "coupling.toml")
    coupling["coupling"]["times"] = [400.0]
    coupling["monte_carlo"] = {"realisations": 4, "seed": 2}
    res = sp.coupled_monte_carlo(folder / "settlement.toml", coupling)
    n = len(res.names)
    assert n >= 4 and res.times.shape == (n,) and res.values.shape == (n, 4)
    assert res.names[-1] == "t = 400 days" and res.fs.shape == res.p50.shape == (n,)
    assert np.all(res.p5 <= res.p95) and res.clamped >= 0


def test_the_calculation_releases_the_gil():
    # While one thread searches, this one keeps counting.
    done = threading.Event()
    thread = threading.Thread(target=lambda: (sp.run(EMBANKMENT), done.set()))
    count = 0
    thread.start()
    while not done.is_set():
        count += 1
    thread.join()
    assert count > 1000
