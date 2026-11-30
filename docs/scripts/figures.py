"""Figures of the documentation site, and the numbers the pages quote.

    python3 docs/scripts/figures.py            # all figures but the joint Monte Carlo
    python3 docs/scripts/figures.py coupled_mc # one figure by name (this one takes 80 s)

Run from the repository root. Needs the Python package
(`cd crates/py && maturin develop --release`), numpy and matplotlib.
Writes docs/assets/figures/*.png.
"""

import csv
import math
import sys
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from matplotlib.patches import Polygon

import slipplane_stability as sp

ROOT = Path(__file__).resolve().parents[2]
FIG = ROOT / "docs" / "assets" / "figures"
SOIL = ["#d9c9a3", "#b08968", "#9fb4c7", "#e6d5a8", "#c7b299", "#a3b18a", "#d4a373", "#bcb8b1"]
RED, BLUE, GREY = "#c1121f", "#1d4e89", "#555555"


def case(path):
    return str(ROOT / path)


def save(fig, name):
    fig.savefig(FIG / f"{name}.png", dpi=130, bbox_inches="tight")
    plt.close(fig)
    print(f"wrote {name}.png")


def section(ax, res, legend=True):
    """The polygons of a result, one colour per soil."""
    names = []
    for soil, points in res.polygons:
        if soil not in names:
            names.append(soil)
        ax.add_patch(Polygon(points, closed=True, facecolor=SOIL[names.index(soil) % len(SOIL)],
                             edgecolor="white", linewidth=0.5, label=soil))
    surface = np.asarray(res.surface)
    ax.plot(surface[:, 0], surface[:, 1], color="black", linewidth=1.0)
    ax.set_aspect("equal")
    ax.set_xlabel("x [m]")
    ax.set_ylabel("y [m]")
    if legend:
        handles, labels = ax.get_legend_handles_labels()
        seen = dict(zip(labels, handles))
        ax.legend(seen.values(), seen.keys(), loc="upper left", fontsize=8, frameon=False, ncol=2)


def slices(ax, res, **kw):
    s = res.slices
    plane = np.asarray(res.plane)
    ax.plot(plane[:, 0], plane[:, 1], color=RED, linewidth=1.8)
    for x, yb, w in zip(s["x_left"], s["base_left"], s["width"]):
        top = np.interp(x, *np.asarray(res.surface).T)
        ax.plot([x, x], [yb, top], color=RED, linewidth=0.4, **kw)


def theory_slices():
    """The example with its slices and the forces on one slice."""
    res = sp.run(case("examples/embankment.toml"))
    s = res.slices
    fig, ax = plt.subplots(figsize=(10, 4.6))
    section(ax, res)
    slices(ax, res)
    i = int(np.argmin(np.abs(0.5 * (s["x_left"] + s["x_right"]) - 12.0)))
    xl, xr, yl, yr = s["x_left"][i], s["x_right"][i], s["base_left"][i], s["base_right"][i]
    surf = np.asarray(res.surface)
    tl, tr = np.interp(xl, *surf.T), np.interp(xr, *surf.T)
    ax.add_patch(Polygon([(xl, yl), (xr, yr), (xr, tr), (xl, tl)], closed=True, facecolor=RED, alpha=0.35, edgecolor=RED))
    xm, ym, top = 0.5 * (xl + xr), 0.5 * (yl + yr), 0.5 * (tl + tr)
    a = math.radians(s["alpha_deg"][i])
    arrow = dict(arrowstyle="-|>", color="black", linewidth=1.3)
    ax.annotate("", (xm, 0.5 * (ym + top) - 2.0), (xm, 0.5 * (ym + top) + 0.6), arrowprops=arrow)
    ax.text(xm + 0.3, 0.5 * (ym + top) - 0.4, "$W$", fontsize=12)
    n = np.array([-math.sin(a), math.cos(a)])
    t = np.array([math.cos(a), math.sin(a)])
    base = np.array([xm, ym])
    ax.annotate("", base, base - 2.4 * n, arrowprops=arrow)
    ax.text(*(base - 2.9 * n + (0.2, 0)), r"$N = (\sigma'_n + u)\,l$", fontsize=11)
    ax.annotate("", base + 2.2 * t, base, arrowprops=arrow)
    ax.text(*(base + 2.4 * t + (0.3, -0.1)), r"$T = \tau\,l / F$", fontsize=11)
    xc, yc, r = (res.slip_plane[k] for k in ("xc", "yc", "r"))
    ax.plot(xc, yc, "+", color=RED, markersize=10)
    ax.plot([xc, xm], [yc, ym], color=RED, linewidth=0.6, linestyle="--")
    ax.text(xc + 0.3, yc + 0.2, "centre", fontsize=9, color=RED)
    ax.text(0.5 * (xc + xm) + 0.3, 0.5 * (yc + ym), "$R$", fontsize=11, color=RED)
    ax.set_xlim(-8, 32)
    ax.set_ylim(-9, yc + 1.5)
    ax.set_title(f"Slices above the critical circle of the example (Bishop, F = {res.fs:.3f}) and the forces on one slice", fontsize=10)
    save(fig, "theory_slices")
    print(f"  slices: {len(s['width'])}, F = {res.fs:.3f}")


