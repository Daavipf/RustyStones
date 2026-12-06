use super::DayPeriod;

impl DayPeriod {
    pub fn from_day_ticks(day_ticks: u64) -> Self {
        match day_ticks {
            0..=999 | 23_000..=23_999 => Self::Sunrise,
            1_000..=11_999 => Self::Day,
            12_000..=13_499 => Self::Sunset,
            _ => Self::Night,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sunrise => "Nascer do Sol",
            Self::Day => "Dia",
            Self::Sunset => "Por do Sol",
            Self::Night => "Noite",
        }
    }
}
