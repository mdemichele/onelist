"""Times OneList and Splink on the same lists and checks that they agree. See benchmark/README.md.

python3 benchmark/run.py [--runs 5]
"""
import argparse, functools, http.server, pathlib, re, statistics, subprocess, sys, threading, time
from playwright.sync_api import sync_playwright

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(HERE))
from splink_match import bucket, load, run

TIMED = ["700_1", "4000_1", "20000_1"]
AGREE = ["150_1", "700_1", "700_2", "4000_1"]
SCORE = ROOT / "engine/target/release/examples/score"

SPLINK_JS = """async (keys) => {
  const { loadPyodide } = await import("/.cache/pyodide/pyodide.mjs");
  const out = {};
  let t = performance.now();
  const py = await loadPyodide({ indexURL: "/.cache/pyodide/" });
  const w = "/.cache/wheels/";
  await py.loadPackage(["duckdb", "pyarrow", "packaging", w + "splink-5.0.0-py3-none-any.whl", w + "sqlglot-30.41.0-py3-none-any.whl"]);
  py.FS.writeFile("/home/pyodide/splink_match.py", await (await fetch("/splink_match.py")).text());
  await py.runPythonAsync("from splink_match import *");
  out.startup = performance.now() - t;
  for (const k of keys) {
    for (const s of "AB") py.FS.writeFile(`/tmp/${k}_${s}.csv`, await (await fetch(`/data/${k}_${s}.csv`)).text());
    t = performance.now();
    await py.runPythonAsync(`run(load("/tmp/${k}_A.csv", "/tmp/${k}_B.csv"))`);
    out[k] = performance.now() - t;
  }
  return out;
}"""
ONELIST_JS = """async (lists) => {
  const out = {};
  let t = performance.now();
  const m = await import("/pkg/onelist_engine.js?fresh");
  await m.default();
  out.startup = performance.now() - t;
  const map = { first: 1, last: 2, email: 3, phone: 4, address: 5 };
  for (const [k, a, b] of lists) {
    t = performance.now();
    const s = new m.Session();
    s.load("a", a);
    s.load("b", b);
    JSON.parse(s.run(JSON.stringify([map, map])));
    out[k] = performance.now() - t;
    s.free();
  }
  return out;
}"""


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


def serve(folder):
    s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=str(folder)))
    threading.Thread(target=s.serve_forever, daemon=True).start()
    return f"http://127.0.0.1:{s.server_port}/"


def paths(k):
    return [str(HERE / f"data/{k}_{x}.csv") for x in "AB"]


def rows(k):
    return sum(len(pathlib.Path(p).read_text().splitlines()) - 1 for p in paths(k))


def table(title, splink, onelist):
    print(f"\n{title}\n{'':>14}{'Splink':>10}{'OneList':>10}{'ratio':>8}")
    for k in splink[0]:
        a, b = (statistics.median(r[k] for r in x) / 1000 for x in (splink, onelist))
        name = k if k == "startup" else f"{rows(k):,} rows"
        print(f"{name:>14}{a:>9.2f}s{b:>9.2f}s{a / max(b, 1e-3):>7.1f}x")


def browser(runs):
    splink, onelist = [], []
    texts = [[k, *(pathlib.Path(p).read_text() for p in paths(k))] for k in TIMED]
    with sync_playwright() as p:
        for _ in range(runs):
            for url, js, arg, out in ((serve(HERE) + "README.md", SPLINK_JS, TIMED, splink), (serve(ROOT / "dist"), ONELIST_JS, texts, onelist)):
                b = p.chromium.launch()
                page = b.new_page()
                # An empty page from the same address, so nothing else is running.
                page.route(url, lambda r: r.fulfill(body="<!doctype html>", content_type="text/html"))
                page.goto(url)
                out.append(page.evaluate(js, arg))
                b.close()
    table("In the browser", splink, onelist)


def native(runs):
    splink, onelist = [], []
    for i in range(runs + 1):
        r = {}
        for k in TIMED:
            t = time.perf_counter()
            run(load(*paths(k)))
            r[k] = (time.perf_counter() - t) * 1000
        if i:  # the first round is warm-up
            splink.append(r)
        onelist.append({k: float(re.search(r"\| (\d+) ms", score(k))[1]) for k in TIMED})
    table("Outside the browser (OneList's time leaves out reading the files)", splink, onelist)


def score(k, *flags):
    return subprocess.run([SCORE, *paths(k), *flags], capture_output=True, text=True, check=True).stdout


def agreement():
    print("\nConfident matches (99% or higher), with OneList's extra rules off")
    both = either = 0
    for k in AGREE:
        a = {tuple(sorted((x["unique_id_l"], x["unique_id_r"]))) for x in run(load(*paths(k)))[0] if x["match_probability"] >= 0.99 and bucket(x, 0.99) != "ignore"}
        b = set()
        for line in score(k, "--parity", "--pairs").split():
            i, j, p, _ = line.split(",")
            if float(p) >= 0.99:
                b.add((int(i), int(j)))
        both += len(a & b)
        either += len(a | b)
        print(f"{rows(k):>10,} rows: agree on {len(a & b)} of {len(a | b)}")
    print(f"     Total: agree on {both:,} of {either:,}")


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--runs", type=int, default=5)
    n = ap.parse_args().runs
    for need, how in ((HERE / ".cache/pyodide/pyodide.mjs", "./benchmark/setup.sh"), (ROOT / "dist/pkg", "./scripts/build.sh"), (SCORE, "cargo build --manifest-path engine/Cargo.toml --release --example score")):
        if not need.exists():
            sys.exit(f"Run this first: {how}")
    agreement()
    native(n)
    browser(n)
