//! Parser for the plain-text file Medicare.gov gives you under
//! "Download my data" (the Blue Button text format).
//!
//! The file is a series of sections. Each section starts with a dashed
//! separator line followed by a title line ("Demographic", "Plans",
//! "Claim Summary", ...). Inside a section, data is written as
//! `Field: value` lines with blank lines between them. Claims start with a
//! `Claim Number:` line; their service lines follow a
//! `Claim Lines for Claim Number:` heading and each starts with
//! `Line number:`.

use std::fmt;

/// A calendar date as written in the file (MM/DD/YYYY).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl Date {
    /// Parses `MM/DD/YYYY` (Medicare's form) or `YYYY-MM-DD` (HTML date inputs).
    pub fn parse(s: &str) -> Option<Date> {
        let s = s.trim();
        let (y, m, d) = if let Some((a, rest)) = s.split_once('/') {
            let (b, c) = rest.split_once('/')?;
            (c, a, b)
        } else {
            let mut it = s.splitn(3, '-');
            (it.next()?, it.next()?, it.next()?)
        };
        let year: u16 = y.trim().parse().ok()?;
        let month: u8 = m.trim().parse().ok()?;
        let day: u8 = d.trim().parse().ok()?;
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) || year < 1900 {
            return None;
        }
        Some(Date { year, month, day })
    }
}

impl fmt::Display for Date {
    /// ISO form, which sorts correctly and which spreadsheets read as a date.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// A dollar amount field. Medicare writes `* Not Available *` when it has no
/// figure; that must never be counted as zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Amount {
    /// Whole cents.
    Cents(i64),
    /// The file says "Not Available".
    NotAvailable,
    /// The field is absent or empty.
    #[default]
    Missing,
}

impl Amount {
    pub fn parse(s: &str) -> Amount {
        let t = s.trim();
        if t.is_empty() {
            return Amount::Missing;
        }
        if t.to_ascii_lowercase().contains("not available") {
            return Amount::NotAvailable;
        }
        match parse_cents(t) {
            Some(c) => Amount::Cents(c),
            None => Amount::NotAvailable,
        }
    }

    pub fn cents(self) -> Option<i64> {
        match self {
            Amount::Cents(c) => Some(c),
            _ => None,
        }
    }
}

fn parse_cents(s: &str) -> Option<i64> {
    let mut neg = false;
    let mut t = s.trim();
    if let Some(r) = t.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
        neg = true;
        t = r.trim();
    }
    if let Some(r) = t.strip_prefix('-') {
        neg = !neg;
        t = r.trim();
    }
    let t = t.trim_start_matches('$').trim();
    let t: String = t.chars().filter(|c| *c != ',').collect();
    if t.is_empty() {
        return None;
    }
    let (whole, frac) = match t.split_once('.') {
        Some((w, f)) => (w, f),
        None => (t.as_str(), ""),
    };
    if !whole.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if frac.len() > 2 || (whole.is_empty() && frac.is_empty()) {
        return None;
    }
    let w: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let f: i64 = match frac.len() {
        0 => 0,
        1 => frac.parse::<i64>().ok()? * 10,
        _ => frac.parse().ok()?,
    };
    let c = w.checked_mul(100)?.checked_add(f)?;
    Some(if neg { -c } else { c })
}

/// One service line of a claim.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClaimLine {
    pub number: String,
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub procedure: String,
    pub modifiers: Vec<String>,
    pub quantity: String,
    pub submitted: Amount,
    pub allowed: Amount,
    pub non_covered: Amount,
    pub place_of_service: String,
    pub type_of_service: String,
    pub rendering_provider: String,
    pub rendering_npi: String,
    /// Fields this parser does not know, kept in file order.
    pub other: Vec<(String, String)>,
}

/// One claim from the "Claim Summary" part of the file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Claim {
    pub number: String,
    pub provider: String,
    pub billing_address: String,
    pub start: Option<Date>,
    pub end: Option<Date>,
    pub charged: Amount,
    pub approved: Amount,
    pub paid: Amount,
    pub may_be_billed: Amount,
    pub claim_type: String,
    pub diagnoses: Vec<String>,
    pub lines: Vec<ClaimLine>,
    /// Fields this parser does not know (for example drug claim fields),
    /// kept in file order.
    pub other: Vec<(String, String)>,
}

impl Claim {
    /// True when any of the four summary amounts is "Not Available" or missing.
    pub fn has_unavailable_amounts(&self) -> bool {
        [self.charged, self.approved, self.paid, self.may_be_billed]
            .iter()
            .any(|a| a.cents().is_none())
    }

    /// The date used for sorting and filtering: the service start date, or
    /// the end date, or the first dated service line.
    pub fn date(&self) -> Option<Date> {
        self.start
            .or(self.end)
            .or_else(|| self.lines.iter().find_map(|l| l.from.or(l.to)))
    }

