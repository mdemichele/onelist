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

Tests: `cargo test --release --manifest-path engine/Cargo.toml`, and `python3 scripts/browser_test.py` after a build.

## How matching works

The engine is a small Rust version of the Fellegi-Sunter model, the method [Splink](https://github.com/moj-analytical-services/splink) uses. It is not Splink and has no connection to the UK Ministry of Justice. With this project's extra rules switched off, it agreed with Splink 5.0.0 on 99% or more of confident matches on each of four test lists.

Accuracy on made-up lists with known answers:

| Rows | Automatic merges that were right | Duplicates merged automatically | Pairs to review | Duplicates found after a perfect review |
|---|---|---|---|---|
| about 200 | 98-100% | 73-77% | 11-15 | 96-100% |
| about 900 | 97-100% | 75-83% | 72-101 | 96-100% |
| about 5,200 | 98-99% | 81-83% | 392-434 | 93-94% |
| about 25,800 | 97% | 82% | 620 | 89% |

These lists are synthetic, with few distinct names, and were used while tuning. **Real lists will score differently.** The match weights (`M` in `model.rs`) are hand-set starting values.

## Known limits

- CSV only; no Excel files yet.
- Nicknames and address abbreviations are English and US-centred. Phones compare on their last 10 digits.
- Reloading the page loses review decisions.

## License

MIT. The font, Atkinson Hyperlegible Next, has its own license in `site/fonts/LICENSE.txt`.
