//! Filtering, totals, the HTML report and the CSV files.

use crate::parse::{Amount, Claim, Date, Download};
use std::collections::BTreeMap;
use std::fmt::Write;

/// Sum of known amounts plus a count of claims whose amount was unavailable.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sum {
    pub cents: i64,
    pub unavailable: usize,
}

impl Sum {
    fn add(&mut self, a: Amount) {
        match a.cents() {
            Some(c) => self.cents += c,
            None => self.unavailable += 1,
        }
    }
}

/// The four claim-level totals.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totals {
    pub claims: usize,
    pub charged: Sum,
    pub approved: Sum,
    pub paid: Sum,
    pub may_be_billed: Sum,
}

impl Totals {
    fn add(&mut self, c: &Claim) {
        self.claims += 1;
        self.charged.add(c.charged);
        self.approved.add(c.approved);
        self.paid.add(c.paid);
        self.may_be_billed.add(c.may_be_billed);
    }
}

/// Claims in the chosen date range, sorted newest first, with totals.
#[derive(Debug, Clone, Default)]
pub struct Report<'a> {
    pub claims: Vec<&'a Claim>,
    pub total: Totals,
    pub by_year: BTreeMap<Option<u16>, Totals>,
    /// Sorted by "you may be billed", largest first.
    pub by_provider: Vec<(String, Totals)>,
    pub first: Option<Date>,
    pub last: Option<Date>,
    pub undated: usize,
}

/// Display name for a provider; Medicare often writes "No Information Available".
pub fn provider_name(c: &Claim) -> String {
    let p = c.provider.trim();
    if p.is_empty() || p.eq_ignore_ascii_case("no information available") {
        let npi = c
            .lines
            .iter()
            .map(|l| l.rendering_npi.trim())
            .find(|s| !s.is_empty());
        match npi {
            Some(n) => format!("(name not given, NPI {n})"),
            None => "(name not given)".to_string(),
        }
    } else {
        p.to_string()
    }
}

/// Builds the report. Claims with no date at all are kept, so nothing goes
/// missing silently; claims dated outside `from..=to` are left out.
pub fn build(dl: &Download, from: Option<Date>, to: Option<Date>) -> Report<'_> {
    let mut claims: Vec<&Claim> = dl
        .claims
        .iter()
        .filter(|c| match c.date() {
            None => true,
            Some(d) => from.is_none_or(|f| d >= f) && to.is_none_or(|t| d <= t),
        })
        .collect();
    // Newest first; undated at the end; ties by claim number for stable output.
    claims.sort_by(|a, b| {
        b.date()
            .cmp(&a.date())
            .then_with(|| a.number.cmp(&b.number))
    });

    let mut r = Report::default();
    let mut prov: BTreeMap<String, Totals> = BTreeMap::new();
    for c in &claims {
        r.total.add(c);
        r.by_year
            .entry(c.date().map(|d| d.year))
            .or_default()
            .add(c);
        prov.entry(provider_name(c)).or_default().add(c);
        match c.date() {
            Some(d) => {
                r.first = Some(r.first.map_or(d, |f| f.min(d)));
                r.last = Some(r.last.map_or(d, |l| l.max(d)));
            }
            None => r.undated += 1,
        }
    }
    let mut by_provider: Vec<(String, Totals)> = prov.into_iter().collect();
    by_provider.sort_by(|a, b| {
        b.1.may_be_billed
            .cents
            .cmp(&a.1.may_be_billed.cents)
            .then_with(|| a.0.cmp(&b.0))
    });
    r.by_provider = by_provider;
    r.claims = claims;
    r
}

/// `1234567` cents -> `$12,345.67`.
pub fn money(cents: i64) -> String {
    let neg = cents < 0;
    let c = cents.unsigned_abs();
    let whole = (c / 100).to_string();
    let mut grouped = String::new();
    for (i, ch) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    format!("{}${}.{:02}", if neg { "-" } else { "" }, grouped, c % 100)
}

fn amount_text(a: Amount) -> String {
    match a {
        Amount::Cents(c) => money(c),
        Amount::NotAvailable => "Not available".to_string(),
        Amount::Missing => "—".to_string(),
    }
}

fn sum_text(s: Sum) -> String {
    if s.unavailable > 0 {
        format!("{} (+{} not available)", money(s.cents), s.unavailable)
    } else {
        money(s.cents)
    }
}

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            _ => o.push(ch),
        }
    }
    o
}

