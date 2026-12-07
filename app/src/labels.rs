//! Dates, targets and values as text, per language.
//!
//! The word order of a date ("16 Nov", "16. Nov.", "16 de nov.") is a
//! pattern in the `.ftl` files; the month and weekday names are the tables
//! below, one per language. Own tables rather than chrono's
//! `unstable-locales`: that pulls in every CLDR locale for three languages,
//! and its abbreviations are not all the ones a narrow strip cell wants.

use chrono::{Datelike, NaiveDate, Weekday};
use gummiband_core::{Cadence, Period, Target};

use crate::i18n::{Lang, t, text};

/// One letter per weekday, Monday first, for the daily strip.
fn day_letter(lang: Lang, w: Weekday) -> &'static str {
    let letters = match lang {
        Lang::En => ["M", "T", "W", "T", "F", "S", "S"],
        Lang::De => ["M", "D", "M", "D", "F", "S", "S"],
        // segunda, terça, quarta, quinta, sexta, sábado, domingo.
        Lang::PtBr => ["S", "T", "Q", "Q", "S", "S", "D"],
    };
    letters[w.num_days_from_monday() as usize]
}

/// The short weekday name, Monday first.
fn weekday_short(lang: Lang, w: Weekday) -> &'static str {
    let names = match lang {
        Lang::En => ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
        Lang::De => ["Mo.", "Di.", "Mi.", "Do.", "Fr.", "Sa.", "So."],
        Lang::PtBr => ["seg.", "ter.", "qua.", "qui.", "sex.", "sáb.", "dom."],
    };
    names[w.num_days_from_monday() as usize]
}

/// The short month name; German keeps the short months whole ("März", "Juni").
fn month_short(lang: Lang, date: NaiveDate) -> &'static str {
    let names = match lang {
        Lang::En => [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ],
        Lang::De => [
            "Jan.", "Feb.", "März", "Apr.", "Mai", "Juni", "Juli", "Aug.", "Sept.", "Okt.", "Nov.",
            "Dez.",
        ],
        Lang::PtBr => [
            "jan.", "fev.", "mar.", "abr.", "mai.", "jun.", "jul.", "ago.", "set.", "out.", "nov.",
            "dez.",
        ],
    };
    names[date.month0() as usize]
}

fn month_long(lang: Lang, date: NaiveDate) -> &'static str {
    let names = match lang {
        Lang::En => [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ],
        Lang::De => [
            "Januar",
            "Februar",
            "März",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember",
        ],
        Lang::PtBr => [
            "janeiro",
            "fevereiro",
            "março",
            "abril",
            "maio",
            "junho",
            "julho",
            "agosto",
            "setembro",
            "outubro",
            "novembro",
            "dezembro",
        ],
    };
    names[date.month0() as usize]
}

/// "16 Nov", "16. Nov.", "16 de nov.": a day in the strip, the chart axis
/// and a target's start.
pub fn day_month(lang: Lang, date: NaiveDate) -> String {
    t!(
        lang,
        "date-day-month",
        day = date.day(),
        month = month_short(lang, date)
    )
}

/// "Mon 16 Nov", "Mo., 16. Nov.", "seg., 16 de nov.".
fn weekday_day(lang: Lang, date: NaiveDate) -> String {
    t!(
        lang,
        "date-weekday-day",
        weekday = weekday_short(lang, date.weekday()),
        date = text(day_month(lang, date))
    )
}

/// "W47", "KW 47", "Sem. 47": an ISO week where space is short. Padded,
/// so the strip's weeks line up.
fn week_short(lang: Lang, date: NaiveDate) -> String {
    t!(
        lang,
        "date-week-short",
        week = text(format!("{:02}", date.iso_week().week()))
    )
}

/// Two short lines above a cell: daily "M" over "22", weekly "W47" over
/// "16 Nov" (the Monday), monthly "Nov" over "2026".
pub fn cell_labels(lang: Lang, period: Period) -> (String, String) {
    let date = period.start();
    match period.cadence() {
        Cadence::Daily => (
            day_letter(lang, date.weekday()).to_string(),
            date.day().to_string(),
        ),
        Cadence::Weekly => (week_short(lang, date), day_month(lang, date)),
        Cadence::Monthly => (month_short(lang, date).to_string(), date.year().to_string()),
    }
}

