"""Staged construction of an embankment: settlement, strength gain and stability.

Run from the repository root:

    python3 examples/staged-construction/run.py

Needs the Python packages of both models (`slipplane_stability` of this
repository and `isotache_settlement` of isotache1d), numpy and matplotlib.
It runs settlement.toml with coupling.toml as they are (the staged
schedule), and once more with the three lifts placed one after the other
without waiting; the working platform and the drains are the same in both. It writes three figures to docs/assets/figures/ and
prints the numbers of docs/examples/staged-construction.md.
"""

import copy
import tomllib
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from matplotlib.patches import Polygon

import isotache_settlement as iso
import slipplane_stability as sp

HERE = Path(__file__).resolve().parent
FIG = HERE.parents[1] / "docs" / "assets" / "figures"
RED, BLUE, GREY = "#c1121f", "#1d4e89", "#555555"
SOIL = {"fill": "#e6d5a8", "peat": "#b08968", "clay": "#9fb4c7"}
GAMMA_FILL = 18.0
FAST = [(0.0, 10.0), (40.0, 70.0), (70.0, 100.0), (100.0, 130.0)]   # the platform, then the lifts without waiting
PROFILE_TIMES = [1.0, 189.0, 339.0, 10000.0]          # day 1 stands for the start
PROFILE_XS = [0.0, 12.0, 17.0]                        # centre, under the slope, near the toe


def load(name):
    with open(HERE / name, "rb") as fh:
        return tomllib.load(fh)


def fill_height(case, t):
    """Height of fill placed at the centre at time t, from the loads of the case."""
    h = np.zeros_like(t)
    for ld in case["load"]:
        q = max(p[1] for p in ld["points"])
        h += q / GAMMA_FILL * np.clip((t - ld["time"]) / (ld["t_end"] - ld["time"]), 0.0, 1.0)
    return h


def variant(settlement, coupling, times):
    """The coupled run and the settlement run of one schedule."""
    case = copy.deepcopy(settlement)
    case["output"]["times"] = times
    coupled = sp.coupled(case, coupling)
    case["output"]["times"] = PROFILE_TIMES
    case["output"]["xs"] = PROFILE_XS
    return case, coupled, iso.run(case)


def time_figure(runs, settlement_drains):
    fig, axes = plt.subplots(4, 1, figsize=(9, 10), sharex=True)
    t = np.linspace(0.0, 600.0, 601)
    for (label, col), (case, coupled, section) in runs.items():
        axes[0].plot(t, fill_height(case, t), color=col, label=label)
        series = section.timeseries(0)
        axes[1].plot(series["t"], series["settlement"], color=col)
        axes[2].plot(series["t"], series["u_max"], color=col)
        axes[3].plot(coupled.times, coupled.fs, color=col, marker="o", markersize=3)
    axes[0].set_ylabel("fill placed at the centre [m]")
    axes[0].legend(frameon=False, fontsize=9)
    axes[1].set_ylabel("settlement at the centre [m]")
    axes[1].invert_yaxis()
    axes[2].set_ylabel("largest excess pore pressure\nat the centre [kPa]")
    axes[3].set_ylabel("factor of safety")
    axes[3].axhline(1.0, color="black", linewidth=0.8, linestyle="--")
    axes[3].set_ylim(0.8, 2.0)
    axes[3].set_xlabel("time [day]")
    axes[3].set_xlim(0, 600)
    for ax in axes:
        ax.grid(alpha=0.25)
    for ax in axes:
        ax.axvline(settlement_drains, color=GREY, linewidth=0.8, linestyle=":")
    axes[0].text(settlement_drains + 4, 4.4, "drains installed", fontsize=8, color=GREY)
    fig.suptitle("Embankment of 5 m, a platform and three lifts: with waiting periods and without", fontsize=11)
    fig.tight_layout()
    fig.savefig(FIG / "staged_construction.png", dpi=130)
    plt.close(fig)


def strength_figure(section):
    fig, axes = plt.subplots(1, 3, figsize=(10, 5), sharey=True)
    cols = [GREY, BLUE, "#2a9d8f", RED]
    names = ["centre", "under the slope", "near the toe"]
    for ix, (ax, x, name) in enumerate(zip(axes, PROFILE_XS, names)):
        for it, (time, col) in enumerate(zip(PROFILE_TIMES, cols)):
            p = section.profile(ix, it)
            label = "start" if it == 0 else f"day {time:g}"
            ax.plot(p["su"], -p["z0"], color=col, label=label)
        ax.axhline(-3.0, color="black", linewidth=0.5, linestyle=":")
        ax.set_title(f"x = {x:g} m, {name}", fontsize=10)
        ax.set_xlabel("undrained shear strength [kPa]")
        ax.set_xlim(0, 45)
        ax.grid(alpha=0.25)
    axes[0].set_ylabel("original elevation [m]")
    axes[0].text(30, -2.7, "peat", fontsize=8)
    axes[0].text(30, -3.6, "clay", fontsize=8)
    axes[2].legend(frameon=False, fontsize=9, loc="lower right")
    fig.suptitle("Strength gain: undrained shear strength of the cells of the settlement run", fontsize=11)
    fig.tight_layout()
    fig.savefig(FIG / "staged_construction_strength.png", dpi=130)
    plt.close(fig)