    /// A short description of what was done, from the service lines.
    pub fn services(&self) -> String {
        let mut out: Vec<String> = Vec::new();
        for l in &self.lines {
            let p = l.procedure.trim();
            if !p.is_empty() && !out.iter().any(|o| o == p) {
                out.push(p.to_string());
            }
        }
        if out.is_empty() {
            // Drug or other claims without service lines: show any field
            // that looks like a description.
            for (k, v) in &self.other {
                let kl = k.to_ascii_lowercase();
                if (kl.contains("drug") || kl.contains("description") || kl.contains("service"))
                    && !v.trim().is_empty()
                {
                    out.push(v.trim().to_string());
                }
            }
        }
        out.join("; ")
    }
}

/// Everything the parser found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Download {
    pub claims: Vec<Claim>,
    /// The "Produced by" timestamp line under the header, if present.
    pub produced: Option<String>,
}

fn is_separator(line: &str) -> bool {
    let t = line.trim();
    t.len() >= 5 && t.chars().all(|c| c == '-')
}

fn split_field(line: &str) -> Option<(String, String)> {
    let (k, v) = line.split_once(':')?;
    let k = k.trim();
    if k.is_empty() || k.len() > 80 {
        return None;
    }
    Some((k.to_string(), v.trim().to_string()))
}

fn norm(key: &str) -> String {
    key.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase()
}

#[derive(PartialEq)]
enum Mode {
    Outside,
    ClaimSection,
}

