use medicare_claims_sheet::report::{self, money};
use medicare_claims_sheet::{Amount, Date, parse, report_claims_csv, report_html};

const SAMPLE: &str = include_str!("fixtures/sample_download.txt");

#[test]
fn finds_every_claim_and_line() {
    let dl = parse(SAMPLE);
    assert_eq!(dl.claims.len(), 5);
    let lines: usize = dl.claims.iter().map(|c| c.lines.len()).sum();
    assert_eq!(lines, 6);
    assert_eq!(
        dl.produced.as_deref(),
        Some("Produced by the Blue Button (v2.0)")
    );
}

#[test]
fn claim_fields() {
    let dl = parse(SAMPLE);
    let c = &dl.claims[0];
    assert_eq!(c.number, "26073000111");
    assert_eq!(c.provider, "SMITH FAMILY CLINIC");
    assert_eq!(c.billing_address, "1 MAIN ST SPRINGFIELD, IL 62701");
    assert_eq!(c.start, Date::parse("03/14/2026"));
    assert_eq!(c.charged, Amount::Cents(25000));
    assert_eq!(c.approved, Amount::Cents(12050));
    assert_eq!(c.paid, Amount::Cents(9640));
    assert_eq!(c.may_be_billed, Amount::Cents(2410));
    assert_eq!(c.claim_type, "PartB");
    assert_eq!(c.diagnoses, vec!["I10", "E119"]);
    assert_eq!(c.lines.len(), 2);
    let l = &c.lines[1];
    assert_eq!(l.number, "2");
    assert!(l.procedure.starts_with("36415 - Collection"));
    assert_eq!(l.submitted, Amount::Cents(7000));
    assert_eq!(l.allowed, Amount::Cents(2500));
    assert_eq!(l.non_covered, Amount::Cents(4500));
    assert_eq!(l.rendering_npi, "1234567893");
    assert!(l.other.is_empty(), "unexpected fields: {:?}", l.other);
    assert!(c.other.is_empty(), "unexpected fields: {:?}", c.other);

    let dme = &dl.claims[1];
    assert_eq!(dme.lines[0].modifiers.len(), 2);
    let hosp = &dl.claims[3];
    assert_eq!(hosp.charged, Amount::Cents(102250));
    assert_eq!(hosp.end, Date::parse("11/21/2025"));
}

#[test]
fn not_available_is_never_zero() {
    let dl = parse(SAMPLE);
    let na = &dl.claims[2];
    assert_eq!(na.may_be_billed, Amount::NotAvailable);
    assert!(na.has_unavailable_amounts());
    let r = report::build(&dl, None, None);
    assert_eq!(r.total.claims, 5);
    // Hand sums of the four claims that have amounts.
    assert_eq!(r.total.charged.cents, 149750);
    assert_eq!(r.total.approved.cents, 105536);
    assert_eq!(r.total.paid.cents, 84428);
    assert_eq!(r.total.may_be_billed.cents, 21108);
    assert_eq!(r.total.may_be_billed.unavailable, 1);
}

#[test]
fn grouped_by_year_and_provider() {
    let dl = parse(SAMPLE);
    let r = report::build(&dl, None, None);
    assert_eq!(r.by_year[&Some(2026)].claims, 3);
    assert_eq!(r.by_year[&Some(2025)].claims, 2);
    assert_eq!(r.by_year[&Some(2025)].may_be_billed.cents, 16847);
    // Largest "may be billed" first.
    assert_eq!(r.by_provider[0].0, "COUNTY GENERAL HOSPITAL");
    let smith = r
        .by_provider
        .iter()
        .find(|(p, _)| p == "SMITH FAMILY CLINIC")
        .unwrap();
    assert_eq!(smith.1.claims, 2);
    assert_eq!(smith.1.may_be_billed.cents, 3610);
    assert!(
        r.by_provider
            .iter()
            .any(|(p, _)| p == "(name not given, NPI 1234567893)")
    );
}

