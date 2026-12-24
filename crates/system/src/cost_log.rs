use std::io::Write;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{Context, Result};

const TEXT: usize = 600;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CostEvent {
    pub at: i64,
    pub kind: String,
    pub chat: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub millis: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

fn dir() -> PathBuf {
    crate::paths::data_dir().join("cost-log")
}

fn month(at: i64) -> i64 {
    let days = at.div_euclid(86_400_000);
    let era_day = days + 719_468;
    let era = era_day.div_euclid(146_097);
    let day_of_era = era_day.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    year * 12 + month - 1
}

fn file(month: i64) -> PathBuf {
    dir().join(format!("{:04}-{:02}.jsonl", month / 12, month % 12 + 1))
}

pub fn record(mut event: CostEvent) -> Result<()> {
    event.at = crate::now_ms();
    if let Some(detail) = event.detail.as_mut() {
        if let Some((end, _)) = detail.char_indices().nth(TEXT) {
            detail.truncate(end);
            detail.push('…');
        }
    }
    let path = file(month(event.at));
    std::fs::create_dir_all(dir())
        .with_context(|| format!("Could not create {}", dir().display()))?;
    let mut line = serde_json::to_string(&event)?;
    line.push('\n');
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut file| file.write_all(line.as_bytes()))
        .with_context(|| format!("Could not write to {}", path.display()))
}

pub fn read(since: i64) -> Result<Vec<CostEvent>> {
    let mut events = Vec::new();
    for month in month(since)..=month(crate::now_ms()) {
        let path = file(month);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(error).with_context(|| format!("Could not read {}", path.display()))
            }
        };
        events.extend(
            text.lines()
                .filter_map(|line| serde_json::from_str::<CostEvent>(line).ok())
                .filter(|event| event.at >= since),
        );
    }
    Ok(events)
}