fn date_text(d: Option<Date>) -> String {
    d.map_or_else(|| "no date".to_string(), |d| d.to_string())
}

fn totals_row(out: &mut String, label: &str, t: &Totals) {
    let _ = write!(
        out,
        "<tr><th scope=\"row\">{}</th><td>{}</td><td class=\"num\">{}</td>\
         <td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td></tr>",
        esc(label),
        t.claims,
        esc(&sum_text(t.charged)),
        esc(&sum_text(t.approved)),
        esc(&sum_text(t.paid)),
        esc(&sum_text(t.may_be_billed)),
    );
}

const TOTALS_HEAD: &str = "<thead><tr><th scope=\"col\">{}</th><th scope=\"col\">Claims</th>\
<th scope=\"col\">Amount charged</th><th scope=\"col\">Medicare approved</th>\
<th scope=\"col\">Medicare paid</th><th scope=\"col\">You may be billed</th></tr></thead>";

fn totals_head(first: &str) -> String {
    TOTALS_HEAD.replacen("{}", first, 1)
}

/// The report as an HTML fragment (safe to insert; all text is escaped).
pub fn html(r: &Report) -> String {
    let mut o = String::new();
    if r.claims.is_empty() {
        o.push_str(
            "<p class=\"warn\" role=\"alert\">No claims found. Check that this is the text \
             file from Medicare.gov “Download my data”, and that the date range includes \
             your claims.</p>",
        );
        return o;
    }
    let _ = write!(
        o,
        "<h2 id=\"summary\">Summary</h2><p><strong>{}</strong> claims, from {} to {}. \
         Medicare says you may be billed <strong>{}</strong> in total.</p>",
        r.total.claims,
        date_text(r.first),
        date_text(r.last),
        esc(&sum_text(r.total.may_be_billed)),
    );
    let na = r
        .claims
        .iter()
        .filter(|c| c.has_unavailable_amounts())
        .count();
    if na > 0 {
        let _ = write!(
            o,
            "<p class=\"warn\"><strong>{na}</strong> claim(s) show “Not available” for some \
             amounts. They are not counted in the totals. Check them on your Medicare Summary \
             Notice or on Medicare.gov. They are marked ⚠ below.</p>"
        );
    }
    if r.undated > 0 {
        let _ = write!(
            o,
            "<p class=\"warn\">{} claim(s) have no service date and are always included.</p>",
            r.undated
        );
    }
    o.push_str(
        "<p class=\"note\">“You may be billed” is the most the provider can bill you \
         before any Medigap or other insurance pays. Compare it with the provider's bill.</p>",
    );

    o.push_str("<h2 id=\"by-year\">By year</h2><div class=\"scroll\"><table>");
    o.push_str(&totals_head("Year"));
    o.push_str("<tbody>");
    for (y, t) in r.by_year.iter().rev() {
        let label = y.map_or_else(|| "No date".to_string(), |y| y.to_string());
        totals_row(&mut o, &label, t);
    }
    totals_row(&mut o, "All", &r.total);
    o.push_str("</tbody></table></div>");

    o.push_str("<h2 id=\"by-provider\">By provider</h2><div class=\"scroll\"><table>");
    o.push_str(&totals_head("Provider"));
    o.push_str("<tbody>");
    for (p, t) in &r.by_provider {
        totals_row(&mut o, p, t);
    }
    o.push_str("</tbody></table></div>");

    o.push_str(
        "<h2 id=\"claims\">Claims, newest first</h2><div class=\"scroll\"><table class=\"claims\">\
         <thead><tr><th scope=\"col\">Date</th><th scope=\"col\">Provider</th>\
         <th scope=\"col\">Type</th><th scope=\"col\">Charged</th>\
         <th scope=\"col\">Approved</th><th scope=\"col\">Medicare paid</th>\
         <th scope=\"col\">You may be billed</th><th scope=\"col\">Services</th>\
         <th scope=\"col\">Claim number</th></tr></thead><tbody>",
    );
    for c in &r.claims {
        let mark = if c.has_unavailable_amounts() {
            "⚠ "
        } else {
            ""
        };
        let _ = write!(
            o,
            "<tr><td>{}{}</td><td>{}</td><td>{}</td><td class=\"num\">{}</td>\
             <td class=\"num\">{}</td><td class=\"num\">{}</td><td class=\"num\"><strong>{}</strong></td>\
             <td>{}</td><td>{}</td></tr>",
            mark,
            date_text(c.date()),
            esc(&provider_name(c)),
            esc(&c.claim_type),
            esc(&amount_text(c.charged)),
            esc(&amount_text(c.approved)),
            esc(&amount_text(c.paid)),
            esc(&amount_text(c.may_be_billed)),
            esc(&c.services()),
            esc(&c.number),
        );
    }
    o.push_str("</tbody></table></div>");
    o
}