#[test]
fn sorted_newest_first_and_filtered() {
    let dl = parse(SAMPLE);
    let r = report::build(&dl, None, None);
    let dates: Vec<String> = r
        .claims
        .iter()
        .map(|c| c.date().unwrap().to_string())
        .collect();
    assert_eq!(
        dates,
        vec![
            "2026-03-14",
            "2026-02-01",
            "2026-01-05",
            "2025-12-02",
            "2025-11-20"
        ]
    );
    let r = report::build(&dl, Date::parse("2026-01-01"), Date::parse("2026-02-28"));
    assert_eq!(r.claims.len(), 2);
    assert_eq!(money(r.total.may_be_billed.cents), "$18.51");
}

#[test]
fn csv_has_one_row_per_claim() {
    let csv = report_claims_csv(SAMPLE, "", "");
    let rows: Vec<&str> = csv.lines().collect();
    assert_eq!(rows.len(), 6);
    assert!(rows[0].starts_with("\u{feff}Service start,"));
    assert!(rows[1].starts_with("2026-03-14,2026-03-14,\"SMITH FAMILY CLINIC\""));
    assert!(rows[1].contains(",250.00,120.50,96.40,24.10,"));
    assert!(rows[3].contains("\"Not available\""));
    assert!(rows[5].contains("1022.50"));
    let lines = medicare_claims_sheet::report_lines_csv(SAMPLE, "", "");
    assert_eq!(lines.lines().count(), 7);
}

#[test]
fn html_report_mentions_totals_and_warning() {
    let h = report_html(SAMPLE, "", "");
    assert!(h.contains("<strong>5</strong> claims"));
    assert!(h.contains("$211.08"));
    assert!(h.contains("Not available"));
    assert!(h.contains("COUNTY GENERAL HOSPITAL"));
}

#[test]
fn parsing_twice_is_identical() {
    assert_eq!(parse(SAMPLE), parse(SAMPLE));
    let lf = SAMPLE.replace("\r\n", "\n");
    assert_eq!(parse(&lf), parse(SAMPLE));
}

#[test]
fn garbage_input_finds_nothing() {
    assert!(
        parse("hello world\nthis: is not a claim\n")
            .claims
            .is_empty()
    );
    assert!(report_html("", "", "").contains("No claims found"));
}

#[test]
fn large_file_is_fast() {
    // About 300 claims, like a 165-page download.
    let body: String = (0..60).map(|_| SAMPLE).collect::<Vec<_>>().join("\n");
    let t = std::time::Instant::now();
    let dl = parse(&body);
    let _ = report::claims_csv(&report::build(&dl, None, None));
    assert_eq!(dl.claims.len(), 300);
    assert!(t.elapsed().as_secs() < 2);
}

#[test]
fn summary_total_never_hides_unavailable_amounts() {
    // Every amount "Not Available": the headline must not read as a plain $0.00.
    let text = "------\nClaim Summary\n------\nClaim Number: 1\nProvider: A\n\
                Service Start Date: 01/05/2026\nYou May be Billed: * Not Available *\n";
    let h = report_html(text, "", "");
    assert!(
        !h.contains("<strong>$0.00</strong> in total"),
        "headline treats unavailable as $0: {h}"
    );
    assert!(h.contains("not available"));
}

#[test]
fn disclaimer_section_after_claims_is_not_a_claim_section() {
    // "Disclaimer" contains the letters "claim"; it must still end the claim.
    let text = "------\nClaim Summary\n------\nClaim Number: 1\nProvider: A\n\
                ------\nDisclaimer\n------\nNote: informational only\n\
                Effective Date: 01/01/2020\n";
    let dl = parse(text);
    assert_eq!(dl.claims.len(), 1);
    assert!(dl.claims[0].other.is_empty(), "{:?}", dl.claims[0].other);
    assert_eq!(dl.claims[0].date(), None);
}
