---
slug: medicare-claims-sheet
title: Web page that turns the Medicare.gov "Download my data" text file into a claims spreadsheet showing what each provider may still bill
verdict: build
---

## Problem

People on Original Medicare get a bill from each provider (doctor, lab,
hospital, equipment supplier). They have to check each bill against what
Medicare approved and paid, and against what a Medigap plan should cover,
before paying it. An older adult who lives alone does this alone, or with a
son or daughter helping from another city.

Medicare.gov shows claims one at a time; you have to click into each one.
Its only bulk export, "Download my data", is a long plain-text file of
`Field: value` lines (sometimes 100+ pages). It does not open as a
spreadsheet, so people cannot sort or total it:

- r/medicare, "You'd never find data presentation this bad in the private
  sector" (https://www.reddit.com/r/medicare/comments/1elo9uq/): a son
  managing his 90-year-old father's growing medical costs has 165 pages of
  claims and "found it impossible to import or convert their generated TXT
  or PDF files." He asks for CSV or xlsx.
- Early Retirement forum, "Medicare Claims: Download CSV / Connected Apps"
  (https://www.early-retirement.org/threads/medicare-claims-download-csv-connected-apps.122296/):
  a new enrollee wants to "see how the numbers worked between the provider,
  Medicare, and supplement policy", finds no download button, gets the text
  file, and finds iBlueButton did not work and support never replied.
- r/AgingParents, "Medical Billing Tracking Spreadsheet for Medicare &
  Medigap" (https://www.reddit.com/r/AgingParents/comments/1u97atu/, 2026):
  a caregiver looking for a spreadsheet to track bills, payments, Parts A/B
  and Medigap payments "and not finding anything that does this."
- Medicare's own MSN guide
  (https://www.medicare.gov/publications/summarynoticeb.pdf) tells people to
  compare every bill against the "You may be billed" amount.

## Who benefits

Older adults on Original Medicare who manage their own paperwork, and the
family members or friends who help them. They are not command-line users,
so this is a static web page. They find it through a link in answers on
r/medicare, r/AgingParents and r/TechForAgingParents, and through SHIP
counselors and Senior Medicare Patrol volunteers who already tell people to
download their claims. They log in to Medicare.gov, click "Download my
data", and drop the file on the page. It works on a phone or laptop and
nothing is uploaded.

## Existing solutions

- **Medicare.gov claims pages** (https://www.medicare.gov/my/claims): free and
  authoritative, but one claim at a time. No sorting, no totals by provider,
  no spreadsheet export.
- **Medicare.gov "Download my data"**
  (https://www.medicare.gov/manage-your-health/share-your-medicare-claims):
  the data is all there, but as free-form text that Excel and Google Sheets
  cannot import into columns (see the r/medicare thread).
- **Blue Button connected apps**
  (https://www.medicare.gov/manage-your-health/medicares-blue-button-blue-button-20/blue-button-apps):
  you give a third-party company ongoing access to your claims. Most show a
  health history or sell services. I found none that just gives the person a
  spreadsheet of what each provider may bill.
- **iBlueButton** (Humetrix, https://ice.ibluebutton.com/): free app that
  turns claims into a medical history for showing to doctors, not a bill
  ledger. One user above reports it did not work and support did not answer.
- **CostKits Family Medical Bill Tracker**
  (https://www.costkits.com/family-medical-bill-tracker/): matches bills to
  MSNs and EOBs for $15 a month or $150 a year. Too much for people on a fixed
  income, and you upload your medical bills to a company.
- **SMP Medicare Tracker / My Health Care Tracker** (Senior Medicare Patrol):
  free, but for logging your own visits to spot fraud, entered by hand. It
  does not read Medicare's file.
- **videntity/python-bluebutton** (https://github.com/videntity/python-bluebutton):
  a parser for the old Blue Button text format, last pushed in 2012, needs
  Python. ekivemark/claims has a sample file and XML/JSON experiments, no
  user tool.
- **Spreadsheets by hand**: what people do now; retyping every claim.
- crates.io (`medicare`, `blue button claims`, `medical bills`): nothing.

## Why build anything

The data people need is already in a file they can download for free. What's
missing is a free, private step that turns that file into columns and
totals. The apps either take your data, cost money, aim at something else
(medical history, fraud logging) or are abandoned scripts for programmers.

## Smallest useful intervention

One static page (Rust compiled to WebAssembly) that reads the "Download my
data" text file locally and:

- lists every claim (date, provider, type, amount charged, Medicare
  approved, Medicare paid, you may be billed, services), newest first;
- totals by year and by provider, so "how much might Dr. X still bill" is
  one line;
- flags claims whose amounts show "* Not Available *" so the person knows to
  check those by hand;
- filters by date range;
- downloads a claims CSV with empty "Bill amount", "Paid", "Notes" columns
  to fill in, and a CSV of service lines, for Excel or Google Sheets.

No advice: it does not say whether a bill is right or what Medigap covers.
It only puts Medicare's own numbers in columns.

## Success criterion

- On the CMS Blue Button sample file (copy in ekivemark/claims,
  `medicare_bbp_v2.txt`), all 8 claims and 15 service lines are found with
  no unrecognized fields (checked; the file has no license, so the repo's
  test uses a synthetic fixture in the same format whose totals match a
  hand sum).
- Claims with "* Not Available *" amounts are counted and listed, never
  treated as $0 in totals (tested).
- A 165-page file (about 300 claims) gives a table and CSVs in under a
  second in a phone browser.
- The CSV opens in Excel and Google Sheets with one claim per row.

## Maintenance

Static page on GitHub Pages: no server, no cost. The risk is that
Medicare.gov changes the text format. The parser reads generic `Field:
value` lines and keeps unknown fields, so a renamed field breaks only that
column. A fixture test covers the known format; a format change needs a new
fixture and a field-name mapping update.

## Decision

Build. The need comes from caregivers and enrollees in three places
(r/medicare 2024, Early Retirement 2024, r/AgingParents 2026). The data is
already free; only the conversion is missing. Every option is paid, needs
sharing data with a company, has a different purpose, or is an abandoned
programmer script.

An earlier cycle rejected `medicare-claims-fraud-review` (compare claims
against a person's own visit log to spot fraud) because the SMP Medicare
Tracker covers that. This tool has a different job and new evidence: it
turns Medicare's own download into a bill-checking spreadsheet, which the
SMP tracker does not do. The sources above ask for exactly this conversion.

## Also considered

- garbled-text-decoder (guess what an aging parent meant in fat-fingered texts, r/TechForAgingParents 1y6yfae): any free LLM chat already does this well, and turning on the parent's keyboard autocorrect (Gboard) fixes the cause.
- parent-recurring-charges (surface a parent's recurring and unusual charges from bank statements, from /leads.md): bank alerts, Rocket Money's free tier, EverSafe and Carefull already cover it, and the sources asked for advice on talking to a parent, not a tool.
- conservator-annual-accounting (turn a year of bank statements into a court accounting, from /leads.md): every state's form differs, and many courts already publish Excel versions (Arizona) or free worksheets (Michigan via balanced.law, Idaho).