def theory_stresses():
    """Stresses along the slip plane of the uplift example."""
    res = sp.run(case("examples/uplift.toml"))
    s = res.slices
    x = 0.5 * (s["x_left"] + s["x_right"])
    fig, (a1, a2) = plt.subplots(2, 1, figsize=(10, 6.4), sharex=True, gridspec_kw=dict(height_ratios=[1.1, 1]))
    section(a1, res)
    plane = np.asarray(res.plane)
    a1.plot(plane[:, 0], plane[:, 1], color=RED, linewidth=1.8)
    a1.set_xlabel("")
    a1.set_ylim(-9, 9)
    a1.set_xlim(-12, 35)
    a1.set_title(f"Uplift example: stresses at the slice bases along the critical slip plane (F = {res.fs:.3f})", fontsize=10)
    a2.plot(x, s["sigma_v"], color="black", label=r"total vertical stress $\sigma_v$")
    a2.plot(x, s["u"], color=BLUE, label="pore pressure $u$")
    a2.plot(x, s["sigma_v_eff"], color=RED, label=r"effective vertical stress $\sigma'_v$")
    a2.fill_between(x, 0, s["tau"], color="#f4a261", alpha=0.6, label=r"shear strength $\tau$")
    a2.axhline(0, color=GREY, linewidth=0.5)
    a2.set_xlabel("x [m]")
    a2.set_ylabel("stress [kPa]")
    a2.legend(fontsize=8, frameon=False, ncol=2)
    a2.set_xlim(a1.get_xlim())
    save(fig, "theory_stresses")
    low = float(np.min(s["sigma_v_eff"]))
    print(f"  lowest effective vertical stress at a slice base: {low:.1f} kPa")


def theory_strength():
    """SHANSEP and the yield stress, from the formulas of the strength page."""
    S, m = 0.25, 0.8
    sv = np.linspace(1.0, 150.0, 300)
    fig, (a1, a2) = plt.subplots(1, 2, figsize=(10, 3.8))
    for pop, col in [(0, "black"), (20, BLUE), (50, RED)]:
        a1.plot(sv, S * sv * ((sv + pop) / sv) ** m, color=col, label=f"POP = {pop} kPa")
    for ocr, ls in [(2.0, "--")]:
        a1.plot(sv, S * sv * ocr ** m, color=GREY, linestyle=ls, label="OCR = 2")
    a1.set_xlabel(r"effective vertical stress $\sigma'_v$ [kPa]")
    a1.set_ylabel("$s_u$ [kPa]")
    a1.set_title(f"SHANSEP, S = {S}, m = {m}", fontsize=10)
    a1.legend(fontsize=8, frameon=False)
    sy = 80.0
    for mm, col in [(1.0, RED), (0.8, BLUE), (0.5, "black")]:
        su = np.where(sv < sy, S * sv * (sy / sv) ** mm, S * sv)
        a2.plot(sv, su, color=col, label=f"m = {mm}")
    a2.axvline(sy, color=GREY, linewidth=0.6, linestyle=":")
    a2.text(sy + 2, 3, "yield stress 80 kPa", fontsize=8, color=GREY)
    a2.set_xlabel(r"effective vertical stress $\sigma'_v$ [kPa]")
    a2.set_ylabel("$s_u$ [kPa]")
    a2.set_title("Unloading from a yield stress of 80 kPa and loading past it", fontsize=10)
    a2.legend(fontsize=8, frameon=False)
    save(fig, "theory_strength")


