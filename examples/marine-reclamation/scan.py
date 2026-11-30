"""Residual settlement of the marine reclamation against the three things a designer can change.

Run from the repository root:

    python3 examples/marine-reclamation/scan.py

Needs numpy and the Python package of isotache1d. For every combination
of surcharge level, drain spacing and waiting period it fits the fill
thicknesses as make_case.py does, and prints the settlement of the
platform in the 50 years after the slope is trimmed. Settlement only:
the stability of a combination is checked with run.py. Takes about four
minutes.
"""
import make_case as mc

if __name__ == "__main__":
    print("surcharge [m CD]  spacing [m]  waiting [day]  fill behind the crest [m]  residual settlement [m]")
    for surcharge in (3.5, 4.5, 5.5):
        for spacing in (1.2, 1.0):
            for wait in (300.0, 450.0):
                mc.SURCHARGE, mc.SPACING, mc.WAIT_TRIM = surcharge, spacing, wait
                _, stages, t = mc.solve(log=lambda line: None)
                fill = float(stages[-2][3][abs(mc.X + 30.0).argmin()])
                mark = "" if t["residual"] <= mc.RESIDUAL else "  too much"
                print(f"{surcharge:16.1f}  {spacing:11.1f}  {wait:13g}  {fill:25.2f}  {t['residual']:23.3f}{mark}", flush=True)
