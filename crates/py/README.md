# slipplane-stability

Slope stability of embankments and dikes on soft soil by limit equilibrium.

- Bishop on circles with a grid search, Uplift-Van and Spencer with a
  seeded search for the slip plane
- Mohr-Coulomb, SHANSEP and Su table shear strength, yield stress from
  POP, OCR or state lines
- pore pressure from a phreatic line and head lines, and from degrees of
  consolidation
- uniform and line loads, construction stages, forbidden lines
- a coupled run on an
  [isotache-settlement](https://github.com/maarten-betman/isotache1d)
  case: the factor of safety against time on the settled geometry, with
  the pore pressure and the yield stress of the settlement model

The calculation is written in Rust. Units: m, kPa, kN/m3; time in days.

## Install

The package is not on PyPI yet. Build it from source as described under
Development below.

## Use

A case is a TOML file, or a dict with the same layout. See
[`examples/embankment.toml`](https://github.com/maarten-betman/slipplane2d/blob/main/examples/embankment.toml)
for a commented example and
[`docs/guide/case-file.md`](https://github.com/maarten-betman/slipplane2d/blob/main/docs/guide/case-file.md)
for every key.

```python
import slipplane_stability as sp

res = sp.run("embankment.toml")
res.fs            # factor of safety
res.direction     # "left" or "right"
res.slip_plane    # {"xc": ..., "yc": ..., "r": ...}
res.slices        # dict of arrays, one value per slice: "tau", "u", "sigma_v_eff", ...
res.plane         # the slip plane as points, shape (n + 1, 2)
res.overview      # every circle of the search: "xc", "yc", "r", "fs"
print(res.summary())
```

A case with `[[stage]]` gives one result per stage:

```python
for stage in sp.run_stages("stages.toml"):
    print(stage.name, stage.fs)
```

A coupled run takes the settlement case of isotache-settlement and a
coupling file (or two dicts):

```python
res = sp.coupled("settlement.toml", "coupling.toml")
res.times         # days, shape (n,)
res.fs            # factor of safety per stage, NaN where there is no slip circle
res.stage(3)      # that stage as the result of `run`
```

`sp.check(case)` reads and validates a case without computing.

Bad input raises `ValueError` with the message of the command line
program, a file that cannot be read `OSError`, and a valid case without a
slip plane `RuntimeError`. The calculation releases the GIL.

## Development

Needs Rust and Python 3.10 or newer.

```
cd crates/py
python -m venv .venv && source .venv/bin/activate
pip install maturin pytest
maturin develop --release
pytest python/tests
```

## Licence

MIT.