def bishop_overview():
    """Lowest factor of safety per centre of the grid of the example."""
    res = sp.run(case("examples/embankment.toml"))
    o = res.overview
    xs, ys = np.unique(o["xc"]), np.unique(o["yc"])
    grid = np.full((len(ys), len(xs)), np.nan)
    for xc, yc, fs in zip(o["xc"], o["yc"], o["fs"]):
        if math.isfinite(fs):
            i, j = np.searchsorted(ys, yc), np.searchsorted(xs, xc)
            grid[i, j] = fs if math.isnan(grid[i, j]) else min(grid[i, j], fs)
    fig, ax = plt.subplots(figsize=(10, 6))
    section(ax, res, legend=False)
    levels = [1.3, 1.35, 1.4, 1.5, 1.7, 2.0]
    cf = ax.contourf(xs, ys, np.clip(grid, None, 2.2), levels=np.linspace(res.fs, 2.2, 40), cmap="viridis_r")
    cs = ax.contour(xs, ys, grid, levels=levels, colors="white", linewidths=0.6)
    ax.clabel(cs, fontsize=7, fmt="%.2f")
    plane = np.asarray(res.plane)
    ax.plot(plane[:, 0], plane[:, 1], color=RED, linewidth=1.8)
    c = res.slip_plane
    ax.plot(c["xc"], c["yc"], "o", color=RED, markersize=6)
    ax.annotate(f"F = {res.fs:.3f}", (c["xc"], c["yc"]), (c["xc"] + 9.0, c["yc"] - 3.0), color=RED, fontsize=10,
                arrowprops=dict(arrowstyle="-", color=RED, linewidth=0.6))
    fig.colorbar(cf, ax=ax, shrink=0.6, label="lowest factor of safety of a centre", ticks=[1.3, 1.5, 1.75, 2.0, 2.2])
    ax.set_title(f"Safety overview of the example: {len(o['fs'])} circles on {len(xs)} x {len(ys)} centres", fontsize=10)
    ax.set_xlim(-15, 30)
    ax.set_ylim(-9, ys[-1] + 0.5)
    save(fig, "bishop_overview")
    print(f"  circles: {len(o['fs'])}, with a result: {int(np.isfinite(o['fs']).sum())}, centres {len(xs)} x {len(ys)}")


def spencer_forces():
    """Interslice force and thrust line of Fredlund and Krahn, case 1."""
    res = sp.run(case("validation/fredlund-krahn/case1.toml"))
    s = res.slices
    fig, (a1, a2) = plt.subplots(2, 1, figsize=(10, 6.4), sharex=True, gridspec_kw=dict(height_ratios=[1.2, 1]))
    section(a1, res, legend=False)
    slices(a1, res)
    thrust = np.asarray(res.thrust)
    surf, plane = np.asarray(res.surface), np.asarray(res.plane)
    inside = (thrust[:, 1] <= np.interp(thrust[:, 0], *surf.T)) & (thrust[:, 1] >= np.interp(thrust[:, 0], *plane.T))
    thrust = np.where(inside[:, None], thrust, np.nan)        # where the interslice force passes zero the line runs away
    a1.plot(thrust[:, 0], thrust[:, 1], color=BLUE, linewidth=1.6, label="thrust line")
    a1.plot([], [], color=RED, label="slip plane and slices")
    a1.legend(fontsize=8, frameon=False, loc="lower left")
    a1.set_ylabel("y [ft]")
    a1.set_xlabel("")
    a1.set_xlim(40, 165)
    a1.set_ylim(5, 68)
    a1.set_title(f"Fredlund and Krahn (1977), case 1, Spencer: F = {res.fs:.3f}, "
                 f"interslice forces at {res.slip_plane['theta_deg']:.1f} degrees", fontsize=10)
    x = np.append(s["x_left"], s["x_right"][-1])
    e = np.append(s["e_left"], s["e_right"][-1])
    a2.plot(x, e, color=BLUE)
    a2.fill_between(x, 0, e, color=BLUE, alpha=0.15)
    a2.axhline(0, color=GREY, linewidth=0.5)
    a2.set_xlabel("x [ft]")
    a2.set_ylabel("horizontal interslice force [lb/ft]")
    a2.set_xlim(40, 165)
    save(fig, "spencer_forces")
    print(f"  theta = {res.slip_plane['theta_deg']:.2f} degrees")


