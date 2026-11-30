"""Draw the result of `slipplane coupled` from its CSV files.

    python3 scripts/plot_stages.py out            # shows the figure
    python3 scripts/plot_stages.py out fig.png    # writes it

Above: the factor of safety of every stage against time, with both
choices of the effective stress in SHANSEP. Below: the cross-section of
the stage with the lowest factor of safety, drawn as `plot.py` does. Needs
matplotlib.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from plot import draw, rows  # noqa: E402


def main(out_dir, target=None):
    import matplotlib

    if target:
        matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    out = Path(out_dir)
    stages = [s for s in rows(out / "stages.csv") if s["factor_of_safety"]]
    if not stages:
        sys.exit("no stage has a factor of safety")
    t = [float(s["t_day"]) for s in stages]
    fs = [float(s["factor_of_safety"]) for s in stages]
    lowest = min(stages, key=lambda s: float(s["factor_of_safety"]))

    fig, (top, bottom) = plt.subplots(2, 1, figsize=(11, 9.5), gridspec_kw={"height_ratios": [1, 1.6]})
    top.plot(t, fs, color="#b03030", linewidth=1.6, marker="o", markersize=4, label="factor of safety")
    other = [(float(s["t_day"]), float(s["factor_of_safety_other"])) for s in stages if s["factor_of_safety_other"]]
    if other:
        top.plot(*zip(*other), color="#555555", linewidth=0.9, linestyle="--", marker=".", label="with the other effective stress in SHANSEP")
    for s in stages:
        if s["state"] != "time":
            top.axvline(float(s["t_day"]), color="#1f5fa8", linewidth=0.6, linestyle=":")
    top.axhline(1.0, color="#000000", linewidth=0.6)
    top.set_xscale("log")
    top.set_xlabel("time [day]  (dotted: a load is complete)")
    top.set_ylabel("factor of safety")
    top.set_ylim(bottom=0.0)
    top.legend(loc="lower right", fontsize=8)
    top.grid(True, which="both", linewidth=0.3)

    t_low, fs_low = float(lowest["t_day"]), float(lowest["factor_of_safety"])
    draw(fig, bottom, out / f"stage_{lowest['stage']}", title=f"lowest factor of safety: {fs_low:.2f} at t = {t_low:g} days")
    fig.tight_layout()
    if target:
        fig.savefig(target, dpi=150, bbox_inches="tight")
        print(f"written {target}")
    else:
        plt.show()


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    main(*sys.argv[1:3])
