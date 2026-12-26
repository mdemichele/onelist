# OneList

Combine two contact lists into one, with each person listed once. It runs entirely in the browser: files are never uploaded, and there is no server.

It handles nicknames, typos, changed emails and different phone or address formats. Relatives who share a home stay separate and get a shared household number. Anything uncertain goes to a person to decide.

## Put it online for free

1. Create a **public** GitHub repository and push this folder to its `main` branch.
2. In the repository, open **Settings > Pages** and set **Source** to **GitHub Actions**.
3. Open the **Actions** tab and run "Test and publish" again if the first run finished before step 2.

The site appears at `https://<your-username>.github.io/<repository-name>/`. Every push to `main` tests and republishes it.

## Run it on your computer

    rustup target add wasm32-unknown-unknown
    cargo install wasm-bindgen-cli --version 0.2.131 --locked
    ./scripts/build.sh
    python3 -m http.server -d dist 8000

`python3 scripts/single_file.py` packs the built site into `OneList.html`, which works offline.

## How it's laid out

| Path | What it is |
|---|---|
| `engine/src/clean.rs` | Tidies names, emails, phones and addresses; nickname list |
| `engine/src/model.rs` | Scores pairs, sorts them into merge / review / household, groups people |
| `engine/src/lib.rs` | Reads and writes CSVs; the functions the page calls |
| `site/` | The page: plain HTML, CSS and JavaScript |
| `scripts/browser_test.py` | Clicks through the whole flow in a real browser |
| `benchmark/` | Times this engine against Splink and checks they agree |

Tests: `cargo test --release --manifest-path engine/Cargo.toml`, and `python3 scripts/browser_test.py` after a build.

## How matching works

The engine is a small Rust version of the Fellegi-Sunter model, the method [Splink](https://github.com/moj-analytical-services/splink) uses. It compares names, emails, phones and addresses, and weighs each agreement by how often it would happen by chance in your lists.

Accuracy on made-up lists with known answers:

| Rows | Automatic merges that were right | Duplicates merged automatically | Pairs to review | Duplicates found after a perfect review |
|---|---|---|---|---|
| about 200 | 98-100% | 73-77% | 11-15 | 96-100% |
| about 900 | 97-100% | 75-83% | 72-101 | 96-100% |
| about 5,200 | 98-99% | 81-83% | 392-434 | 93-94% |
| about 25,800 | 97% | 82% | 620 | 89% |

These lists are synthetic, with few distinct names, and were used while tuning. **Real lists will score differently.** The match weights (`M` in `model.rs`) are hand-set starting values.

## Compared with Splink

[Splink](https://github.com/moj-analytical-services/splink) is an excellent open source Python library for record linkage from the UK Ministry of Justice. OneList uses the same statistical method, rewritten in Rust for one job: contact lists in a web page. It contains no Splink code and isn't affiliated with the Ministry.

**In the browser, OneList is about 6 to 22 times faster at matching, and its engine is about 65 times smaller.**

| In the browser | Splink 5.0.0 (Python via Pyodide) | OneList | Difference |
|---|---|---|---|
| Engine size, uncompressed | 35 MB | 0.55 MB | 65x smaller |
| Startup, not counting download | 10.7 s | under 0.1 s | over 100x faster |
| Match 895 rows | 6.2 s | 0.28 s | 22x faster |
| Match 5,176 rows | 4.9 s | 0.77 s | 6x faster |
| Match 25,815 rows | 8.1 s | 1.1 s | 7x faster |

Splink's 895-row time includes some first-run warm-up, because it ran first in each session.

**Outside the browser, the gap mostly disappears.** Splink's heavy work runs in DuckDB, which is already fast:

| Running natively | Splink 5.0.0 | OneList |
|---|---|---|
| Match 895 rows | 0.44 s | 0.19 s |
| Match 5,176 rows | 0.66 s | 0.57 s |
| Match 25,815 rows | 1.2 s | 1.1 s |

**Same answers.** With OneList's extra rules switched off and both tools using the same settings, they agreed on 1,979 of 1,982 confident matches (99% or higher) across four test lists. The extra rules then hold back look-alike relatives, neighbours and similar emails for a person to check.

**Choose Splink instead** if you have very large datasets, records that aren't contacts, or a need to train and tune your own model. It also runs on Spark and other databases.

<details>
<summary>How this was measured</summary>

Median of 5 runs on a 2-core 2.3 GHz Intel Xeon in headless Chromium, with a fresh browser each time and all files served locally. Native Splink had one warm-up run first. Times cover reading the lists, cleaning them and scoring pairs, except native OneList, which leaves out reading the files. The lists are synthetic. Splink used the settings written for this project's prototype (fixed match weights, five blocking rules, one million sampled pairs), so a different setup could be faster or slower.

To run it yourself, see [`benchmark/`](benchmark/README.md).

</details>

## Known limits

- CSV only; no Excel files yet.
- Nicknames and address abbreviations are English and US-centred. Phones compare on their last 10 digits.
- Reloading the page loses review decisions.

## License

MIT. The font, Atkinson Hyperlegible Next, has its own license in `site/fonts/LICENSE.txt`.
