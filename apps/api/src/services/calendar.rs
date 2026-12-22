use chrono::{FixedOffset, NaiveDate, Utc};

/// Today in Indonesia's western time zone (WIB, UTC+7), the calendar sources report in.
pub fn today_wib() -> NaiveDate {
    let wib = FixedOffset::east_opt(7 * 3600).expect("valid offset");
    Utc::now().with_timezone(&wib).date_naive()
}

/// The current local time in WIB, without an offset (the form departures use).
pub fn now_wib() -> chrono::NaiveDateTime {
    let wib = FixedOffset::east_opt(7 * 3600).expect("valid offset");
    Utc::now().with_timezone(&wib).naive_local()
}