/// The heading of the check-in panel and the readout: "Sun 22 Nov",
/// "Week 47, from Mon 16 Nov", "November 2026".
pub fn panel_title(lang: Lang, period: Period) -> String {
    let date = period.start();
    match period.cadence() {
        Cadence::Daily => weekday_day(lang, date),
        Cadence::Weekly => t!(
            lang,
            "date-week-from",
            week = text(date.iso_week().week().to_string()),
            date = text(weekday_day(lang, date))
        ),
        Cadence::Monthly => t!(
            lang,
            "date-month-year",
            month = month_long(lang, date),
            year = text(date.year().to_string())
        ),
    }
}

/// "\u{2264} 80 kg": the comparison, the value and the unit.
pub fn target_text(lang: Lang, target: &Target, unit: &str) -> String {
    format!(
        "{} {} {unit}",
        target.direction.symbol(),
        lang.number(target.value)
    )
}

/// "79.5 kg" or "79,5 kg"; just the number when the tracker has no unit.
pub fn value_text(lang: Lang, value: f64, unit: &str) -> String {
    format!("{} {unit}", lang.number(value))
        .trim_end()
        .to_string()
}

/// "since W40", "since 22 Nov", "since Nov 2026": where a target step starts.
pub fn target_since(lang: Lang, target: &Target) -> String {
    let date = target.from.start();
    let start = match target.from.cadence() {
        Cadence::Daily => day_month(lang, date),
        Cadence::Weekly => week_short(lang, date),
        Cadence::Monthly => t!(
            lang,
            "date-month-year-short",
            month = month_short(lang, date),
            year = text(date.year().to_string())
        ),
    };
    t!(lang, "target-since", start = text(start))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gummiband_core::{Direction, Target};

    fn period(c: Cadence, y: i32, m: u32, d: u32) -> Period {
        Period::containing(c, NaiveDate::from_ymd_opt(y, m, d).unwrap())
    }

    fn labels(c: Cadence, y: i32, m: u32, d: u32) -> (String, String) {
        cell_labels(Lang::En, period(c, y, m, d))
    }

    fn pair(a: &str, b: &str) -> (String, String) {
        (a.to_string(), b.to_string())
    }

    #[test]
    fn daily_shows_weekday_letter_and_day() {
        assert_eq!(labels(Cadence::Daily, 2026, 11, 22), pair("S", "22"));
        assert_eq!(labels(Cadence::Daily, 2026, 11, 23), pair("M", "23"));
    }

    #[test]
    fn weekly_shows_the_iso_week_and_its_monday() {
        assert_eq!(labels(Cadence::Weekly, 2026, 11, 22), pair("W47", "16 Nov"));
        assert_eq!(labels(Cadence::Weekly, 2026, 12, 31), pair("W53", "28 Dec"));
        // Monday 2024-12-30 starts ISO week 1 of 2025.
        assert_eq!(labels(Cadence::Weekly, 2025, 1, 1), pair("W01", "30 Dec"));
    }

    #[test]
    fn panel_title_names_the_period() {
        let t = |c, y, m, d| panel_title(Lang::En, period(c, y, m, d));
        assert_eq!(t(Cadence::Daily, 2026, 11, 22), "Sun 22 Nov");
        assert_eq!(t(Cadence::Weekly, 2026, 11, 22), "Week 47, from Mon 16 Nov");
        assert_eq!(t(Cadence::Monthly, 2026, 11, 22), "November 2026");
    }

    fn at_most(c: Cadence, m: u32, d: u32) -> Target {
        Target {
            direction: Direction::AtMost,
            value: 80.0,
            from: period(c, 2026, m, d),
        }
    }

    #[test]
    fn a_target_reads_like_its_direction_value_unit_and_start() {
        let en = Lang::En;
        let w = at_most(Cadence::Weekly, 10, 5);
        assert_eq!(target_text(en, &w, "kg"), "\u{2264} 80 kg");
        assert_eq!(target_since(en, &w), "since W41");
        let d = Target {
            direction: Direction::AtLeast,
            value: 7.5,
            ..at_most(Cadence::Daily, 11, 22)
        };
        assert_eq!(target_text(en, &d, "h"), "\u{2265} 7.5 h");
        assert_eq!(target_since(en, &d), "since 22 Nov");
        assert_eq!(
            target_since(en, &at_most(Cadence::Monthly, 11, 22)),
            "since Nov 2026"
        );
    }

    #[test]
    fn a_value_reads_with_its_unit_when_there_is_one() {
        assert_eq!(value_text(Lang::En, 79.5, "kg"), "79.5 kg");
        assert_eq!(value_text(Lang::En, 80.0, "kg"), "80 kg");
        assert_eq!(value_text(Lang::En, 3.0, ""), "3");
    }

    #[test]
    fn monthly_shows_the_month_and_year() {
        assert_eq!(labels(Cadence::Monthly, 2026, 11, 22), pair("Nov", "2026"));
        assert_eq!(labels(Cadence::Monthly, 2027, 1, 1), pair("Jan", "2027"));
    }

    #[test]
    fn german_dates() {
        let de = Lang::De;
        let cell = |c, m, d| cell_labels(de, period(c, 2026, m, d));
        assert_eq!(cell(Cadence::Daily, 11, 22), pair("S", "22"));
        assert_eq!(cell(Cadence::Daily, 11, 24), pair("D", "24"));
        assert_eq!(cell(Cadence::Weekly, 11, 22), pair("KW 47", "16. Nov."));
        assert_eq!(cell(Cadence::Weekly, 3, 4), pair("KW 10", "2. März"));
        assert_eq!(cell(Cadence::Monthly, 11, 22), pair("Nov.", "2026"));
        let title = |c, m, d| panel_title(de, period(c, 2026, m, d));
        assert_eq!(title(Cadence::Daily, 11, 22), "So., 22. Nov.");
        assert_eq!(title(Cadence::Weekly, 11, 22), "KW 47, ab Mo., 16. Nov.");
        assert_eq!(title(Cadence::Monthly, 3, 1), "März 2026");
        assert_eq!(
            day_month(de, NaiveDate::from_ymd_opt(2026, 11, 16).unwrap()),
            "16. Nov."
        );
    }

    #[test]
    fn german_targets_and_values() {
        let de = Lang::De;
        let d = Target {
            value: 82.5,
            ..at_most(Cadence::Daily, 11, 22)
        };
        assert_eq!(target_text(de, &d, "kg"), "\u{2264} 82,5 kg");
        assert_eq!(target_since(de, &d), "seit 22. Nov.");
        assert_eq!(
            target_since(de, &at_most(Cadence::Weekly, 10, 5)),
            "seit KW 41"
        );
        assert_eq!(
            target_since(de, &at_most(Cadence::Monthly, 11, 22)),
            "seit Nov. 2026"
        );
        assert_eq!(value_text(de, 82.6, "kg"), "82,6 kg");
    }

    #[test]
    fn brazilian_portuguese_dates() {
        let pt = Lang::PtBr;
        let cell = |c, m, d| cell_labels(pt, period(c, 2026, m, d));
        // Sunday 22, Monday 23, Wednesday 25 and Thursday 26 November.
        assert_eq!(cell(Cadence::Daily, 11, 22), pair("D", "22"));
        assert_eq!(cell(Cadence::Daily, 11, 23), pair("S", "23"));
        assert_eq!(cell(Cadence::Daily, 11, 25), pair("Q", "25"));
        assert_eq!(cell(Cadence::Daily, 11, 26), pair("Q", "26"));
        assert_eq!(cell(Cadence::Weekly, 11, 22), pair("Sem. 47", "16 de nov."));
        assert_eq!(cell(Cadence::Monthly, 11, 22), pair("nov.", "2026"));
        let title = |c, m, d| panel_title(pt, period(c, 2026, m, d));
        assert_eq!(title(Cadence::Daily, 11, 22), "dom., 22 de nov.");
        assert_eq!(
            title(Cadence::Weekly, 11, 22),
            "Semana 47, a partir de seg., 16 de nov."
        );
        assert_eq!(title(Cadence::Monthly, 11, 22), "novembro de 2026");
    }

    #[test]
    fn brazilian_portuguese_targets_and_values() {
        let pt = Lang::PtBr;
        let d = Target {
            value: 7.5,
            ..at_most(Cadence::Daily, 11, 16)
        };
        assert_eq!(target_text(pt, &d, "h"), "\u{2264} 7,5 h");
        assert_eq!(target_since(pt, &d), "desde 16 de nov.");
        assert_eq!(
            target_since(pt, &at_most(Cadence::Monthly, 11, 22)),
            "desde nov. de 2026"
        );
        assert_eq!(value_text(pt, 82.6, "kg"), "82,6 kg");
    }
}
