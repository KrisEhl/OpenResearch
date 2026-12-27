use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::Value;

use super::*;

type Counted = (Option<String>, [u64; 3]);

const FAILURES: usize = 60;
const TEXT: usize = 600;

#[derive(Debug, Clone, Default, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct CostGroup {
    key: String,
    label: String,
    turns: u64,
    failed: u64,
    retried: u64,
    seconds: u64,
    input_tokens: u64,
    cached_tokens: u64,
    output_tokens: u64,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct CostTool {
    name: String,
    calls: u64,
    failed: u64,
    timed: u64,
    millis: u64,
    slowest_millis: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct CostFailure {
    at: i64,
    chat_id: String,
    chat: String,
    kind: String,
    what: String,
    error: String,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(super) struct CostReport {
    days: u32,
    total: CostGroup,
    sources: Vec<CostGroup>,
    chats: Vec<CostGroup>,
    models: Vec<CostGroup>,
    process: Vec<CostGroup>,
    tools: Vec<CostTool>,
    orx: Vec<CostTool>,
    failures: Vec<CostFailure>,
    unplaced_tokens: u64,
}

#[derive(Deserialize, schemars::JsonSchema)]
pub(super) struct CostQuery {
    days: Option<u32>,
}

pub(super) struct GetProjectCost;

impl command::Command for GetProjectCost {
    const NAME: &'static str = "projects.cost";
    const METHOD: Option<Method> = Some(Method::GET);
    const PATH: &'static str = "/api/projects/{id}/cost";
    type Path = ProjectIdPath;
    type Input = CostQuery;
    type Output = CostReport;
    type Error = ApiError;
    type Cx = super::command::Cx;

    async fn handle(
        _: command::Cx,
        ProjectIdPath { id }: ProjectIdPath,
        query: CostQuery,
    ) -> std::result::Result<CostReport, ApiError> {
        let days = query.days.unwrap_or(7).clamp(1, 90);
        Ok(tokio::task::spawn_blocking(move || report(&id, days))
            .await
            .map_err(|error| anyhow!("Reading the project's cost stopped: {error}"))??)
    }
}

fn source(client_turn_id: &str, turn_id: &str) -> &'static str {
    const PREFIXES: [(&str, &str); 11] = [
        ("ct_swarm_headroom_", "swarm_headroom"),
        ("ct_swarm_wake_", "swarm_wake"),
        ("ct_swarm_checkin_", "swarm_checkin"),
        ("ct_swarm_idle_", "swarm_idle"),
        ("ct_swarm_kickoff_", "swarm_kickoff"),
        ("ct_swarm_q_", "swarm_question"),
        ("swarm-switch", "swarm_switch"),
        ("run-notice:", "run_result"),
        ("flag-wake:", "run_flag"),
        ("recover_turn", "recovery"),
        ("ct_", "user"),
    ];
    if turn_id.starts_with("compact_") {
        return "compaction";
    }
    PREFIXES
        .iter()
        .find(|(prefix, _)| client_turn_id.starts_with(prefix))
        .map_or("other", |(_, name)| name)
}

fn orx_command(command: &str) -> Option<String> {
    const NESTED: [&str; 8] = [
        "exp", "project", "swarm", "paper", "research", "compute", "skill", "discover",
    ];
    let mut words = command
        .split(|c: char| {
            c.is_whitespace() || matches!(c, ';' | '&' | '|' | '(' | ')' | '$' | '`' | '"' | '\'')
        })
        .filter(|word| !word.is_empty())
        .skip_while(|word| *word != "orx");
    words.next()?;
    let verb = words.next().filter(|word| {
        word.chars().all(|c| c.is_ascii_lowercase() || c == '-') && !word.starts_with('-')
    })?;
    let nested = NESTED
        .contains(&verb)
        .then(|| words.next())
        .flatten()
        .filter(|word| {
            word.chars().all(|c| c.is_ascii_lowercase() || c == '-') && !word.starts_with('-')
        });
    Some(match nested {
        Some(nested) => format!("orx {verb} {nested}"),
        None => format!("orx {verb}"),
    })
}

fn short(text: &str) -> String {
    let text = text.trim();
    match text.char_indices().nth(TEXT) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_string(),
    }
}

struct Seen<'a> {
    tools: &'a mut BTreeMap<String, CostTool>,
    failures: &'a mut Vec<CostFailure>,
    process: HashSet<&'static str>,
    at: i64,
    chat_id: &'a str,
    chat: &'a str,
}

