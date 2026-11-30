#!/usr/bin/env python3
"""Download the computed D-Stability files of the test data of Deltares
GEOLib (https://github.com/Deltares/GEOLib, tests/test_data/dstability)
into `stix/public/`. They are not in this repository; `stix/` is ignored
by git.

    python3 validation/dstability/fetch_public.py
"""

import sys
import urllib.request
from pathlib import Path

BASE = "https://raw.githubusercontent.com/Deltares/GEOLib/master/tests/test_data/dstability/"
FILES = ["Tutorial_v2024_1.stix", "Tutorial_v2023_1.stix", "example_1.stix", "ResultExample.stix"]


def main() -> int:
    target = Path(__file__).resolve().parent / "stix" / "public"
    target.mkdir(parents=True, exist_ok=True)
    for name in FILES:
        with urllib.request.urlopen(BASE + name) as response:
            data = response.read()
        (target / name).write_bytes(data)
        print(f"{name}: {len(data)} bytes")
    return 0


if __name__ == "__main__":
    sys.exit(main())
