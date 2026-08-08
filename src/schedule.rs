use crate::config::ExecuteUntil;
use crate::config::ExecuteUntil::Time;
use crate::error::ExecutionError;
use anyhow::Context as _;
use chrono::{DateTime, Days, Local, TimeZone};

pub fn calculate_deadline(
    execute_until: &ExecuteUntil,
    base_time: DateTime<Local>,
) -> anyhow::Result<std::time::Duration> {
    match execute_until {
        Time {
            time,
            allow_across_date,
        } => {
            let time = time
                .time
                .context("Time part not found in configuration at execute.until")?;
            time_until(time, *allow_across_date, base_time)
        }
        ExecuteUntil::Duration { secs } => Ok(std::time::Duration::from_secs(*secs)),
    }
}

fn time_until(
    time: toml::value::Time,
    allow_across_date: bool,
    base_time: DateTime<Local>,
) -> anyhow::Result<std::time::Duration> {
    let today = base_time
        .date_naive()
        .and_hms_opt(time.hour as u32, time.minute as u32, time.second.unwrap_or(0) as u32)
        .context("Time part out of range in in configuration at execute.until")?;
    let today: DateTime<Local> = Local
        .from_local_datetime(&today)
        .single()
        .context("Cannot determine local timezone single")?;

    let tomorrow = base_time
        .checked_add_days(Days::new(1))
        .unwrap(/* Adding one day can never push the DateTime out of range */)
        .date_naive()
        .and_hms_opt(time.hour as u32, time.minute as u32, time.second.unwrap_or(0) as u32)
        .context("Time part out of range in in configuration at execute.until")?;
    let tomorrow: DateTime<Local> = Local
        .from_local_datetime(&tomorrow)
        .single()
        .context("Cannot determine local timezone single")?;

    if base_time < today {
        Ok((today - base_time).to_std()?)
    } else if allow_across_date {
        Ok((tomorrow - base_time).to_std()?)
    } else {
        Err(ExecutionError::DeadlineAlreadyExceeded)?
    }
}
