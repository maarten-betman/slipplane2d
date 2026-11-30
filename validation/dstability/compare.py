#!/usr/bin/env python3
"""Compare slipplane2d with what D-Stability computed in a .stix file.

    python3 validation/dstability/compare.py computed.stix [more.stix ...]
        [--cases DIR]            also keep the case files it writes
        [--csv FILE]             write the table as CSV
        [--without trees,reinforcements]
        [--slice-width 0.25]     of our searches; one slip plane is run with 0.05 m

For every deterministic calculation in the file that has a result, the
scenario is turned into a case of slipplane2d (`stix.from_stix`) and run
twice: as D-Stability ran it (its slip plane, or its search), and on the
slip plane D-Stability ended on. The three levels of the plan:

  slices  stresses of D-Stability's slices against ours on its slip plane
  plane   the factor of safety on that slip plane
  search  the factor of safety after our own search (searches only)

Needs the `slipplane` binary: `cargo build --release` first, or set
SLIPPLANE to its path. Needs GEOLib (`pip install d-geolib`).
"""

from __future__ import annotations

import argparse
import csv
import math
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import stix  # noqa: E402

ROOT = HERE.parent.parent
# Slices of one slip plane: narrow, so that the mean of ours over a slice
# of D-Stability is right, also over its narrow ones.
PLANE_SLICE_WIDTH = 0.05
# what is compared per slice: (name here, column of our slices.csv)
# `su` and not the shear stress: D-Stability writes the strength there for
# Bishop and the mobilised shear stress (strength over F) for Spencer.
QUANTITIES = [("sigma_v", "sigma_v"), ("u", "u"), ("sigma_v_eff", "sigma_v_eff"), ("yield_stress", "sigma_y"), ("su", "c")]


def binary() -> str:
    path = os.environ.get("SLIPPLANE") or str(ROOT / "target" / "release" / "slipplane")
    if not Path(path).exists():
        sys.exit(f"{path} not found: run `cargo build --release` or set SLIPPLANE")
    return path


def run(case_file: Path, out: Path) -> tuple[float, Path, str]:
    """(factor of safety of the last stage, its directory, a note)."""
    done = subprocess.run([binary(), "run", str(case_file), "-o", str(out)], capture_output=True, text=True)
    if done.returncode != 0:
        return math.nan, out, done.stderr.strip()
    stages = out / "stages.csv"
    directory = out
    if stages.exists():
        last = list(csv.DictReader(stages.open()))[-1]
        if not last["factor_of_safety"]:
            return math.nan, out, last["reason"]
        directory = out / last["directory"]
    result = directory / "result.csv"
    if not result.exists():
        return math.nan, out, done.stdout.strip().splitlines()[-1]
    return float(list(csv.DictReader(result.open()))[0]["factor_of_safety"]), directory, ""


def mean_over(ours: list[dict], column: str, x0: float, x1: float, undrained: bool) -> float:
    """Our value over a slice of D-Stability: the mean of our slices by
    the width they share with it. Our slices are narrower than theirs."""
    total = width = 0.0
    for o in ours:
        shared = min(x1, float(o["x_right"])) - max(x0, float(o["x_left"]))
        if shared <= 0.0 or not o[column]:
            continue
        if undrained and float(o["tan_phi"]) != 0.0:
            return math.nan  # partly drained: no su to compare
        total += shared * float(o[column])
        width += shared
    return total / width if width > 0.5 * (x1 - x0) else math.nan


