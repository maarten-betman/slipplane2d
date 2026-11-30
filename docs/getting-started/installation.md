# Installation

slipplane2d is built from source. It is not on crates.io or PyPI.

## Requirements

| What | Needed for |
|---|---|
| Rust (stable), with `cargo` | the command line program |
| Python 3.10 or later and `maturin` | the Python package |
| `matplotlib` | the plot scripts in `scripts/` |
| Network access at the first build | the isotache1d crates, which cargo fetches from GitHub at a fixed commit |

Rust is installed with [rustup](https://rustup.rs).

## Command line program

```
git clone https://github.com/maarten-betman/slipplane2d
cd slipplane2d
cargo build --release
```

The program is `target/release/slipplane`. Copy it to a directory on your
`PATH`, or run it through cargo:

```
cargo run --release -- run examples/embankment.toml
```

The pages of this site write `slipplane ...`; from the repository that is
`cargo run --release -- ...`.

Check the build with the tests:

```
cargo test --release
```

## Python package

The package `slipplane-stability` (module `slipplane_stability`) is built
with [maturin](https://www.maturin.rs) in a virtual environment:

```
cd crates/py
python -m venv .venv && source .venv/bin/activate
pip install maturin pytest numpy
maturin develop --release
python -m pytest python/tests
```

```
$ python -c "import slipplane_stability as sp; print(sp.run('../../examples/embankment.toml').fs)"
1.287280126899552
```

The settlement model is compiled into the package. A coupled run does not
need the Python package of isotache1d.

## Documentation site

This site is built with [Zensical](https://zensical.org):

```
pip install -r docs-requirements.txt
zensical serve          # preview on http://localhost:8000
```

## Next

[First run with the CLI](quickstart.md) or
[First run with Python](python.md).