def uplift_scheme():
    """The slip plane of Uplift-Van with its parts, bars and forces, on the example."""
    res = sp.run(case("examples/uplift.toml"))
    p = res.slip_plane
    fig, ax = plt.subplots(figsize=(10, 6.2))
    section(ax, res)
    plane = np.asarray(res.plane)
    ax.plot(plane[:, 0], plane[:, 1], color=RED, linewidth=2.0)
    surf = np.asarray(res.surface)
    for side, name in (("l", "left"), ("r", "right")):
        xc, yc = p[f"x{side}"], p[f"y{side}"]
        top = np.interp(xc, *surf.T)
        ax.plot(xc, yc, "o", color=RED, markersize=5)
        ax.plot([xc, xc], [yc, top], color=RED, linewidth=0.6, linestyle="--")
        ax.plot([xc, xc], [top, p["tangent"]], color="black", linewidth=1.6)
        ax.text(xc + 0.25, yc + 0.3, f"{name} centre", fontsize=9, color=RED)
        arm = p["tangent"] + p[f"arm_{name}"]
        d = 1 if side == "l" else -1
        ax.annotate("", (xc, arm), (xc - 2.6 * d, arm), arrowprops=dict(arrowstyle="-|>", color="black", linewidth=1.3))
        ax.text(xc - 2.7 * d, arm + 0.25, f"$I_{side}$ = {p[f'force_{name}']:.0f} kN/m", fontsize=9,
                ha="right" if side == "l" else "left")
    ax.axhline(p["tangent"], color=GREY, linewidth=0.6, linestyle=":")
    ax.text(-11.5, p["tangent"] - 0.9, "tangent line", fontsize=9, color=GREY)
    xm = 0.5 * (p["xl"] + p["xr"])
    ax.text(p["xl"] - 4.5, -1.3, "passive part", fontsize=10, ha="center")
    ax.text(xm, -1.3, "middle", fontsize=10, ha="center")
    ax.text(p["xr"] + 6.5, 1.0, "active part", fontsize=10, ha="center")
    ax.text(p["xl"] + 0.2, -2.6, "bar", fontsize=9)
    ax.text(p["xr"] + 0.2, -2.6, "bar", fontsize=9)
    ax.set_xlim(-12, 32)
    ax.set_ylim(-8, p["yr"] + 1.5)
    ax.set_title(f"Uplift-Van on the uplift example: two circles on one tangent line (F = {res.fs:.3f})", fontsize=10)
    save(fig, "uplift_scheme")
    print(f"  horizontal part {p['xr'] - p['xl']:.1f} m")


def loads_spread():
    """Spread of a uniform load and of a line load with depth: the formulas of the loads page."""
    delta = math.radians(30.0)
    fig, (a1, a2) = plt.subplots(1, 2, figsize=(10, 3.8), sharey=True)
    x0, x1, q = -2.0, 2.0, 20.0
    a1.fill_between([x0, x1], [0, 0], [0.5, 0.5], color=RED, alpha=0.5)
    a1.text(0, 0.65, f"q = {q:.0f} kPa", ha="center", fontsize=9)
    for y, col in [(-1.0, BLUE), (-3.0, "black"), (-5.0, GREY)]:
        lo, hi = x0 + y * math.tan(delta), x1 - y * math.tan(delta)
        s = q * (x1 - x0) / (hi - lo)
        a1.plot([lo, hi], [y, y], color=col, linewidth=2)
        a1.text(hi + 0.2, y, f"{s:.1f} kPa", va="center", fontsize=8, color=col)
    for x, d in [(x0, -1), (x1, 1)]:
        a1.plot([x, x + d * 6 * math.tan(delta)], [0, -6], color=GREY, linewidth=0.6, linestyle="--")
    a1.axhline(0, color="black", linewidth=1)
    a1.set_title("Uniform load, spread angle 30 degrees", fontsize=10)
    a1.set_xlabel("x [m]")
    a1.set_ylabel("y [m]")
    a1.set_xlim(-8, 9)
    f = 50.0
    a2.annotate("", (0, 0), (0, 1.0), arrowprops=dict(arrowstyle="-|>", color=RED, linewidth=2))
    a2.text(0.3, 0.65, f"F = {f:.0f} kN/m", fontsize=9)
    for y, col in [(-1.0, BLUE), (-3.0, "black"), (-5.0, GREY)]:
        w = max(2 * -y * math.tan(delta), 0.01)
        a2.plot([-w / 2, w / 2], [y, y], color=col, linewidth=2)
        a2.text(w / 2 + 0.2, y, f"{f / w:.1f} kPa", va="center", fontsize=8, color=col)
    for d in (-1, 1):
        a2.plot([0, d * 6 * math.tan(delta)], [0, -6], color=GREY, linewidth=0.6, linestyle="--")
    a2.axhline(0, color="black", linewidth=1)
    a2.set_title("Line load, spread angle 30 degrees", fontsize=10)
    a2.set_xlabel("x [m]")
    a2.set_ylim(-6, 1.2)
    a2.set_xlim(-8, 9)
    save(fig, "loads_spread")