def slices(theirs: list[dict], directory: Path) -> dict[str, tuple[float, float, int]]:
    """Per quantity: (median, largest) difference as a share of the largest
    value along the slip plane, and the number of slices compared."""
    ours = list(csv.DictReader((directory / "slices.csv").open()))
    out = {}
    for name, column in QUANTITIES:
        pairs = []
        for s in theirs:
            value = s.get(name, math.nan)
            if not math.isfinite(value):
                continue
            mine = mean_over(ours, column, s["x_left"], s["x_right"], name == "su")
            if math.isfinite(mine):
                pairs.append((value, mine))
        if not pairs:
            continue
        scale = max(abs(v) for v, _ in pairs) or 1.0
        diffs = sorted(abs(v - m) / scale for v, m in pairs)
        out[name] = (diffs[len(diffs) // 2], diffs[-1], len(diffs))
    return out


def slug(text: str) -> str:
    return re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--cases", type=Path)
    parser.add_argument("--csv", type=Path)
    parser.add_argument("--without", default="")
    parser.add_argument("--slice-width", type=float, default=0.25)
    args = parser.parse_args()
    without = tuple(w for w in args.without.split(",") if w)

    rows = []
    with tempfile.TemporaryDirectory() as tmp:
        cases = args.cases or Path(tmp) / "cases"
        for path in args.files:
            model = stix.parse(path)
            found = stix.results(model)
            if not found:
                print(f"{path.name}: no deterministic result in the file; calculate it in D-Stability and save")
            for r in found:
                label = f"{slug(r['scenario'])}--{slug(r['calculation'])}"
                row = {"file": path.name, "application": r["application"], "scenario": r["scenario"], "calculation": r["calculation"], "kind": r["kind"], "fos_dstability": r["fos"]}
                rows.append(row)
                try:
                    case = stix.from_stix(model, r["scenario_index"], r["calculation_index"], without)
                except stix.Unsupported as e:
                    row["note"] = f"not compared: the file has {e}"
                    continue
                case["settings"]["max_slice_width"] = args.slice_width
                header = (
                    f"{path.name}, scenario '{r['scenario']}', calculation '{r['calculation']}', as a case of slipplane2d.\n"
                    f"Written by validation/dstability/compare.py from the file as saved by {r['application'] or 'D-Stability'}.\n"
                    f"D-Stability: factor of safety {r['fos']:.4f} in the last stage."
                )
                folder = cases / path.stem
                folder.mkdir(parents=True, exist_ok=True)
                search = any(t in case for t in ("search", "spencer_search", "uplift_van_search"))
                own = folder / f"{label}.toml"
                own.write_text(stix.dump_toml(case, header))
                row["case"] = str(own.relative_to(cases))
                # on the slip plane D-Stability ended on
                fixed = dict(case, settings=dict(case["settings"], max_slice_width=PLANE_SLICE_WIDTH))
                for t in stix.TASKS:
                    fixed.pop(t, None)
                for t in ("circle", "plane", "uplift_van"):
                    if t in r:
                        fixed[t] = r[t]
                if not search:
                    own.write_text(stix.dump_toml(fixed, header))
                on_plane = own
                if search:
                    on_plane = folder / f"{label}--on-its-plane.toml"
                    on_plane.write_text(stix.dump_toml(fixed, header + "\nHere on the slip plane D-Stability found."))
                    row["case_on_plane"] = str(on_plane.relative_to(cases))
                fos, directory, note = run(on_plane, Path(tmp) / "out" / path.stem / f"{label}-plane")
                row["fos_plane"] = fos
                if note:
                    row["note"] = note
                if math.isfinite(fos):
                    for name, (median, largest, n) in slices(r["slices"], directory).items():
                        row[f"{name}_median"] = median
                        row[f"{name}_max"] = largest
                if search:
                    fos, _, note = run(own, Path(tmp) / "out" / path.stem / f"{label}-search")
                    row["fos_search"] = fos
                    if note:
                        row["note"] = note

    def num(v, digits=4):
        return f"{v:.{digits}f}" if isinstance(v, float) and math.isfinite(v) else ""

    def pct(v):
        return f"{100 * v:.2f}" if isinstance(v, float) and math.isfinite(v) else ""

    print(f"{'file / scenario / calculation':58s} {'D-Stab':>7s} {'plane':>7s} {'diff':>7s} {'search':>7s} {'diff':>7s}   slices: largest difference in % of the largest value (median)")
    for row in rows:
        name = f"{row['file']} / {row['scenario']} / {row['calculation']}"[:58]
        ds, plane, search = row["fos_dstability"], row.get("fos_plane", math.nan), row.get("fos_search", math.nan)
        parts = [f"{q} {pct(row.get(q + '_max'))} ({pct(row.get(q + '_median'))})" for q, _ in QUANTITIES if q + "_max" in row]
        print(f"{name:58s} {num(ds):>7s} {num(plane):>7s} {num(plane - ds):>7s} {num(search):>7s} {num(search - ds):>7s}   {', '.join(parts)}")
        if row.get("note"):
            print(f"{'':58s} {row['note']}")
    if args.csv:
        columns = ["file", "application", "scenario", "calculation", "kind", "fos_dstability", "fos_plane", "fos_search", "case", "case_on_plane"]
        columns += [f"{q}_{k}" for q, _ in QUANTITIES for k in ("median", "max")] + ["note"]
        with args.csv.open("w", newline="") as f:
            writer = csv.DictWriter(f, fieldnames=columns)
            writer.writeheader()
            for row in rows:
                writer.writerow({k: (f"{v:.6g}" if isinstance(v, float) else v) for k, v in row.items()})
    return 0


if __name__ == "__main__":
    sys.exit(main())
