//! Turns the Medicare.gov "Download my data" text file into a claims
//! spreadsheet. All logic is plain Rust; the `wasm` functions below are a
//! thin layer for the web page.

pub mod parse;
pub mod report;

pub use parse::{Amount, Claim, ClaimLine, Date, Download, parse};

use wasm_bindgen::prelude::wasm_bindgen;

fn opt_date(s: &str) -> Option<Date> {
    if s.trim().is_empty() {
        None
    } else {
        Date::parse(s)
    }
}

/// HTML report for the file text, limited to `from..=to` (YYYY-MM-DD or empty).
pub fn report_html(text: &str, from: &str, to: &str) -> String {
    let dl = parse(text);
    report::html(&report::build(&dl, opt_date(from), opt_date(to)))
}

/// Claims CSV for the file text, limited to `from..=to`.
pub fn report_claims_csv(text: &str, from: &str, to: &str) -> String {
    let dl = parse(text);
    report::claims_csv(&report::build(&dl, opt_date(from), opt_date(to)))
}

/// Service-lines CSV for the file text, limited to `from..=to`.
pub fn report_lines_csv(text: &str, from: &str, to: &str) -> String {
    let dl = parse(text);
    report::lines_csv(&report::build(&dl, opt_date(from), opt_date(to)))
}

#[wasm_bindgen]
pub fn html_report(text: &str, from: &str, to: &str) -> String {
    report_html(text, from, to)
}

#[wasm_bindgen]
pub fn claims_csv(text: &str, from: &str, to: &str) -> String {
    report_claims_csv(text, from, to)
}

#[wasm_bindgen]
pub fn lines_csv(text: &str, from: &str, to: &str) -> String {
    report_lines_csv(text, from, to)
}