def draw_stage(ax, stage, title):
    for soil, points in stage.polygons:
        ax.add_patch(Polygon(points, closed=True, facecolor=SOIL[soil.split(" ")[0]], edgecolor="white", linewidth=0.2))
    surface = np.asarray(stage.surface)
    ax.plot(surface[:, 0], surface[:, 1], color="black", linewidth=1)
    plane = np.asarray(stage.plane)
    ax.plot(plane[:, 0], plane[:, 1], color=RED, linewidth=2)
    s = stage.slices
    sc = ax.scatter(0.5 * (s["x_left"] + s["x_right"]), 0.5 * (s["base_left"] + s["base_right"]), c=s["tau"],
                    cmap="viridis", vmin=0, vmax=45, s=14, zorder=3)
    ax.axhline(0.0, color=GREY, linewidth=0.5, linestyle=":")
    ax.set_aspect("equal")
    ax.set_xlim(-25, 40)
    ax.set_ylim(-11, 6)
    ax.set_ylabel("y [m]")
    ax.set_title(title, fontsize=10)
    return sc


def section_figure(coupled, fast):
    fig, axes = plt.subplots(3, 1, figsize=(10, 9.5), sharex=True)
    picks = [(coupled, int(np.where(coupled.times == 70.0)[0][0]), "with waiting"),
             (coupled, int(np.where(coupled.times == 370.0)[0][0]), "with waiting"),
             (fast, int(np.nanargmin(fast.fs)), "without waiting")]
    for ax, (res, i, label) in zip(axes, picks):
        sc = draw_stage(ax, res.stage(i), f"Day {res.times[i]:g}, {label}: F = {res.fs[i]:.3f}, "
                                          f"settled {res.max_settlement[i]:.2f} m")
    axes[-1].set_xlabel("x [m]")
    fig.colorbar(sc, ax=axes, shrink=0.5, label="shear strength at the slice base [kPa]")
    fig.suptitle("Settled cross-section and critical circle when a lift is complete "
                 "(dotted: the original ground level)", fontsize=11)
    fig.savefig(FIG / "staged_construction_section.png", dpi=130, bbox_inches="tight")
    plt.close(fig)


def main():
    settlement, coupling = load("settlement.toml"), load("coupling.toml")
    dense = sorted(set(settlement["output"]["times"]) | {float(t) for t in range(10, 601, 10)})
    staged = variant(settlement, coupling, dense)
    quick = copy.deepcopy(settlement)
    for ld, (start, end) in zip(quick["load"], FAST):
        ld["time"], ld["t_end"] = start, end
    fast = variant(quick, coupling, dense)
    time_figure({("with waiting (settlement.toml)", BLUE): staged, ("without waiting", RED): fast}, settlement["drains"]["t_install"])
    strength_figure(staged[2])
    section_figure(staged[1], fast[1])

    for name, (case, coupled, section), days in (("with waiting", staged, (10.0, 29.0, 70.0, 189.0, 220.0, 339.0, 370.0)),
                                                 ("without waiting", fast, (10.0, 70.0, 100.0, 130.0))):
        print(name)
        for i in range(len(coupled)):
            if coupled.moments[i] != "time" or coupled.times[i] in settlement["output"]["times"]:
                print(f"  day {coupled.times[i]:6g}  {coupled.moments[i]:9s}  F = {coupled.fs[i]:.3f}  "
                      f"settled {coupled.max_settlement[i]:.2f} m")
        i = int(np.nanargmin(coupled.fs))
        print(f"  lowest F = {coupled.fs[i]:.3f} at day {coupled.times[i]:g}")
        series = section.timeseries(0)
        for day in days:
            print(f"  largest excess pore pressure at the centre, day {day:g}: {np.interp(day, series['t'], series['u_max']):.0f} kPa")
    section = staged[2]
    for ix, x in enumerate(PROFILE_XS):
        for z in (1.5, 6.0):
            values = []
            for it in range(len(PROFILE_TIMES)):
                p = section.profile(ix, it)
                values.append(np.interp(z, p["z0"], p["su"]))
            print(f"  su at x = {x:g}, {z:g} m below the original surface, at days "
                  + ", ".join(f"{t:g}" for t in PROFILE_TIMES) + ": " + ", ".join(f"{v:.1f}" for v in values) + " kPa")


if __name__ == "__main__":
    main()
