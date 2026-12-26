"""Packs dist/ into one HTML file that works offline by double-clicking it."""
import base64, pathlib, re, subprocess, tempfile
root = pathlib.Path(__file__).resolve().parent.parent
d = root / "dist"
b64 = lambda p: base64.b64encode(p.read_bytes()).decode()
with tempfile.TemporaryDirectory() as t:
    subprocess.run(["wasm-bindgen", "--target", "no-modules", "--no-typescript", "--out-dir", t, root / "engine/target/wasm32-unknown-unknown/release/onelist_engine.wasm"], check=True)
    glue = (pathlib.Path(t) / "onelist_engine.js").read_text()
css = re.sub(r'url\("(fonts/[^"]+)"\)', lambda m: f'url("data:font/woff2;base64,{b64(d / m[1])}")', (d / "style.css").read_text())
app = (d / "app.js").read_text()
app = app.replace('import init, { Session } from "./pkg/onelist_engine.js";', "const { Session } = wasm_bindgen;", 1)
app = app.replace("const ready = init();", 'const ready = wasm_bindgen({ module_or_path: Uint8Array.from(atob(document.getElementById("engine").textContent), (c) => c.charCodeAt(0)) });', 1)
assert "import " not in app and "init()" not in app
html = (d / "index.html").read_text()
html = re.sub(r'content="default-src[^"]+"', "content=\"default-src 'none'; script-src 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'unsafe-inline'; font-src data:; img-src data:; form-action 'none'; base-uri 'none'\"", html)
html = html.replace('<link rel="stylesheet" href="style.css">', f"<style>{css}</style>").replace('<script type="module" src="app.js"></script>', "").replace('href="./"', 'href="#"')
data = "".join(f'<script type="text/plain" id="sample-{n}">{(d / f"sample/{n}.csv").read_text()}</script>' for n in ("donors", "volunteers"))
data += f'<script type="text/plain" id="engine">{b64(d / "pkg/onelist_engine_bg.wasm")}</script>'
html = html.replace("</body>", f"{data}<script>{glue}</script><script>(() => {{{app}}})();</script></body>")
(root / "OneList.html").write_text(html)
print("OneList.html", len(html) // 1024, "KB")
