use serde::{Deserialize, Serialize};

pub const DAY: i64 = 1440;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Minute(pub i64);

#[must_use]
pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 {
        year.saturating_sub(1)
    } else {
        year
    };
    let era = y.div_euclid(400);
    let yoe = y.saturating_sub(era.saturating_mul(400));
    let shifted = if month > 2 {
        month.saturating_sub(3)
    } else {
        month.saturating_add(9)
    };
    let doy = shifted
        .saturating_mul(153)
        .saturating_add(2)
        .div_euclid(5)
        .saturating_add(day)
        .saturating_sub(1);
    let doe = yoe
        .saturating_mul(365)
        .saturating_add(yoe.div_euclid(4))
        .saturating_sub(yoe.div_euclid(100))
        .saturating_add(doy);
    era.saturating_mul(146_097)
        .saturating_add(doe)
        .saturating_sub(719_468)
}

#[must_use]
pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days.saturating_add(719_468);
    let era = z.div_euclid(146_097);
    let doe = z.saturating_sub(era.saturating_mul(146_097));
    let yoe = doe
        .saturating_sub(doe.div_euclid(1460))
        .saturating_add(doe.div_euclid(36_524))
        .saturating_sub(doe.div_euclid(146_096))
        .div_euclid(365);
    let year = yoe.saturating_add(era.saturating_mul(400));
    let doy = doe.saturating_sub(
        yoe.saturating_mul(365)
            .saturating_add(yoe.div_euclid(4))
            .saturating_sub(yoe.div_euclid(100)),
    );
    let mp = doy.saturating_mul(5).saturating_add(2).div_euclid(153);
    let day = doy
        .saturating_sub(mp.saturating_mul(153).saturating_add(2).div_euclid(5))
        .saturating_add(1);
    let month = if mp < 10 {
        mp.saturating_add(3)
    } else {
        mp.saturating_sub(9)
    };
    (
        if month <= 2 {
            year.saturating_add(1)
        } else {
            year
        },
        month,
        day,
    )
}

#[must_use]
pub fn weekday(days: i64) -> u8 {
    u8::try_from(days.saturating_add(3).rem_euclid(7)).unwrap_or(0)
}

#[must_use]
pub fn days_in_month(year: i64, month: i64) -> i64 {
    let next = if month == 12 {
        days_from_civil(year.saturating_add(1), 1, 1)
    } else {
        days_from_civil(year, month.saturating_add(1), 1)
    };
    next.saturating_sub(days_from_civil(year, month, 1))
}

impl Minute {
    #[must_use]
    pub fn at(days: i64, minute_of_day: i64) -> Self {
        Self(days.saturating_mul(DAY).saturating_add(minute_of_day))
    }

    #[must_use]
    pub const fn days(self) -> i64 {
        self.0.div_euclid(DAY)
    }

    #[must_use]
    pub const fn minute_of_day(self) -> i64 {
        self.0.rem_euclid(DAY)
    }

    #[must_use]
    pub const fn plus(self, minutes: i64) -> Self {
        Self(self.0.saturating_add(minutes))
    }

    #[must_use]
    pub fn iso(self) -> String {
        let (y, m, d) = civil_from_days(self.days());
        let mod_day = self.minute_of_day();
        format!(
            "{y:04}-{m:02}-{d:02}T{:02}:{:02}",
            mod_day.div_euclid(60),
            mod_day.rem_euclid(60)
        )
    }

    pub fn parse_iso(text: &str) -> Option<Self> {
        let (date, time) = text.split_once('T').unwrap_or((text, "00:00"));
        let mut parts = date.split('-').map(str::parse::<i64>);
        let (y, m, d) = (
            parts.next()?.ok()?,
            parts.next()?.ok()?,
            parts.next()?.ok()?,
        );
        let mut clock = time.split(':').map(str::parse::<i64>);
        let (h, min) = (clock.next()?.ok()?, clock.next().unwrap_or(Ok(0)).ok()?);
        valid(y, m, d, h, min).then(|| {
            Self::at(
                days_from_civil(y, m, d),
                h.saturating_mul(60).saturating_add(min),
            )
        })
    }
}

#[must_use]
pub fn valid(year: i64, month: i64, day: i64, hour: i64, minute: i64) -> bool {
    (1900..=2200).contains(&year)
        && (1..=12).contains(&month)
        && (1..=days_in_month(year, month)).contains(&day)
        && (0..=23).contains(&hour)
        && (0..=59).contains(&minute)
}