def stages_fs():
    """Factor of safety through the stages of the staged example."""
    res = sp.run_stages(case("examples/stages.toml"))[1:]
    names = [r.name for r in res]
    fs = [r.fs for r in res]
    fig, ax = plt.subplots(figsize=(8, 3.6))
    cols = [RED if f < 1.1 else BLUE for f in fs]
    ax.bar(range(len(fs)), fs, color=cols, width=0.6)
    for i, f in enumerate(fs):
        ax.text(i, f + 0.02, f"{f:.3f}", ha="center", fontsize=9)
    ax.axhline(1.0, color="black", linewidth=0.8, linestyle="--")
    ax.set_xticks(range(len(fs)))
    ax.set_xticklabels([n.replace(" ", "\n", 2).replace("\n", " ", 1) for n in names], fontsize=8)
    ax.set_ylabel("factor of safety")
    ax.set_ylim(0, 1.8)
    ax.set_title("Staged example: lowest just after a lift, higher once it has consolidated", fontsize=10)
    save(fig, "stages_fs")
    print("  " + ", ".join(f"{n}: {f:.3f}" for n, f in zip(names, fs)))


def montecarlo_hist():
    """Distribution of the factor of safety of the example."""
    mc = sp.monte_carlo(case("examples/embankment.toml"))
    v = mc.values[0]
    v = v[np.isfinite(v)]
    fig, ax = plt.subplots(figsize=(8, 3.8))
    ax.hist(v, bins=50, color=BLUE, alpha=0.75)
    for q, lab in [(mc.p5[0], "P5"), (mc.p50[0], "P50"), (mc.p95[0], "P95")]:
        ax.axvline(q, color=RED, linewidth=1.2)
        ax.text(q, ax.get_ylim()[1] * 0.93, f" {lab} {q:.3f}", color=RED, fontsize=9)
    ax.axvline(1.0, color="black", linewidth=1, linestyle="--")
    ax.axvline(mc.fs[0], color="black", linewidth=1)
    ax.text(mc.fs[0], ax.get_ylim()[1] * 0.8, f" case {mc.fs[0]:.3f}", fontsize=9)
    ax.set_xlabel("factor of safety")
    ax.set_ylabel("realisations")
    ax.set_title(f"Monte Carlo of the example: {mc.realisations} realisations on the critical circle of the case", fontsize=10)
    save(fig, "montecarlo_hist")
    print(f"  P5 {mc.p5[0]:.3f}, P50 {mc.p50[0]:.3f}, P95 {mc.p95[0]:.3f}, mean {mc.mean[0]:.3f}, below 1: {mc.below_one[0]:.4f}")


