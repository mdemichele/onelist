# Benchmark: OneList and Splink

Re-creates the timing and agreement numbers in the main README. Needs Python 3.10 or later, Rust and the build tools listed there, plus about 1 GB of disk space.

From the repository's top folder:

    ./benchmark/setup.sh
    playwright install chromium
    ./scripts/build.sh
    cargo build --manifest-path engine/Cargo.toml --release --example score
    python3 benchmark/run.py

Use a virtual environment if you don't want these Python packages installed for everything. Your times will depend on your machine; compare the ratios.

| File | What it does |
|---|---|
| `make_lists.py` | Makes the test lists. The same people come out every time, and none are real. |
| `splink_match.py` | The Splink setup: cleaning, comparisons, blocking rules and fixed match weights |
| `run.py` | Checks agreement, then times both tools natively and in Chromium |

**What to know when reading the results**

- Both tools use the same match weights and similar cleaning. Splink could be tuned differently, and might then be faster or slower.
- The timed OneList runs have its extra rules on, as people use it. The agreement check turns them off.
- Splink runs the 895-row list first in each browser session, so that time includes warm-up.