/// Quotes a CSV field and defuses spreadsheet formulas in text fields.
fn csv_text(s: &str) -> String {
    let s = s.trim();
    let s = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    format!("\"{}\"", s.replace('"', "\"\""))
}

fn csv_amount(a: Amount) -> String {
    match a {
        Amount::Cents(c) => {
            let sign = if c < 0 { "-" } else { "" };
            let c = c.unsigned_abs();
            format!("{sign}{}.{:02}", c / 100, c % 100)
        }
        Amount::NotAvailable => "\"Not available\"".to_string(),
        Amount::Missing => String::new(),
    }
}

fn csv_date(d: Option<Date>) -> String {
    d.map(|d| d.to_string()).unwrap_or_default()
}

/// One row per claim, with blank columns for tracking the provider's bill.
pub fn claims_csv(r: &Report) -> String {
    let mut o = String::from("\u{feff}");
    o.push_str(
        "Service start,Service end,Provider,Provider billing address,Claim type,\
         Amount charged,Medicare approved,Medicare paid,You may be billed,Services,\
         Diagnosis codes,Claim number,Bill amount,Amount I paid,Date paid,Notes\r\n",
    );
    for c in &r.claims {
        let _ = write!(
            o,
            "{},{},{},{},{},{},{},{},{},{},{},{},,,,\r\n",
            csv_date(c.start.or(c.date())),
            csv_date(c.end),
            csv_text(&provider_name(c)),
            csv_text(&c.billing_address),
            csv_text(&c.claim_type),
            csv_amount(c.charged),
            csv_amount(c.approved),
            csv_amount(c.paid),
            csv_amount(c.may_be_billed),
            csv_text(&c.services()),
            csv_text(&c.diagnoses.join(" ")),
            csv_text(&c.number),
        );
    }
    o
}

/// One row per service line.
pub fn lines_csv(r: &Report) -> String {
    let mut o = String::from("\u{feff}");
    o.push_str(
        "Claim number,Provider,Claim type,Line,Service from,Service to,Procedure,\
         Modifiers,Quantity,Submitted amount,Allowed amount,Non-covered,\
         Place of service,Type of service,Rendering provider NPI\r\n",
    );
    for c in &r.claims {
        let prov = provider_name(c);
        for l in &c.lines {
            let _ = write!(
                o,
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\r\n",
                csv_text(&c.number),
                csv_text(&prov),
                csv_text(&c.claim_type),
                csv_text(&l.number),
                csv_date(l.from),
                csv_date(l.to),
                csv_text(&l.procedure),
                csv_text(&l.modifiers.join("; ")),
                csv_text(&l.quantity),
                csv_amount(l.submitted),
                csv_amount(l.allowed),
                csv_amount(l.non_covered),
                csv_text(&l.place_of_service),
                csv_text(&l.type_of_service),
                csv_text(&l.rendering_npi),
            );
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_format() {
        assert_eq!(money(0), "$0.00");
        assert_eq!(money(5), "$0.05");
        assert_eq!(money(102250), "$1,022.50");
        assert_eq!(money(123456789), "$1,234,567.89");
        assert_eq!(money(-310), "-$3.10");
    }

    #[test]
    fn csv_quoting() {
        assert_eq!(csv_text("a \"b\", c"), "\"a \"\"b\"\", c\"");
        assert_eq!(csv_text("=HYPERLINK(1)"), "\"'=HYPERLINK(1)\"");
        assert_eq!(csv_amount(Amount::Cents(-5)), "-0.05");
        assert_eq!(csv_amount(Amount::Missing), "");
    }

    #[test]
    fn html_escapes() {
        assert_eq!(esc("<b>&\"'"), "&lt;b&gt;&amp;&quot;&#39;");
    }

    #[test]
    fn empty_report_says_so() {
        let dl = Download::default();
        let r = build(&dl, None, None);
        assert!(html(&r).contains("No claims found"));
        assert_eq!(claims_csv(&r).lines().count(), 1);
    }
}
