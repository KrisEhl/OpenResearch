use crate::db::RunsDb;
use store::{LocalExperiment, Store};
use system::error::Result;

const MARKER: &str = "learned";
const MIN_LETTERS: usize = 20;
const LISTED: usize = 5;

pub fn has_learned(description: &str) -> bool {
    let lines: Vec<&str> = description.lines().collect();
    lines.iter().enumerate().any(|(at, line)| {
        let line = line.trim_start_matches(|c: char| {
            c.is_whitespace() || matches!(c, '*' | '_' | '#' | '-' | '>')
        });
        let Some((head, tail)) = line.split_at_checked(MARKER.len()) else {
            return false;
        };
        let Some((_, first)) = tail.split_once(':') else {
            return false;
        };
        head.eq_ignore_ascii_case(MARKER)
            && std::iter::once(first)
                .chain(lines[at + 1..].iter().copied())
                .flat_map(str::chars)
                .filter(|c| c.is_alphanumeric())
                .count()
                >= MIN_LETTERS
    })
}

pub fn missing(
    store: &Store,
    chat: &str,
    since: i64,
    launching: &str,
) -> Result<Vec<LocalExperiment>> {
    let mut missing = Vec::new();
    for experiment in RunsDb(store).experiments_of_chat_since(chat, since)? {
        if experiment.id == launching || experiment.description.as_deref().is_some_and(has_learned)
        {
            continue;
        }
        let answered = RunsDb(store)
            .latest_run_for_experiment(&experiment.id)?
            .is_some_and(|run| run.status == "done");
        if answered {
            missing.push(experiment);
        }
    }
    Ok(missing)
}

pub fn refusal(missing: &[LocalExperiment]) -> String {
    let mut names: Vec<String> = missing
        .iter()
        .take(LISTED)
        .map(|experiment| format!("`{}` ({})", experiment.slug, experiment.id))
        .collect();
    if missing.len() > LISTED {
        names.push(format!("{} more", missing.len() - LISTED));
    }
    format!(
        "Run not started. This chat has experiments whose run finished, but whose description \
         does not say what it taught: {}. For each, print the description with \
         `orx exp desc <expId>`, add a line `Learned: <what the result means for the next step>` \
         and write it back with `orx exp desc <expId> --stdin`. Then launch again. An experiment \
         whose last run crashed or was cancelled needs no line.",
        names.join(", ")
    )
}
