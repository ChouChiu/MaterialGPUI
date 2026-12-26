//! Gregorian calendar values and selection rules

pub const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const SHORT_WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const SHORT_MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// A calendar date in the proleptic Gregorian calendar
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    /// 1 to 12
    pub month: u32,
    /// 1 to the month's length
    pub day: u32,
}

impl Date {
    pub const fn new(year: i32, month: u32, day: u32) -> Self {
        Self { year, month, day }
    }

    pub(super) fn is_valid(self) -> bool {
        (1..=12).contains(&self.month) && (1..=days_in_month(self.year, self.month)).contains(&self.day)
    }

    /// Days since 1970-01-01, after Howard Hinnant's `days_from_civil`
    pub fn days(self) -> i64 {
        let y = self.year as i64 - if self.month <= 2 { 1 } else { 0 };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = self.month as i64;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + self.day as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 719468
    }

    pub fn from_days(days: i64) -> Self {
        let first = Self::new(i32::MIN, 1, 1).days();
        let last = Self::new(i32::MAX, 12, 31).days();
        let z = days.clamp(first, last) + 719468;
        let era = z.div_euclid(146097);
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let year = (yoe + era * 400 + if month <= 2 { 1 } else { 0 }) as i32;
        Self { year, month, day }
    }

    /// 0 for Sunday through 6 for Saturday
    pub fn weekday(self) -> usize {
        (self.days() + 4).rem_euclid(7) as usize
    }

    /// Today in the system's local time zone
    pub fn today() -> Self {
        use chrono::Datelike;
        let date = chrono::Local::now().date_naive();
        Self::new(date.year(), date.month(), date.day())
    }

    pub(super) fn accessible_name(self) -> String {
        const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
        format!("{}, {} {} {}", WEEKDAYS[self.weekday()], MONTHS[(self.month - 1) as usize], self.day, self.year)
    }

    /// `Mon, Aug 17`, the dialog headline
    pub fn headline(self) -> String {
        format!(
            "{}, {} {}",
            SHORT_WEEKDAYS[self.weekday()],
            SHORT_MONTHS.get(self.month.wrapping_sub(1) as usize).copied().unwrap_or("?"),
            self.day
        )
    }
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Month `delta` months after `(year, month)`
pub fn add_months(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let m = i64::from(year) * 12 + i64::from(month) - 1 + i64::from(delta);
    let min = i64::from(i32::MIN) * 12;
    let max = i64::from(i32::MAX) * 12 + 11;
    let m = m.clamp(min, max);
    (m.div_euclid(12) as i32, (m.rem_euclid(12) + 1) as u32)
}

/// Parse `MM/DD/YYYY`, rejecting dates that do not exist
pub fn parse_date(text: &str) -> Option<Date> {
    let mut it = text.trim().split('/');
    let (m, d, y) = (it.next()?.trim().parse().ok()?, it.next()?.trim().parse().ok()?, it.next()?.trim().parse().ok()?);
    if it.next().is_some() || !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
        return None;
    }
    Some(Date::new(y, m, d))
}

/// What is selected
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Selection {
    #[default]
    None,
    Single(Date),
    /// A range with its start, and its end once chosen
    Range(Date, Option<Date>),
}

impl Selection {
    /// The selection after a click on `date`: a range picks its start, then its end
    pub fn pick(self, date: Date, range: bool) -> Self {
        if !range {
            return Self::Single(date);
        }
        match self {
            Self::Range(start, None) if date >= start => Self::Range(start, Some(date)),
            _ => Self::Range(date, None),
        }
    }

    pub(super) fn anchor(self) -> Option<Date> {
        match self {
            Self::None => None,
            Self::Single(d) | Self::Range(d, _) => Some(d),
        }
    }
}