/// Parses the whole text of a Medicare.gov download.
pub fn parse(text: &str) -> Download {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut dl = Download::default();
    let mut mode = Mode::Outside;
    let mut after_sep = false;
    let mut current: Option<Claim> = None;
    let mut in_lines = false;
    let mut line_cur: Option<ClaimLine> = None;

    let finish_line = |claim: &mut Option<Claim>, lc: &mut Option<ClaimLine>| {
        if let (Some(c), Some(l)) = (claim.as_mut(), lc.take()) {
            c.lines.push(l);
        }
    };

    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if is_separator(t) {
            after_sep = true;
            continue;
        }
        let was_after_sep = after_sep;
        after_sep = false;

        if dl.produced.is_none() && t.starts_with("Produced by") {
            dl.produced = Some(t.to_string());
            continue;
        }

        let lower = t.to_ascii_lowercase();
        if lower.starts_with("claim lines for claim number") {
            mode = Mode::ClaimSection;
            finish_line(&mut current, &mut line_cur);
            in_lines = true;
            continue;
        }

        let field = split_field(t);

        // A title line right after a separator starts a new section.
        if was_after_sep && field.is_none() {
            finish_line(&mut current, &mut line_cur);
            in_lines = false;
            let is_claim_title = lower
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|w| w == "claim" || w == "claims");
            if is_claim_title {
                mode = Mode::ClaimSection;
            } else {
                mode = Mode::Outside;
                if let Some(c) = current.take() {
                    dl.claims.push(c);
                }
            }
            continue;
        }

        let Some((key, value)) = field else {
            continue;
        };
        let k = norm(&key);

        if k == "claimnumber" {
            finish_line(&mut current, &mut line_cur);
            if let Some(c) = current.take() {
                dl.claims.push(c);
            }
            mode = Mode::ClaimSection;
            in_lines = false;
            current = Some(Claim {
                number: value,
                ..Claim::default()
            });
            continue;
        }

        if mode != Mode::ClaimSection {
            continue;
        }
        let Some(claim) = current.as_mut() else {
            continue;
        };

        if k == "source" {
            continue;
        }

        if in_lines {
            if k == "linenumber" {
                finish_line(&mut current, &mut line_cur);
                line_cur = Some(ClaimLine {
                    number: value,
                    ..ClaimLine::default()
                });
                continue;
            }
            let l = line_cur.get_or_insert_with(ClaimLine::default);
            match k.as_str() {
                "dateofservicefrom" => l.from = Date::parse(&value),
                "dateofserviceto" => l.to = Date::parse(&value),
                "procedurecodedescription" => l.procedure = value,
                "quantitybilledunits" => l.quantity = value,
                "submittedamountcharges" => l.submitted = Amount::parse(&value),
                "allowedamount" => l.allowed = Amount::parse(&value),
                "noncovered" => l.non_covered = Amount::parse(&value),
                "placeofservicedescription" => l.place_of_service = value,
                "typeofservicedescription" => l.type_of_service = value,
                "renderingproviderno" => l.rendering_provider = value,
                "renderingprovidernpi" => l.rendering_npi = value,
                _ if k.starts_with("modifier") => {
                    if !value.is_empty() {
                        l.modifiers.push(value);
                    }
                }
                _ => l.other.push((key, value)),
            }
            continue;
        }

        match k.as_str() {
            "provider" => claim.provider = value,
            "providerbillingaddress" => claim.billing_address = value,
            "servicestartdate" => claim.start = Date::parse(&value),
            "serviceenddate" => claim.end = Date::parse(&value),
            "amountcharged" => claim.charged = Amount::parse(&value),
            "medicareapproved" => claim.approved = Amount::parse(&value),
            "providerpaid" | "medicarepaid" => claim.paid = Amount::parse(&value),
            "youmaybebilled" => claim.may_be_billed = Amount::parse(&value),
            "claimtype" => claim.claim_type = value,
            _ if k.starts_with("diagnosiscode") => {
                if !value.is_empty() {
                    claim.diagnoses.push(value);
                }
            }
            _ => {
                if claim.start.is_none() && k.contains("date") {
                    claim.start = Date::parse(&value);
                }
                claim.other.push((key, value));
            }
        }
    }
    finish_line(&mut current, &mut line_cur);
    if let Some(c) = current.take() {
        dl.claims.push(c);
    }
    dl
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(
            Date::parse("03/14/2026"),
            Some(Date {
                year: 2026,
                month: 3,
                day: 14
            })
        );
        assert_eq!(Date::parse("2026-03-14"), Date::parse("03/14/2026"));
        assert_eq!(Date::parse(""), None);
        assert_eq!(Date::parse("13/01/2026"), None);
        assert_eq!(Date::parse("current"), None);
        assert_eq!(Date::parse("3/4/2026").unwrap().to_string(), "2026-03-04");
    }

    #[test]
    fn amounts() {
        assert_eq!(Amount::parse("$1,022.50"), Amount::Cents(102250));
        assert_eq!(Amount::parse("$0.00"), Amount::Cents(0));
        assert_eq!(Amount::parse("$5"), Amount::Cents(500));
        assert_eq!(Amount::parse("$5.5"), Amount::Cents(550));
        assert_eq!(Amount::parse("-$3.10"), Amount::Cents(-310));
        assert_eq!(Amount::parse("($3.10)"), Amount::Cents(-310));
        assert_eq!(Amount::parse("* Not Available *"), Amount::NotAvailable);
        assert_eq!(Amount::parse(""), Amount::Missing);
        assert_eq!(Amount::parse("abc"), Amount::NotAvailable);
        assert_eq!(Amount::parse("$1.234"), Amount::NotAvailable);
    }

    #[test]
    fn minimal_claim() {
        let text = "--------\nClaim Summary\n--------\nClaim Number: 1\nProvider: DR A\n\
                    Service Start Date: 01/02/2026\nYou May be Billed: $3.00\n\
                    Diagnosis Code 1: I10\nDiagnosis Code 2:\n";
        let d = parse(text);
        assert_eq!(d.claims.len(), 1);
        let c = &d.claims[0];
        assert_eq!(c.provider, "DR A");
        assert_eq!(c.may_be_billed, Amount::Cents(300));
        assert_eq!(c.diagnoses, vec!["I10"]);
        assert!(c.has_unavailable_amounts());
    }

    #[test]
    fn fields_outside_claims_are_ignored() {
        let text = "------\nDemographic\n------\nName: X\n------\nProviders\n------\n\
                    Provider Name: Y\n";
        assert!(parse(text).claims.is_empty());
    }

    #[test]
    fn section_after_claims_ends_last_claim() {
        let text = "------\nClaim Summary\n------\nClaim Number: 1\nProvider: A\n\
                    ------\nPreventive Services\n------\nProvider: B\nDescription: Flu shot\n";
        let d = parse(text);
        assert_eq!(d.claims.len(), 1);
        assert_eq!(d.claims[0].provider, "A");
        assert!(d.claims[0].other.is_empty());
    }

    #[test]
    fn drug_claim_without_lines_uses_other_fields() {
        let text = "------\nPart D Claims\n------\nClaim Number: 9\nClaim Type: PartD\n\
                    Fill Date: 02/03/2026\nDrug Name: METFORMIN 500 MG\n";
        let d = parse(text);
        assert_eq!(d.claims.len(), 1);
        let c = &d.claims[0];
        assert_eq!(c.date().unwrap().to_string(), "2026-02-03");
        assert_eq!(c.services(), "METFORMIN 500 MG");
    }

    #[test]
    fn bom_and_crlf() {
        let text = "\u{feff}-----\r\nClaim Summary\r\n-----\r\nClaim Number: 5\r\nProvider: Z\r\n";
        let d = parse(text);
        assert_eq!(d.claims[0].number, "5");
        assert_eq!(d.claims[0].provider, "Z");
    }
}
