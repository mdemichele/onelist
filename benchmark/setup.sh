#!/usr/bin/env bash
# Fetches Splink and a browser build of Python (about 340 MB), and makes the test lists.
set -euo pipefail
cd "$(dirname "$0")"
PYODIDE=314.0.8
pip install -r requirements.txt
mkdir -p .cache/wheels
pip download --no-deps -d .cache/wheels splink==5.0.0 sqlglot==30.41.0
if [ ! -f .cache/pyodide/pyodide.mjs ]; then
  curl -fL "https://github.com/pyodide/pyodide/releases/download/$PYODIDE/pyodide-$PYODIDE.tar.bz2" | tar xj -C .cache
fi
python3 make_lists.py 150 700 4000 20000