fn walk(parts: &Value, seen: &mut Seen) {
    for part in parts.as_array().into_iter().flatten() {
        if part["type"] != "tool" {
            continue;
        }
        let state = &part["state"];
        let input = &state["input"];
        let command = [
            input["command"].as_str(),
            input["cmd"].as_str(),
            state["title"].as_str(),
        ]
        .into_iter()
        .flatten()
        .chain(
            input["args"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str),
        )
        .collect::<Vec<_>>()
        .join(" ");
        let command = command.as_str();
        let name = orx_command(command)
            .unwrap_or_else(|| part["tool"].as_str().unwrap_or("unknown").to_string());
        let failed = state["status"] == "error";
        let said = [state["error"].as_str(), state["output"].as_str()]
            .into_iter()
            .flatten()
            .find(|text| !text.trim().is_empty())
            .unwrap_or_default();
        if command.contains("research.md") || name == "orx research check" {
            seen.process.insert("record");
        }
        if matches!(name.as_str(), "orx research start" | "orx research stop") {
            seen.process.insert("research");
        }
        if said.contains("Run not started.") {
            seen.process.insert(if said.contains("research record") {
                "refused_record"
            } else if said.contains("does not say what it taught") {
                "refused_learned"
            } else if said.contains("compares every experiment on") {
                "refused_metric"
            } else {
                "refused_other"
            });
        }
        let tool = seen.tools.entry(name.clone()).or_insert_with(|| CostTool {
            name: name.clone(),
            ..CostTool::default()
        });
        tool.calls += 1;
        if let (Some(start), Some(end)) = (state["startedAt"].as_i64(), state["endedAt"].as_i64()) {
            let millis = (end - start).max(0) as u64;
            tool.timed += 1;
            tool.millis += millis;
            tool.slowest_millis = tool.slowest_millis.max(millis);
        }
        if failed {
            tool.failed += 1;
            seen.failures.push(CostFailure {
                at: seen.at,
                chat_id: seen.chat_id.to_string(),
                chat: seen.chat.to_string(),
                kind: "tool".to_string(),
                what: if command.is_empty() {
                    name
                } else {
                    short(command)
                },
                error: short(said),
            });
        }
        walk(&part["children"], seen);
    }
}

