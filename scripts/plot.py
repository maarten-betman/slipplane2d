"""Draw the result of `slipplane run` from its CSV files.

    python3 scripts/plot.py out            # shows the figure
    python3 scripts/plot.py out fig.png    # writes it

The cross-section with its soils, the water lines, the slip circle with
its slices and, for a search, the centres that were tried, coloured by
their factor of safety. For Spencer: the slip plane, the thrust line and,
for a search, the slip planes that were tried. For Uplift-Van: the slip
plane with its two centres and bars and, for a search, the centres that
were tried. Loads and forbidden lines are drawn when the case has them.
For a case with stages, give the directory of one stage. Needs matplotlib.
"""

import csv
import math
import sys
from pathlib import Path


def rows(path):
    with open(path, newline="") as fh:
        return list(csv.DictReader(fh))


def interp(points, x):
    """Linear interpolation on (x, y) points with x not decreasing."""
    for (x1, y1), (x2, y2) in zip(points, points[1:]):
        if x1 <= x <= x2 and x2 > x1:
            return y1 + (y2 - y1) * (x - x1) / (x2 - x1)
    return points[-1][1] if x >= points[-1][0] else points[0][1]


def draw(fig, ax, out_dir, title=None):
    """Draw the files of one run (or of one stage of a coupled run) on `ax`."""
    out = Path(out_dir)
    result = rows(out / "result.csv")[0]
    slices = rows(out / "slices.csv")
    surface = [(float(r["x"]), float(r["y"])) for r in rows(out / "surface.csv")]
    fs = float(result["factor_of_safety"])
    spencer = result["method"] == "spencer"

    # soils: one colour per soil, in order of appearance. A coupled run
    # names the pieces of a soil "peat [0.1.2]"; they get the colour of the soil.
    polygons, soils = {}, []
    for row in rows(out / "polygons.csv"):
        soil = row["soil"].split(" [")[0]
        polygons.setdefault(row["polygon"], (soil, []))[1].append((float(row["x"]), float(row["y"])))
        if soil not in soils:
            soils.append(soil)
    colours = ["#b08d57", "#7a6a58", "#c9d3c0", "#ecd9a0", "#a9a9a9", "#c9b2a0", "#9fb4c7", "#d4c2d9"]
    seen = set()
    for soil, points in polygons.values():
        label = None if soil in seen else soil
        seen.add(soil)
        xs, ys = zip(*points)
        ax.fill(xs, ys, facecolor=colours[soils.index(soil) % len(colours)], edgecolor="#555555", linewidth=0.4, label=label)

    # water lines
    lines = {}
    for row in rows(out / "lines.csv"):
        lines.setdefault(row["line"], []).append((float(row["x"]), float(row["y"])))
    for name, points in lines.items():
        xs, ys = zip(*points)
        if name == "phreatic":
            ax.plot(xs, ys, color="#1f5fa8", linewidth=1.4, label="phreatic line")
        else:
            ax.plot(xs, ys, color="#1f5fa8", linewidth=0.9, linestyle="--", label=name.replace("reference", "reference line"))

    x_left = float(slices[0]["x_left"])
    x_right = float(slices[-1]["x_right"])
    if spencer:
        # slip planes of a search: some 300 of them, spread over all that
        # were tried, the lowest drawn last
        overview = out / "overview.csv"
        if overview.exists():
            planes = {}
            for row in rows(overview):
                if row["factor_of_safety"]:
                    planes.setdefault(row["plane"], (float(row["factor_of_safety"]), []))[1].append((float(row["x"]), float(row["y"])))
            tried = sorted(planes.values(), key=lambda p: -p[0])
            tried = tried[:: max(1, len(tried) // 300)]
            if tried:
                import matplotlib.cm
                import matplotlib.colors

                norm = matplotlib.colors.Normalize(vmin=fs, vmax=max(min(tried[0][0], 2.0 * fs), fs * 1.0001))
                cmap = matplotlib.cm.viridis_r
                for value, points in tried:
                    xs, ys = zip(*points)
                    ax.plot(xs, ys, color=cmap(norm(value)), linewidth=0.5, alpha=0.6)
                fig.colorbar(matplotlib.cm.ScalarMappable(norm=norm, cmap=cmap), ax=ax, shrink=0.6, pad=0.02, label="factor of safety of the slip planes tried")
        for s in slices:
            x = float(s["x_left"])
            ax.plot([x, x], [float(s["base_left"]), interp(surface, x)], color="#b03030", linewidth=0.3)
        plane = [(float(r["x"]), float(r["y"])) for r in rows(out / "plane.csv")]
        ax.plot(*zip(*plane), color="#b03030", linewidth=1.8, label=f"slip plane, F = {fs:.2f}")
        thrust = [(float(r["x"]), float(r["y"])) for r in rows(out / "thrust.csv")]
        # Where the interslice force changes sign the thrust line runs off
        # to infinity: only the part inside the body is drawn.
        inside, label = [], "thrust line"
        for x, y in thrust + [(None, None)]:
            if x is not None and interp(plane, x) <= y <= interp(surface, x):
                inside.append((x, y))
            elif inside:
                ax.plot(*zip(*inside), color="#202020", linewidth=1.0, linestyle="--", label=label)
                inside, label = [], None
        method = "Spencer"
    elif result["method"] == "uplift_van":
        xl, yl, xr, yr, tangent = (float(result[k]) for k in ("xl", "yl", "xr", "yr", "tangent"))
        # centres of a search, coloured by factor of safety: the left
        # centres as dots, the right centres as triangles
        overview = out / "overview.csv"
        if overview.exists():
            tried = [r for r in rows(overview) if r["factor_of_safety"]]
            tried.sort(key=lambda r: -float(r["factor_of_safety"]))
            if tried:
                values = [float(r["factor_of_safety"]) for r in tried]
                kw = dict(c=values, s=7, cmap="viridis_r", vmin=fs, vmax=max(min(values[0], 2.0 * fs), fs * 1.0001), zorder=3)
                ax.scatter([float(r["xl"]) for r in tried], [float(r["yl"]) for r in tried], marker="o", **kw)
                points = ax.scatter([float(r["xr"]) for r in tried], [float(r["yr"]) for r in tried], marker="^", **kw)
                fig.colorbar(points, ax=ax, shrink=0.6, pad=0.02, label="factor of safety per centre (dots left, triangles right)")
        for s in slices:
            x = float(s["x_left"])
            ax.plot([x, x], [float(s["base_left"]), interp(surface, x)], color="#b03030", linewidth=0.4)
        plane = [(float(r["x"]), float(r["y"])) for r in rows(out / "plane.csv")]
        ax.plot(*zip(*plane), color="#b03030", linewidth=1.8, label=f"slip plane, F = {fs:.2f}")
        # the two bars, and the radii to the ends of the slip plane
        for xc, yc, end in ((xl, yl, plane[0]), (xr, yr, plane[-1])):
            ax.plot([xc, xc], [tangent, interp(surface, xc)], color="#202020", linewidth=1.2)
            ax.plot([xc], [yc], marker="+", color="#b03030", markersize=10, zorder=4)
            ax.plot([end[0], xc, xc], [end[1], yc, tangent], color="#b03030", linewidth=0.5, linestyle=":")
        method = "Uplift-Van"
    else:
        xc, yc, r = (float(result[k]) for k in ("xc", "yc", "r"))
        # centres of a search, coloured by factor of safety
        overview = out / "overview.csv"
        if overview.exists():
            lowest = {}
            for row in rows(overview):
                if row["factor_of_safety"]:
                    key = (float(row["xc"]), float(row["yc"]))
                    lowest[key] = min(lowest.get(key, math.inf), float(row["factor_of_safety"]))
            if lowest:
                cx, cy = zip(*lowest)
                values = list(lowest.values())
                points = ax.scatter(cx, cy, c=values, s=9, cmap="viridis_r", vmin=fs, vmax=min(max(values), 2.0 * fs), zorder=3)
                fig.colorbar(points, ax=ax, shrink=0.6, pad=0.02, label="lowest factor of safety per centre")

        # the body: slices from the base to the surface, and the arc
        for s in slices:
            x = float(s["x_left"])
            ax.plot([x, x], [float(s["base_left"]), interp(surface, x)], color="#b03030", linewidth=0.4)
        n = 200
        arc_x = [x_left + (x_right - x_left) * i / n for i in range(n + 1)]
        arc_y = [yc - math.sqrt(max(r * r - (x - xc) ** 2, 0.0)) for x in arc_x]
        ax.plot(arc_x, arc_y, color="#b03030", linewidth=1.8, label=f"slip circle, F = {fs:.2f}")
        ax.plot([xc], [yc], marker="+", color="#b03030", markersize=10, zorder=4)
        ax.plot([arc_x[0], xc, arc_x[-1]], [arc_y[0], yc, arc_y[-1]], color="#b03030", linewidth=0.5, linestyle=":")
        method = "Bishop"

    # loads and forbidden lines, when the case has them
    loads = out / "loads.csv"
    if loads.exists():
        height = 0.06 * (max(y for _, y in surface) - min(p[1] for _, pts in polygons.values() for p in pts))
        labels = set()
        for row in rows(loads):
            x1, y1, x2, y2 = (float(row[k]) for k in ("x1", "y1", "x2", "y2"))
            kind = row["kind"]
            label = None if kind in labels else {"uniform": "load", "line": "line load", "forbidden": "forbidden line"}[kind]
            labels.add(kind)
            if kind == "forbidden":
                ax.plot([x1, x2], [y1, y2], color="#111111", linewidth=2.2, label=label)
            elif kind == "uniform":
                ax.fill([x1, x2, x2, x1], [y1, y2, y2 + height, y1 + height], facecolor="#7b3fa0", alpha=0.55, edgecolor="#7b3fa0", label=label)
                ax.annotate(f"{float(row['magnitude']):g} kPa", (0.5 * (x1 + x2), max(y1, y2) + height), ha="center", va="bottom", fontsize=8, color="#7b3fa0")
            else:
                angle = math.radians(float(row["angle_deg"]))
                tail = (x1 - 2.5 * height * math.sin(angle), y1 + 2.5 * height * math.cos(angle))
                ax.annotate("", (x1, y1), tail, arrowprops=dict(arrowstyle="-|>", color="#7b3fa0", linewidth=1.6))
                ax.plot([], [], color="#7b3fa0", linewidth=1.6, label=label)
                ax.annotate(f"{float(row['magnitude']):g} kN/m", tail, ha="center", va="bottom", fontsize=8, color="#7b3fa0")

    ax.set_aspect("equal")
    ax.set_xlabel("x [m]")
    ax.set_ylabel("elevation [m]")
    ax.set_title(title or f"{method}, factor of safety {fs:.2f}, sliding to the {result['direction']}")
    ax.legend(loc="upper left", fontsize=8, framealpha=0.9)


def main(out_dir, target=None):
    import matplotlib

    if target:
        matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    fig, ax = plt.subplots(figsize=(11, 5.5))
    draw(fig, ax, out_dir)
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