def coupled_mc():
    """Band of the factor of safety against time of the joint Monte Carlo of the coupled example (80 s)."""
    mc = sp.coupled_monte_carlo(case("examples/coupled/settlement.toml"), case("examples/coupled/coupling.toml"))
    t = np.asarray(mc.times)
    fig, ax = plt.subplots(figsize=(9, 4))
    ax.fill_between(t, mc.p5, mc.p95, color=BLUE, alpha=0.25, label="P5 to P95")
    ax.plot(t, mc.p50, color=BLUE, label="P50")
    ax.plot(t, mc.fs, color="black", linewidth=1, linestyle="--", label="values of the case")
    ax.axhline(1.0, color=RED, linewidth=0.8)
    ax.set_xscale("symlog", linthresh=10)
    ax.set_xlabel("time [day]")
    ax.set_ylabel("factor of safety")
    ax.legend(fontsize=8, frameon=False)
    ax.set_title(f"Coupled example, joint Monte Carlo: {mc.realisations} realisations drive both models", fontsize=10)
    save(fig, "coupled_mc")
    i = int(np.argmin(mc.p50))
    print(f"  lowest P50 {mc.p50[i]:.3f} at day {t[i]:g}: P5 {mc.p5[i]:.3f}, P95 {mc.p95[i]:.3f}, below 1: {mc.below_one[i]:.3f}")


def validation_overview():
    """Every benchmark with a published value: ours against the reference."""
    def fs(path):
        return sp.run(case(path)).fs

    muar = sp.run_stages(case("validation/muar/at-failure.toml")) if False else None
    rows = [
        ("ACADS 1(a), Bishop", 0.987, fs("validation/acads/1a.toml"), "o", BLUE),
        ("ACADS 1(c), Bishop", 1.405, fs("validation/acads/1c.toml"), "o", BLUE),
        ("ACADS 3(a), Spencer", 1.246, fs("validation/acads/3a.toml"), "s", BLUE),
        ("ACADS 3(b), Spencer", 1.277, fs("validation/acads/3b.toml"), "s", BLUE),
        ("Fredlund-Krahn 1, Spencer", 2.073, fs("validation/fredlund-krahn/case1.toml"), "s", BLUE),
        ("James Bay, Bishop", 1.45, fs("validation/james-bay/circular.toml"), "o", BLUE),
        ("James Bay, Spencer", 1.17, fs("validation/james-bay/noncircular.toml"), "s", BLUE),
        ("Muar at failure, Bishop", 1.11, fs("validation/muar/at-failure.toml"), "o", "#2a9d8f"),
    ]
    with open(ROOT / "validation/dstability/public/comparison.csv", newline="") as fh:
        for r in csv.DictReader(fh):
            if r["fos_plane"] and r["file"].startswith("Tutorial"):
                rows.append((f"D-Stability tutorial, {r['calculation']}", float(r["fos_dstability"]), float(r["fos_plane"]),
                             "s" if "Spencer" in r["kind"] else "o", RED))
    fig, ax = plt.subplots(figsize=(9, 4.8))
    for i, (name, ref, ours, marker, col) in enumerate(rows):
        ax.plot(100 * (ours / ref - 1), i, marker, color=col, markersize=8)
        ax.text(3.2, i, f"{ours:.3f} against {ref:g}", va="center", fontsize=8)
    ax.axvline(0, color="black", linewidth=0.8)
    ax.axvspan(-1, 1, color=GREY, alpha=0.12)
    ax.set_yticks(range(len(rows)))
    ax.set_yticklabels([r[0] for r in rows], fontsize=8)
    ax.invert_yaxis()
    ax.set_xlim(-5, 6.5)
    ax.set_xlabel("difference from the reference [%]   (grey band: 1 %)")
    for lab, col in [("published benchmark", BLUE), ("D-Stability, on its slip plane", RED), ("field failure", "#2a9d8f")]:
        ax.plot([], [], "o", color=col, label=lab)
    ax.legend(fontsize=8, frameon=False, loc="lower left")
    ax.set_title("Factor of safety against its reference (circles: Bishop, squares: Spencer)", fontsize=10)
    save(fig, "validation_overview")
    for name, ref, ours, *_ in rows:
        print(f"  {name}: {ours:.4f} against {ref:g} ({100 * (ours / ref - 1):+.2f} %)")


FIGURES = [theory_slices, theory_stresses, theory_strength, bishop_overview, spencer_forces, uplift_scheme,
           loads_spread, stages_fs, montecarlo_hist, validation_overview]
SLOW = [coupled_mc]

if __name__ == "__main__":
    wanted = sys.argv[1:]
    for f in FIGURES + SLOW:
        if f.__name__ in wanted or (not wanted and f in FIGURES):
            f()