fn report(project: &str, days: u32) -> Result<CostReport> {
    let store = Store::open()?;
    let project = ::runs::resolve::resolve_project(&store, project)?;
    let since = system::now_ms() - i64::from(days) * 86_400_000;
    let sessions = crate::OWNERS
        .chats
        .list_chat_sessions_by_project(&store, &project.id)?;
    let titles: HashMap<String, String> = sessions
        .iter()
        .map(|session| {
            (
                session.id.clone(),
                session.title.clone().unwrap_or_default(),
            )
        })
        .collect();
    let ids: Vec<String> = sessions.iter().map(|session| session.id.clone()).collect();
    let turns = turns::db::cost_turns(&store, &ids, since)?;

    let mut tokens: HashMap<String, Vec<Counted>> = HashMap::new();
    let mut unplaced = 0;
    let known: HashSet<&str> = turns.iter().map(|turn| turn.id.as_str()).collect();
    for sample in turns::db::cost_samples(&store, since)? {
        let usage: system::usage::TokenUsage =
            serde_json::from_value(sample.usage).with_context(|| {
                format!("Could not read the token counts of turn {}", sample.turn_id)
            })?;
        let counts = [
            usage.input_tokens.unwrap_or(0),
            usage.cache_read_tokens.unwrap_or(0),
            usage.output_tokens.unwrap_or(0),
        ];
        if known.contains(sample.turn_id.as_str()) {
            tokens
                .entry(sample.turn_id)
                .or_default()
                .push((sample.model, counts));
        } else {
            let late = sample.turn_id.split_once("-late:").and_then(|(_, rest)| {
                let session = &rest[..rest.find(':')?];
                titles.contains_key(session).then_some(())
            });
            let ours = sample
                .session_id
                .as_deref()
                .is_some_and(|session| titles.contains_key(session));
            if late.is_some() || ours {
                unplaced += counts[0] + counts[2];
            }
        }
    }

    let mut out = CostReport {
        days,
        unplaced_tokens: unplaced,
        ..CostReport::default()
    };
    out.total.key = "total".to_string();
    let mut sources: BTreeMap<String, CostGroup> = BTreeMap::new();
    let mut chats: BTreeMap<String, CostGroup> = BTreeMap::new();
    let mut models: BTreeMap<String, CostGroup> = BTreeMap::new();
    let mut process: BTreeMap<String, CostGroup> = BTreeMap::new();
    let mut tools: BTreeMap<String, CostTool> = BTreeMap::new();
    for turn in &turns {
        let chat = titles.get(&turn.session_id).map_or("", String::as_str);
        let mut seen = Seen {
            tools: &mut tools,
            failures: &mut out.failures,
            process: HashSet::new(),
            at: turn.started_at,
            chat_id: &turn.session_id,
            chat,
        };
        walk(&turn.parts, &mut seen);
        let touched = seen.process;
        let failed = turn.state == "failed";
        if failed {
            out.failures.push(CostFailure {
                at: turn.started_at,
                chat_id: turn.session_id.clone(),
                chat: chat.to_string(),
                kind: "turn".to_string(),
                what: turn.error_kind.clone().unwrap_or_default(),
                error: short(turn.error_message.as_deref().unwrap_or_default()),
            });
        }
        let seconds = turn
            .completed_at
            .map_or(0, |end| (end - turn.started_at).max(0) as u64 / 1000);
        let samples = tokens.remove(&turn.id).unwrap_or_default();
        let sum = samples.iter().fold([0; 3], |mut sum, (_, counts)| {
            for (total, count) in sum.iter_mut().zip(counts) {
                *total += count;
            }
            sum
        });
        let add = |group: &mut CostGroup, counts: [u64; 3], whole: bool| {
            if whole {
                group.turns += 1;
                group.failed += u64::from(failed);
                group.retried += u64::from(turn.attempt_count > 1);
                group.seconds += seconds;
            }
            group.input_tokens += counts[0];
            group.cached_tokens += counts[1];
            group.output_tokens += counts[2];
        };
        let entry = |groups: &mut BTreeMap<String, CostGroup>, key: &str, label: &str| {
            let group = groups.entry(key.to_string()).or_default();
            group.key = key.to_string();
            group.label = label.to_string();
        };
        add(&mut out.total, sum, true);
        let from = source(&turn.client_turn_id, &turn.id);
        entry(&mut sources, from, "");
        add(sources.get_mut(from).expect("just inserted"), sum, true);
        entry(&mut chats, &turn.session_id, chat);
        add(
            chats.get_mut(&turn.session_id).expect("just inserted"),
            sum,
            true,
        );
        for key in touched {
            entry(&mut process, key, "");
            add(process.get_mut(key).expect("just inserted"), sum, true);
        }
        let mut counted = HashSet::new();
        for (model, counts) in samples {
            let model = model.unwrap_or_default();
            entry(&mut models, &model, &model);
            let first = counted.insert(model.clone());
            add(
                models.get_mut(&model).expect("just inserted"),
                counts,
                first,
            );
        }
    }
    let mut orx: BTreeMap<String, CostTool> = BTreeMap::new();
    for event in system::cost_log::read(since)? {
        let Some(chat) = titles.get(&event.chat) else {
            continue;
        };
        let failure = |kind: &str, what: String| CostFailure {
            at: event.at,
            chat_id: event.chat.clone(),
            chat: chat.clone(),
            kind: kind.to_string(),
            what,
            error: event.detail.clone().unwrap_or_default(),
        };
        if event.kind == "retry" {
            let attempt = event.attempt.unwrap_or_default();
            out.failures
                .push(failure("retry", format!("{} · {attempt}", event.name)));
        } else if event.kind == "orx" {
            let name = format!("orx {}", event.name);
            let call = orx.entry(name.clone()).or_insert_with(|| CostTool {
                name: name.clone(),
                ..CostTool::default()
            });
            let millis = event.millis.unwrap_or_default();
            call.calls += 1;
            call.timed += 1;
            call.millis += millis;
            call.slowest_millis = call.slowest_millis.max(millis);
            if event.ok == Some(false) {
                call.failed += 1;
                out.failures.push(failure("orx", name));
            }
        }
    }
    out.orx = orx.into_values().collect();
    out.orx.sort_by_key(|call| std::cmp::Reverse(call.millis));
    let by_tokens = |groups: BTreeMap<String, CostGroup>| {
        let mut groups: Vec<CostGroup> = groups.into_values().collect();
        groups.sort_by_key(|group| std::cmp::Reverse(group.input_tokens + group.output_tokens));
        groups
    };
    out.sources = by_tokens(sources);
    out.chats = by_tokens(chats);
    out.models = by_tokens(models);
    out.process = by_tokens(process);
    out.tools = tools.into_values().collect();
    out.tools.sort_by_key(|tool| std::cmp::Reverse(tool.calls));
    out.failures
        .sort_by_key(|failure| std::cmp::Reverse(failure.at));
    out.failures.truncate(FAILURES);
    Ok(out)
}
