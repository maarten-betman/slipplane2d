"""Marine reclamation: fill sprayed in water, drains, a surcharge, and a slope trimmed to 1:3.

Run from the repository root:

    python3 examples/marine-reclamation/run.py

Needs the Python packages of both models (`slipplane_stability` of this
repository and `isotache_settlement` of isotache1d), numpy and matplotlib.
It runs settlement.toml with coupling.toml as they are, and once more
with drains that stop at the final crest instead of the final toe (that
case comes from make_case.py). It writes three figures to
docs/assets/figures/ and prints the numbers of
docs/examples/marine-reclamation.md. Takes about two minutes.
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

import make_case as mc

HERE = Path(__file__).resolve().parent
FIG = HERE.parents[1] / "docs" / "assets" / "figures"
RED, BLUE, GREY, WATER = "#c1121f", "#1d4e89", "#555555", "#bde0fe"
SOIL = {"fill": "#e6d5a8", "upper": "#9fb4c7", "lower": "#7d93a8"}
X_PLATFORM = -30.0                                   # where the level of the reclamation is read
PROFILE_XS = [-30.0, 10.0, 20.0, 28.0]


def load(name):
    with open(HERE / name, "rb") as fh:
        return tomllib.load(fh)


def moments(case):
    """The schedule, read back from the case."""
    loads = case["load"]
    lift = [ld for ld in loads if "fill" in ld and min(p[1] for p in ld["points"]) >= 0.0][-1]
    trim = [ld for ld in loads if min(p[1] for p in ld["points"]) < 0.0]
    return {"spray_end": max(ld["t_end"] for ld in loads if ld["t_end"] - ld["time"] == 1.0),
            "drains": case["drains"]["t_install"], "lift": lift["time"], "lift_end": lift["t_end"],
            "trim": min(ld["time"] for ld in trim), "trim_end": max(ld["t_end"] for ld in trim),
            "life": max(ld["t_end"] for ld in trim) + mc.LIFE}


def fill_thickness(case, x, t):
    """Thickness of the fill at x and t, from the loads of the case."""
    wet = dry = 0.0
    for ld in case["load"]:
        xs, qs = zip(*ld["points"])
        q = np.interp(x, xs, qs, left=0.0, right=0.0) * np.clip((t - ld["time"]) / (ld["t_end"] - ld["time"]), 0.0, 1.0)
        if "fill" in ld:
            dry = dry + q
        else:
            wet = wet + q
    return wet / (mc.G_SAT - mc.GW) + dry / mc.G_UNSAT


def variant(case, coupling):
    """The coupled run and the settlement run of one case."""
    coupled = sp.coupled(case, coupling)
    m = moments(case)
    profiles = copy.deepcopy(case)
    profiles["output"] = {"xs": [X_PLATFORM] + PROFILE_XS, "times": [1.0, m["trim"] - 1.0, m["trim_end"] + 1.0, m["life"]]}
    return case, coupled, iso.run(profiles), m


def time_figure(runs):
    fig, axes = plt.subplots(3, 1, figsize=(9, 9), sharex=True)
    life = next(iter(runs.values()))[3]["life"]
    t = np.unique(np.concatenate([np.linspace(0.0, 1100.0, 1101), np.geomspace(1100.0, life, 60)]))
    for (label, col), (case, coupled, section, m) in runs.items():
        series = section.timeseries(0)
        s = np.interp(t, series["t"], series["settlement"])
        axes[0].plot(t, mc.SEABED - s + fill_thickness(case, X_PLATFORM, t), color=col)
        axes[1].plot(t, s, color=col)
        axes[2].plot(coupled.times, coupled.fs, color=col, marker="o", markersize=3, label=label)
    case, _, _, m = next(iter(runs.values()))
    axes[0].axhline(mc.WATER, color=BLUE, linewidth=0.6, linestyle=":")
    axes[0].axhline(mc.FINAL, color=GREY, linewidth=0.6, linestyle=":")
    axes[0].text(1500, mc.FINAL + 0.3, "+3 m CD", fontsize=8, color=GREY)
    axes[0].text(1500, mc.WATER + 0.3, "water level", fontsize=8, color=BLUE)
    axes[0].set_ylabel(f"level at x = {X_PLATFORM:g} m [m CD]")
    axes[1].set_ylabel(f"settlement of the seabed\nat x = {X_PLATFORM:g} m [m]")
    axes[1].invert_yaxis()
    axes[2].set_ylabel("factor of safety")
    axes[2].axhline(1.0, color="black", linewidth=0.8, linestyle="--")
    axes[2].set_ylim(0.4, 2.0)
    axes[2].legend(frameon=False, fontsize=9, loc="upper right")
    axes[2].set_xlabel("time [day], linear to day 1000")
    for ax in axes:
        ax.set_xscale("symlog", linthresh=1000.0, linscale=4.0)
        ax.set_xlim(0, life)
        ax.set_xticks([0, 200, 400, 600, 800, 1000, 3650, life])
        ax.set_xticklabels(["0", "200", "400", "600", "800", "1000", "3650", f"{life:g}"])
        ax.grid(alpha=0.25)
        for key in ("spray_end", "drains", "lift_end", "trim_end"):
            ax.axvline(m[key], color=GREY, linewidth=0.8, linestyle=":")
    for key, text in (("spray_end", "sprayed"), ("drains", "drains"), ("lift_end", "surcharge"), ("trim_end", "trimmed")):
        axes[0].text(m[key] + 4, -6.5, text, fontsize=8, color=GREY, rotation=90, va="bottom")
    fig.suptitle("Marine reclamation: level, settlement and factor of safety against time", fontsize=11)
    fig.tight_layout()
    fig.savefig(FIG / "marine_reclamation.png", dpi=130)
    plt.close(fig)


def draw_stage(ax, stage, title, drains_to):
    ax.axhspan(-25, mc.WATER, color=WATER, zorder=0)
    for soil, points in stage.polygons:
        ax.add_patch(Polygon(points, closed=True, facecolor=SOIL[soil.split(" ")[0]], edgecolor="white", linewidth=0.2))
    surface = np.asarray(stage.surface)
    ax.plot(surface[:, 0], surface[:, 1], color="black", linewidth=1)
    ax.fill_between(surface[:, 0], surface[:, 1].min() - 30, -19.0, color="#d9d9d9", zorder=1)
    plane = np.asarray(stage.plane)
    ax.plot(plane[:, 0], plane[:, 1], color=RED, linewidth=2)
    ax.plot([0.0, mc.X_TOE], [mc.FINAL, mc.SEABED], color="black", linewidth=0.8, linestyle="--")
    ax.plot([drains_to, drains_to], [-19.0, 1.0], color=GREY, linewidth=1, linestyle=":")
    ax.set_aspect("equal")
    ax.set_xlim(-40, 125)
    ax.set_ylim(-20.5, 6)
    ax.set_ylabel("y [m CD]")
    ax.set_title(title, fontsize=10)


def section_figure(run, short):
    _, coupled, _, m = run
    picks = [(coupled, m["spray_end"], "sprayed to -1.5 m CD", mc.X_TOE),
             (coupled, m["drains"], "fill to +1 m CD, drains installed", mc.X_TOE),
             (coupled, m["lift_end"], "surcharge complete", mc.X_TOE),
             (coupled, m["trim_end"], "trimmed to 1:3", mc.X_TOE),
             (coupled, m["life"], "50 years after trimming", mc.X_TOE),
             (short[1], short[3]["trim_end"], "trimmed to 1:3, drains to the crest only", 0.0)]
    fig, axes = plt.subplots(len(picks), 1, figsize=(10, 14), sharex=True)
    for ax, (res, day, label, drains_to) in zip(axes, picks):
        i = int(np.where(np.isclose(res.times, day))[0][-1])
        draw_stage(ax, res.stage(i), f"Day {res.times[i]:g}, {label}: F = {res.fs[i]:.3f}, "
                                     f"settled {res.max_settlement[i]:.2f} m", drains_to)
    axes[-1].set_xlabel("x [m]")
    fig.suptitle("Settled cross-section and critical circle (dashed: the final slope, dotted: the end of the drains)", fontsize=11)
    fig.tight_layout()
    fig.savefig(FIG / "marine_reclamation_section.png", dpi=130)
    plt.close(fig)


def strength_figure(runs):
    fig, axes = plt.subplots(1, len(PROFILE_XS), figsize=(11, 5), sharey=True)
    names = ["behind the crest", "under the slope", "under the slope", "at the toe"]
    styles = {0: ("-", "drains to the toe"), 1: ("--", "drains to the crest")}
    for ax, x, name in zip(axes, PROFILE_XS, names):
        ix = 1 + PROFILE_XS.index(x)
        for k, (_, _, section, _) in enumerate(runs.values()):
            start, trimmed = section.profile(ix, 0), section.profile(ix, 2)
            if k == 0:
                ax.plot(start["su"], mc.SEABED - start["z0"], color=GREY, label="start")
            ax.plot(trimmed["su"], mc.SEABED - trimmed["z0"], color=RED if k == 0 else BLUE, linestyle=styles[k][0],
                    label=f"after trimming, {styles[k][1]}")
        ax.axhline(-11.0, color="black", linewidth=0.5, linestyle=":")
        ax.set_title(f"x = {x:g} m, {name}", fontsize=10)
        ax.set_xlabel("undrained shear strength [kPa]")
        ax.set_xlim(0, 60)
        ax.grid(alpha=0.25)
    axes[0].set_ylabel("original elevation [m CD]")
    fig.legend(*axes[1].get_legend_handles_labels(), frameon=False, fontsize=9, loc="lower center", ncol=3)
    fig.suptitle("Strength gain: undrained shear strength of the cells of the settlement run", fontsize=11)
    fig.tight_layout(rect=(0, 0.06, 1, 1))
    fig.savefig(FIG / "marine_reclamation_strength.png", dpi=130)
    plt.close(fig)


def report(name, run):
    case, coupled, section, m = run
    print(name)
    print("  schedule [day]: " + ", ".join(f"{k} {v:g}" for k, v in m.items()))
    for i in range(len(coupled)):
        print(f"  day {coupled.times[i]:8g}  {coupled.moments[i]:9s}  F = {coupled.fs[i]:.3f}  settled {coupled.max_settlement[i]:.2f} m")
    before = coupled.times < m["trim_end"]
    for label, mask in (("until the slope is trimmed", before), ("from then on", ~before)):
        i = int(np.flatnonzero(mask)[np.nanargmin(coupled.fs[mask])])
        print(f"  lowest F {label}: {coupled.fs[i]:.3f} at day {coupled.times[i]:g}")
    series = section.timeseries(0)
    for label, day in (("end of spraying", m["spray_end"]), ("drains", m["drains"]), ("end of the lift", m["lift_end"]),
                       ("before trimming", m["trim"]), ("after trimming", m["trim_end"]), ("50 years later", m["life"])):
        s = float(np.interp(day, series["t"], series["settlement"]))
        thick = float(fill_thickness(case, X_PLATFORM, day))
        print(f"  x = {X_PLATFORM:g}, {label} (day {day:g}): fill {thick:.2f} m, settlement {s:.2f} m, top at {mc.SEABED - s + thick:+.2f} m CD")
    residual = max(float(np.interp(m["life"], s["t"], s["settlement"]) - np.interp(m["trim_end"], s["t"], s["settlement"]))
                   for s in (section.timeseries(0),))
    print(f"  settlement at x = {X_PLATFORM:g} in the {mc.LIFE / 365:g} years after trimming: {residual:.3f} m")
    for ix, x in enumerate(PROFILE_XS, start=1):
        for z in (2.0, 8.0):
            values = [float(np.interp(z, section.profile(ix, it)["z0"], section.profile(ix, it)["su"])) for it in (0, 2)]
            print(f"  su at x = {x:g}, {z:g} m below the seabed: {values[0]:.1f} kPa at the start, {values[1]:.1f} kPa after trimming")


def main():
    coupling = load("coupling.toml")
    design = variant(load("settlement.toml"), coupling)
    short_case, _, _ = mc.solve(drains_to=0.0, log=lambda line: None)
    short = variant(mc.strip(short_case), coupling)
    runs = {("drains to the toe of the final slope (settlement.toml)", BLUE): design, ("drains to the final crest only", RED): short}
    time_figure(runs)
    section_figure(design, short)
    strength_figure(runs)
    report("drains to the toe of the final slope", design)
    report("drains to the final crest only", short)


if __name__ == "__main__":
    main()
