"""End-to-end check. Usage: python scripts/browser_test.py [path-to-html]   (needs playwright; build first)"""
import csv, io, json, pathlib, subprocess, sys, time
from playwright.sync_api import sync_playwright
root = pathlib.Path(__file__).resolve().parent.parent
single = len(sys.argv) > 1
shots = root / "shots"; shots.mkdir(exist_ok=True)
srv = None if single else subprocess.Popen([sys.executable, "-m", "http.server", "8124", "--bind", "127.0.0.1", "-d", str(root / "dist")], stdout=-3, stderr=-3)
time.sleep(1)
url = pathlib.Path(sys.argv[1]).resolve().as_uri() if single else "http://127.0.0.1:8124/"
rd = lambda p: list(csv.reader(io.StringIO(pathlib.Path(p).read_text("utf-8-sig"))))
try:
    with sync_playwright() as p:
        b = p.chromium.launch()
        for w, h in ((1200, 900), (390, 844)):
            pg = b.new_page(viewport=dict(width=w, height=h)); errs = []; ext = []
            pg.on("console", lambda m: errs.append(m.text) if m.type == "error" else None); pg.on("pageerror", lambda e: errs.append(str(e)))
            pg.on("request", lambda r: ext.append(r.url) if r.url.startswith("http") and "127.0.0.1" not in r.url else None)
            pg.on("dialog", lambda d: d.accept())
            shot = lambda n: (pg.wait_for_timeout(150), pg.screenshot(path=shots / f"{w}-{n}.png"))
            fits = lambda: pg.evaluate("document.documentElement.scrollWidth <= innerWidth")
            pg.goto(url); pg.wait_for_timeout(500); shot("1start"); assert fits()
            pg.click("#sample"); pg.wait_for_selector("#columns:not([hidden])"); shot("2columns"); assert fits()
            pg.click("#find"); pg.wait_for_selector("#review:not([hidden])"); shot("3review"); assert fits()
            total = int(pg.inner_text("#tab1").split("(")[1][:-1]); print(w, pg.inner_text("#reviewTitle"), "|", pg.inner_text("#reviewLead"))
            if total > 2:
                pg.keyboard.press("s"); pg.keyboard.press("d"); pg.keyboard.press("u")
                assert int(pg.inner_text("#tab1").split("(")[1][:-1]) == total - 1
                for _ in range(total + 1): pg.click("text=Skip for now")
                assert int(pg.inner_text("#tab1").split("(")[1][:-1]) == total - 1
            pg.click("#tab0"); shot("4combined"); assert fits()
            pg.click(".row button >> nth=0"); assert pg.inner_text(".row button >> nth=0") == "Undo"
            pg.click(".row button >> nth=0")
            pg.click("#tab2"); shot("5household"); assert fits()
            pg.click("#finish"); pg.wait_for_selector("#done:not([hidden])"); shot("6done"); assert fits()
            print("  ", pg.inner_text("#doneTitle"), "|", pg.inner_text("#doneLead"))
            with pg.expect_download() as d: pg.click("#getClean")
            clean = rd(d.value.path())
            with pg.expect_download() as d: pg.click("#getAudit")
            audit = rd(d.value.path())
            n = len(clean[0]); assert all(len(r) == n for r in clean)
            combined = sum(int(r[clean[0].index("Rows combined")]) for r in clean[1:]); assert combined == len(audit) - 1, (combined, len(audit))
            print("   clean", len(clean) - 1, "audit", len(audit) - 1, "columns", clean[0]); print("   e.g.", next(r for r in clean[1:] if r[clean[0].index("Other values")]))
            print("   errors", errs, "outside requests", ext); assert not errs and not ext
            pg.close()
        # Awkward files
        pg = b.new_page(); pg.on("dialog", lambda d: d.accept()); pg.goto(url)
        up = lambda s, name, data: (pg.set_input_files("#file" + s, dict(name=name, mimeType="text/csv", buffer=data)), pg.wait_for_timeout(100))
        up("A", "people.xlsx", b"PK"); print("xlsx:", pg.inner_text("#error"))
        up("A", "empty.csv", b"Name,Email\n"); pg.click("#toColumns"); pg.wait_for_timeout(200); print("empty:", pg.inner_text("#error"))
        up("A", "latin.csv", "Name;Email\nJosé <img src=x onerror=alert(1)>;j@example.org\nJose;j@example.org\n".encode("cp1252"))
        pg.click("#toColumns"); pg.wait_for_selector("#columns:not([hidden])"); pg.click("#find"); pg.wait_for_selector("#review:not([hidden])")
        assert pg.locator("#panel img").count() == 0; print("one list, latin-1, markup:", pg.inner_text("#reviewTitle"), "|", pg.inner_text("#panel")[:120].replace("\n", " "))
        if not single:
            t = pg.evaluate("(async()=>{const t=performance.now();const m=await import('./pkg/onelist_engine.js?x');await m.default();return performance.now()-t})()"); print("engine load ms", round(t))
        b.close(); print("PASS")
finally:
    if srv: srv.terminate()
