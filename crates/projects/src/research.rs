use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use store::LocalProject;
use system::error::{Context, Result};

pub const FILE: &str = "research.md";
const SUMMARY_WORDS: usize = 60;
const UNITS: [&str; 12] = [
    "s", "ms", "min", "h", "°c", "k", "km/h", "mph", "m", "kg", "gb", "mb",
];

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Research {
    pub title: String,
    pub goal: String,
    pub doing: String,
    pub stand: String,
    pub stand_rests_on: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub results: Option<ResearchResults>,
    pub waiting: Vec<ResearchQuestion>,
    pub assumptions: Vec<ResearchAssumption>,
    pub findings: Vec<ResearchFinding>,
    pub next: Vec<String>,
    pub duties: Vec<ResearchDuty>,
    pub decisions: Vec<ResearchDecision>,
    pub unused: Vec<ResearchUnused>,
    pub sources: Vec<ResearchSource>,
    pub searches: Vec<ResearchSearch>,
    pub problems: Vec<ResearchProblem>,
    pub notes: Vec<ResearchProblem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResearchDuty {
    pub id: String,
    pub text: String,
    pub owner: String,
    pub until: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResearchDecision {
    pub id: String,
    pub text: String,
    pub why: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaces: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResearchUnused {
    pub run: String,
    pub why: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResearchResults {
    pub measured: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub notes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub figure: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResearchQuestion {
    pub id: String,
    pub text: String,
    pub why: String,
    pub meanwhile: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResearchAssumption {
    pub id: String,
    pub text: String,
    pub based_on: String,
    pub if_wrong: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResearchFinding {
    pub id: String,
    pub text: String,
    pub body: String,
    pub confidence: String,
    pub rests_on: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaces: Option<String>,
    pub replaces_because: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub withdrawn: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResearchSource {
    pub id: String,
    pub name: String,
    pub link: String,
    pub read: String,
    pub took: String,
    pub found_by: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResearchSearch {
    pub term: String,
    pub note: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ResearchProblem {
    pub place: String,
    pub message: String,
}

pub fn path(project: &LocalProject) -> PathBuf {
    crate::artifacts::dir(project).join(FILE)
}

pub fn read(project: &LocalProject) -> Result<Option<Research>> {
    let path = path(project);
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(Some(parse(&text))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error)
            .with_context(|| format!("Could not read the research record at {}", path.display())),
    }
}

pub fn refusal(project: &LocalProject, research: Option<&Research>) -> Option<String> {
    let path = path(project);
    let fix = "The `orx-research-record` skill has the format. Confirm with `orx research check`, then launch again.";
    match research {
        None => Some(format!(
            "Run not started. This project has no research record, so the user cannot see where the research stands. Write it at {}. {fix}",
            path.display()
        )),
        Some(research) if research.problems.is_empty() => None,
        Some(research) => Some(format!(
            "Run not started. The research record at {} is missing something or out of date:\n{}\nFix these first. {fix}",
            path.display(),
            research
                .problems
                .iter()
                .map(|problem| format!("- {}: {}", problem.place, problem.message))
                .collect::<Vec<_>>()
                .join("\n")
        )),
    }
}

struct Item {
    id: String,
    text: String,
    fields: BTreeMap<String, String>,
    body: Vec<String>,
}

fn field(line: &str) -> Option<(String, String)> {
    let (key, value) = line.split_once(':')?;
    let key = key.trim().to_lowercase();
    let known = [
        "rests on",
        "replaces",
        "withdrawn",
        "confidence",
        "why",
        "meanwhile",
        "based on",
        "if wrong",
        "link",
        "read",
        "took",
        "found by",
        "measured",
        "figure",
        "owner",
        "until",
    ];
    known
        .contains(&key.as_str())
        .then(|| (key, value.trim().to_string()))
}

fn items(lines: &[&str]) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    for line in lines {
        if let Some(head) = line.strip_prefix("### ") {
            let (id, text) = head.split_once(':').unwrap_or(("", head));
            items.push(Item {
                id: id.trim().to_string(),
                text: text.trim().to_string(),
                fields: BTreeMap::new(),
                body: Vec::new(),
            });
        } else if let Some(item) = items.last_mut() {
            match field(line) {
                Some((key, value)) => {
                    item.fields.insert(key, value);
                }
                None if !line.trim().is_empty() => item.body.push(line.trim().to_string()),
                None => {}
            }
        }
    }
    items
}

fn ids(list: &str) -> Vec<String> {
    list.split(',')
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty())
        .collect()
}

fn is_id(token: &str) -> bool {
    let mut chars = token.chars();
    matches!(chars.next(), Some('A' | 'F' | 'S' | 'Q' | 'D' | 'T'))
        && chars.clone().next().is_some()
        && chars.all(|c| c.is_ascii_digit())
}

fn prose(lines: &[&str]) -> String {
    lines
        .iter()
        .filter(|line| field(line).is_none() && !line.trim().is_empty())
        .map(|line| line.trim())
        .collect::<Vec<_>>()
        .join(" ")
}

fn bullets(lines: &[&str]) -> Vec<String> {
    lines
        .iter()
        .filter_map(|line| {
            line.trim()
                .strip_prefix("- ")
                .or_else(|| line.trim().strip_prefix("* "))
        })
        .map(|line| line.trim().to_string())
        .collect()
}

fn cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|cell| cell.trim().to_string())
        .collect()
}

fn jargon(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    for (at, word) in words.iter().enumerate() {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '°' && c != '/');
        let digits = bare.chars().filter(char::is_ascii_digit).count();
        let letters = bare.chars().filter(|c| c.is_alphabetic()).count();
        if digits >= 2 && bare.chars().next().is_some_and(char::is_uppercase) && letters >= 1 {
            return Some(bare.to_string());
        }
        if digits > 0 && letters == 0 {
            let unit = words.get(at + 1).map(|next| {
                next.trim_matches(|c: char| !c.is_alphanumeric() && c != '°' && c != '/')
                    .to_lowercase()
            });
            if unit.is_some_and(|unit| UNITS.contains(&unit.as_str())) {
                return Some(format!("{bare} {}", words[at + 1]));
            }
        }
    }
    None
}

pub fn parse(text: &str) -> Research {
    let mut research = Research::default();
    let mut sections: Vec<(String, Vec<&str>)> = Vec::new();
    for line in text.lines() {
        if let Some(title) = line.strip_prefix("# ") {
            if research.title.is_empty() && sections.is_empty() {
                research.title = title.trim().to_string();
                continue;
            }
        }
        if let Some(name) = line.strip_prefix("## ") {
            sections.push((name.trim().to_lowercase(), Vec::new()));
        } else if let Some((_, lines)) = sections.last_mut() {
            lines.push(line);
        }
    }
    let section = |name: &str| {
        sections
            .iter()
            .find(|(found, _)| found == name)
            .map(|(_, lines)| lines.as_slice())
    };
    let mut problems: Vec<ResearchProblem> = Vec::new();
    let mut problem = |place: &str, message: String| {
        problems.push(ResearchProblem {
            place: place.to_string(),
            message,
        })
    };

    for (name, target) in [
        ("goal", &mut research.goal),
        ("what we are doing", &mut research.doing),
        ("where we stand", &mut research.stand),
    ] {
        let label = format!("## {}{}", name[..1].to_uppercase(), &name[1..]);
        match section(name) {
            Some(lines) => {
                *target = prose(lines);
                let words = target.split_whitespace().count();
                if words == 0 {
                    problem(
                        &label,
                        "This section is empty. Write one to three plain sentences.".into(),
                    );
                } else if words > SUMMARY_WORDS {
                    problem(&label, format!("{words} words. Keep it under {SUMMARY_WORDS}; details belong in Results and Findings."));
                }
                if let Some(found) = jargon(target) {
                    problem(&label, format!("\"{found}\" is a figure or code a new reader cannot place. Say it in words here and keep the exact value in Results."));
                }
            }
            None => problem(
                &label,
                "This section is missing. Add it with one to three plain sentences.".into(),
            ),
        }
    }
    if let Some(lines) = section("where we stand") {
        research.stand_rests_on = lines
            .iter()
            .filter_map(|line| field(line))
            .filter(|(key, _)| key == "rests on")
            .flat_map(|(_, value)| ids(&value))
            .collect();
    }

    if let Some(lines) = section("results") {
        let mut results = ResearchResults::default();
        let mut table: Vec<Vec<String>> = Vec::new();
        for line in lines {
            if line.trim_start().starts_with('|') {
                table.push(cells(line));
            } else if let Some((key, value)) = field(line) {
                match key.as_str() {
                    "measured" => results.measured = value,
                    "figure" => results.figure = Some(value),
                    _ => {}
                }
            } else if !line.trim().is_empty() {
                results.notes.push(line.trim().to_string());
            }
        }
        table.retain(|row| {
            !row.iter()
                .all(|cell| cell.chars().all(|c| matches!(c, '-' | ':' | ' ')) && !cell.is_empty())
        });
        if !table.is_empty() {
            results.columns = table.remove(0);
            results.rows = table;
        }
        if results.measured.is_empty() {
            problem(
                "## Results",
                "Add a line `Measured: …` that says what the numbers in the table are.".into(),
            );
        }
        if results.rows.is_empty() {
            problem(
                "## Results",
                "Add a table with one row per thing you tried and its result.".into(),
            );
        }
        research.results = Some(results);
    }

    for item in section("waiting on you").map(items).unwrap_or_default() {
        if item.fields.get("why").is_none_or(String::is_empty) {
            problem(
                &item.id,
                "Add a line `Why: …` that says what the answer changes.".into(),
            );
        }
        research.waiting.push(ResearchQuestion {
            why: item.fields.get("why").cloned().unwrap_or_default(),
            meanwhile: item.fields.get("meanwhile").cloned().unwrap_or_default(),
            id: item.id,
            text: item.text,
        });
    }
    for item in section("assumptions").map(items).unwrap_or_default() {
        for (key, line) in [("based on", "Based on"), ("if wrong", "If wrong")] {
            if item.fields.get(key).is_none_or(String::is_empty) {
                problem(&item.id, format!("Add a line `{line}: …`."));
            }
        }
        research.assumptions.push(ResearchAssumption {
            based_on: item.fields.get("based on").cloned().unwrap_or_default(),
            if_wrong: item.fields.get("if wrong").cloned().unwrap_or_default(),
            id: item.id,
            text: item.text,
        });
    }
    for item in section("findings").map(items).unwrap_or_default() {
        let (replaces, because) = match item.fields.get("replaces") {
            Some(value) => {
                let id: String = value.chars().take_while(|c| c.is_alphanumeric()).collect();
                let because = value[id.len()..]
                    .trim_start_matches(|c: char| !c.is_alphanumeric())
                    .to_string();
                (Some(id), because)
            }
            None => (None, String::new()),
        };
        research.findings.push(ResearchFinding {
            body: item.body.join(" "),
            confidence: item
                .fields
                .get("confidence")
                .cloned()
                .unwrap_or_default()
                .to_lowercase(),
            rests_on: item
                .fields
                .get("rests on")
                .map(|value| ids(value))
                .unwrap_or_default(),
            replaces,
            replaces_because: because,
            replaced_by: None,
            withdrawn: item.fields.get("withdrawn").cloned(),
            id: item.id,
            text: item.text,
        });
    }
    if let Some(lines) = section("next") {
        research.next = bullets(lines);
    }
    for item in section("duties").map(items).unwrap_or_default() {
        if item.fields.get("owner").is_none_or(String::is_empty) {
            problem(
                &item.id,
                "Add a line `Owner: …` naming who keeps this up: the director or a member's name."
                    .into(),
            );
        }
        research.duties.push(ResearchDuty {
            owner: item.fields.get("owner").cloned().unwrap_or_default(),
            until: item.fields.get("until").cloned().unwrap_or_default(),
            id: item.id,
            text: item.text,
        });
    }
    for item in section("decisions").map(items).unwrap_or_default() {
        if item.fields.get("why").is_none_or(String::is_empty) {
            problem(&item.id, "Add a line `Why: …` with the reason.".into());
        }
        research.decisions.push(ResearchDecision {
            why: item.fields.get("why").cloned().unwrap_or_default(),
            replaces: item
                .fields
                .get("replaces")
                .map(|value| value.chars().take_while(|c| c.is_alphanumeric()).collect()),
            id: item.id,
            text: item.text,
        });
    }
    if let Some(lines) = section("runs not used") {
        for line in bullets(lines) {
            let (run, why) = line.split_once(" — ").unwrap_or((&line, ""));
            if why.trim().is_empty() {
                problem(
                    "## Runs not used",
                    format!(
                        "Say why after the run: `- {} — why no finding rests on it`.",
                        run.trim()
                    ),
                );
            }
            research.unused.push(ResearchUnused {
                run: run.trim().trim_start_matches("run ").to_string(),
                why: why.trim().to_string(),
            });
        }
    }
    for item in section("sources").map(items).unwrap_or_default() {
        let read = item.fields.get("read").cloned().unwrap_or_default();
        let depth = read.to_lowercase();
        if !["full", "parts", "abstract", "summary"]
            .iter()
            .any(|kind| depth.starts_with(kind))
        {
            problem(&item.id, "Add a line `Read: full`, `Read: parts (which)`, `Read: abstract` or `Read: summary`, as it really was.".into());
        }
        research.sources.push(ResearchSource {
            link: item.fields.get("link").cloned().unwrap_or_default(),
            took: item.fields.get("took").cloned().unwrap_or_default(),
            found_by: item.fields.get("found by").cloned().unwrap_or_default(),
            read,
            id: item.id,
            name: item.text,
        });
    }
    if let Some(lines) = section("searches") {
        research.searches = bullets(lines)
            .into_iter()
            .map(|line| {
                let (term, note) = line.split_once(" — ").unwrap_or((&line, ""));
                ResearchSearch {
                    term: term.trim().to_string(),
                    note: note.trim().to_string(),
                }
            })
            .collect();
    }

    let mut known: BTreeSet<String> = BTreeSet::new();
    let all = research
        .waiting
        .iter()
        .map(|item| &item.id)
        .chain(research.assumptions.iter().map(|item| &item.id))
        .chain(research.findings.iter().map(|item| &item.id))
        .chain(research.sources.iter().map(|item| &item.id))
        .chain(research.duties.iter().map(|item| &item.id))
        .chain(research.decisions.iter().map(|item| &item.id));
    for id in all {
        if !is_id(id) {
            problem("### heading", format!("\"{id}\" is not an id. Start each item with `### F1: …`, `### A1: …`, `### S1: …`, `### Q1: …`, `### T1: …` for a duty or `### D1: …` for a decision."));
        } else if !known.insert(id.clone()) {
            problem(
                id,
                "This id is used twice. Give every item its own id and never reuse one.".into(),
            );
        }
    }
    let replaced: BTreeMap<String, String> = research
        .findings
        .iter()
        .filter_map(|finding| Some((finding.replaces.clone()?, finding.id.clone())))
        .collect();
    for finding in &mut research.findings {
        finding.replaced_by = replaced.get(&finding.id).cloned();
        if finding.rests_on.is_empty() {
            problem(
                &finding.id,
                "Add a line `Rests on: …` naming the assumptions, sources or runs behind it."
                    .into(),
            );
        }
        for id in finding.rests_on.iter().filter(|id| is_id(id)) {
            if !known.contains(id) {
                problem(
                    &finding.id,
                    format!("Rests on {id}, which is not in this document."),
                );
            }
        }
        if let Some(old) = &finding.replaces {
            if !known.contains(old) {
                problem(&finding.id, format!("Replaces {old}, which is not in this document. Keep the replaced finding; it is the history."));
            } else if finding.replaces_because.is_empty() {
                problem(
                    &finding.id,
                    format!("Say why after the id: `Replaces: {old} — what changed`."),
                );
            }
        }
    }
    if !research.stand.is_empty() {
        if research.stand_rests_on.is_empty() {
            problem(
                "## Where we stand",
                "Add a line `Rests on: F…` naming the findings this summary rests on.".into(),
            );
        }
        for id in &research.stand_rests_on {
            match research.findings.iter().find(|finding| &finding.id == id) {
                None => problem(
                    "## Where we stand",
                    format!("Rests on {id}, which is not a finding in this document."),
                ),
                Some(finding) => {
                    if let Some(newer) = &finding.replaced_by {
                        problem("## Where we stand", format!("Out of date: it rests on {id}, which {newer} replaced. Rewrite the summary from {newer}."));
                    } else if finding.withdrawn.is_some() {
                        problem(
                            "## Where we stand",
                            format!("Out of date: it rests on {id}, which was withdrawn."),
                        );
                    }
                }
            }
        }
    }
    research.problems = problems;
    research
}
