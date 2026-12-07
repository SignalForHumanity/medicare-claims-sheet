# Medicare claims sheet

**Use it:** https://signalforhumanity.github.io/medicare-claims-sheet/

A web page that turns the claims file you download from Medicare.gov
("Download my data", a plain-text file) into a claims table with totals by
year and by provider, plus CSV files you can sort in Excel or Google Sheets. It shows what each doctor,
hospital or supplier **may still bill** you, so you can check their bills.

Your file is read in your browser and never uploaded.

## The problem

On Original Medicare, every provider sends their own bill. To know whether
to pay it, you compare it with what Medicare approved and paid and with the
"You may be billed" amount. Medicare.gov shows claims one at a time. Its
bulk download is a long text file (100+ pages for someone with many
appointments) that spreadsheets can't split into columns. People retype it
by hand, pay for a bill-tracking service, or give a third-party app access
to their claims.

See [PROBLEM.md](PROBLEM.md) for the sources, the existing options, and why
this was built.

## Who it is for

- Older adults on Original Medicare who handle their own bills, including
  people who live alone.
- Family members and friends who help them, often from far away.
- SHIP counselors and Senior Medicare Patrol volunteers who help people read
  their claims.

## How to use it

1. Log in at medicare.gov and download your claims with **Download my
   data** as a text (.txt) file.
2. Open https://signalforhumanity.github.io/medicare-claims-sheet/ and
   choose the file.
3. Optionally pick a date range (for example, this year).
4. Read the summary, the totals by year and by provider, and the claim list.
   Claims whose amounts Medicare shows as "Not available" are marked ⚠ and
   left out of the totals.
5. Download:
   - **claims CSV**: one row per claim (dates, provider, type, charged,
     approved, Medicare paid, you may be billed, services, diagnosis codes,
     claim number), plus empty columns *Bill amount*, *Amount I paid*,
     *Date paid* and *Notes* for tracking bills;
   - **service lines CSV**: one row per procedure, with submitted, allowed
     and non-covered amounts.

It runs on phones and computers in any modern browser, and offline once
loaded.

## Data source

Only the file you give it: Medicare.gov's "Download my data" export in the
Blue Button text format (`Field: value` lines in sections such as
`Claim Summary` and `Claim Lines for Claim Number:`). Nothing is fetched
from the internet.

## Limitations

- It does not give advice. It does not say whether a bill is correct or what
  Medigap or other insurance will pay. For help, contact your State Health
  Insurance Assistance Program (SHIP) or 1-800-MEDICARE.
- "You may be billed" is what Medicare reports *before* any supplemental
  insurance. If you have Medigap, your share may be lower.
- Medicare Advantage members: Medicare's file only holds drug claims. The
  page tries to list them, but it has only been tested on Original Medicare
  (Part A/B and equipment) claims; the plan's own records are needed for the rest.
- Medicare sometimes writes `* Not Available *` instead of amounts. Those
  claims are flagged and never counted as $0.
- If Medicare.gov changes the file format, fields it doesn't know are kept
  but may not get their own column. Please open an issue with a redacted
  excerpt.
- The test fixture is synthetic. The parser was also checked against CMS's
  published Blue Button sample file (8 claims, 15 service lines).
- When Medicare writes "No Information Available" for the provider and gives
  no NPI, those claims are grouped together as "(name not given)" in the
  provider totals, even if they came from different providers.
- Excel may show long claim numbers in scientific notation (for example
  1.11222E+13). Format that column as text, or use Google Sheets.

## Build from source

Logic is in plain Rust (`src/parse.rs`, `src/report.rs`) with native tests;
`src/lib.rs` has a thin `wasm-bindgen` layer used by `web/app.js`.

```sh
cargo test
# web page (needs the wasm32-unknown-unknown target and wasm-bindgen-cli 0.2.130)
cargo build --lib --release --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir docs/pkg \
  target/wasm32-unknown-unknown/release/medicare_claims_sheet.wasm
cp -R web/. docs/
# then serve docs/ with any static file server
```

Source: https://github.com/SignalForHumanity/medicare-claims-sheet

## License

MIT OR Apache-2.0, at your option. See [LICENSE-MIT](LICENSE-MIT) and
[LICENSE-APACHE](LICENSE-APACHE).

Not made by or affiliated with Medicare or CMS.
