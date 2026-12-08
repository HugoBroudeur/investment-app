use chrono::{Local, NaiveDate};
use invest_core::ports::Clock;

pub struct SystemClock;

impl Clock for SystemClock {
    fn today(&self) -> NaiveDate {
        Local::now().date_naive()
    }
    fn now(&self) -> std::time::SystemTime {
        std::time::SystemTime::now()
    }
}
