use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use crate::process::{agy_candidates, find_agy};
use agents_contract::options::REASONING_DEFAULT_ID;
use agents_contract::usage::{PlanWindow, Read, Snapshot};
use agents_contract::{HarnessAuthState, HarnessInfo, ModelInfo};
use agents_shared::prepare_env;
use serde::Deserialize;
use system::error::{anyhow, Result};

const AGY_REINSTALL: &str =
    "Reinstall Antigravity CLI via curl -fsSL https://antigravity.google/cli/install.sh | bash";

const MODELS_TIMEOUT: Duration = Duration::from_secs(15);
const USAGE_TIMEOUT: Duration = Duration::from_secs(15);

pub(super) fn is_signed_out_message(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    let transient = [
        "timed out",
        "timeout",
        "connection ",
        "unreachable",
        "network",
        "dns",
        "temporary",
        "service unavailable",
        "could not sign in",
        "failed to sign in",
        "unable to sign in",
    ]
    .iter()
    .any(|needle| lower.contains(needle));
    !transient
        && [
            "not signed in",
            "not logged in",
            "please sign in",
            "sign in first",
            "sign in by",
            "must sign in",
            "need to sign in",
            "login required",
            "authentication required",
            "unauthenticated",
        ]
        .iter()
        .any(|needle| lower.contains(needle))
}

pub(super) async fn agy_model_list(bin: &Path) -> Result<Vec<ModelInfo>> {
    let mut cmd = system::process::tokio_command(bin);
    cmd.arg("models")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    prepare_env(&mut cmd);
    cmd.env("NO_COLOR", "1");
    let out = agents_shared::detect::detect_spawn_output_timed(cmd, MODELS_TIMEOUT)
        .await
        .ok_or_else(|| {
            anyhow!("Antigravity model discovery timed out. Re-check when connected.")
        })??;
    if !out.status.success() {
        let error = String::from_utf8_lossy(&out.stderr);
        return Err(anyhow!(
            "Antigravity model discovery failed: {}",
            error.trim()
        ));
    }
    let models = parse_agy_model_list(&String::from_utf8_lossy(&out.stdout));
    if models.is_empty() {
        return Err(anyhow!(
            "Antigravity returned no available models. Re-check your account."
        ));
    }
    Ok(models)
}

fn parse_agy_model_list(text: &str) -> Vec<ModelInfo> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.starts_with("Fetching")
                || line.starts_with("Available")
                || line.starts_with("Listing")
            {
                return None;
            }
            let (id, label) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            let label = label.trim();
            if id.is_empty()
                || id == REASONING_DEFAULT_ID
                || !id.chars().all(|c| {
                    c.is_ascii_alphanumeric()
                        || matches!(c, '-' | '_' | '.' | '[' | ']' | '=' | ',')
                })
            {
                return None;
            }
            Some(ModelInfo::new(id).with_label((!label.is_empty()).then_some(label), None))
        })
        .collect()
}

pub(super) async fn detect_at(mut info: HarnessInfo, snapshot: bool) -> Option<HarnessInfo> {
    agents_shared::detect::record_selected(
        &mut info,
        snapshot,
        &crate::process::COPY,
        find_agy,
        async {
            agents_shared::detect::select_working(&crate::process::COPY, agy_candidates(), None)
                .await
        },
    )
    .await;
    if snapshot && info.installed {
        return Some(info);
    }
    if info.installed && !info.install_broken {
        if let Some(bin) = info.bin_path.as_deref().map(Path::new) {
            match agents_shared::detect::timed_probe("antigravity", "models", agy_model_list(bin))
                .await
            {
                Ok(models) => {
                    info.authenticated = true;
                    info.auth_state = HarnessAuthState::Ready;
                    info.auth_method = Some("oauth");
                    info.configured_model = system::paths::home_dir()
                        .and_then(|home| {
                            agents_shared::detect::read_json(
                                home.join(".gemini/antigravity-cli/settings.json"),
                            )
                        })
                        .and_then(|settings| settings["model"].as_str().map(str::to_owned));
                    info = info.with_models(models);
                }
                Err(error) => {
                    let message = error.to_string();
                    info.auth_state = if is_signed_out_message(&message) {
                        HarnessAuthState::NeedsLogin
                    } else {
                        HarnessAuthState::Unknown
                    };
                    info.models_failed = true;
                    info.agent_note = Some(message);
                }
            }
        }
    }
    info.agent_ready = info.ready();
    if info.agent_ready {
        info.supports_steering = true;
        return Some(info);
    } else if info.install_broken {
        info.agent_note = Some(info.broken_note(AGY_REINSTALL));
    } else if info.installed && info.agent_note.is_none() {
        info.agent_note = Some(
            "Sign in by running `agy` in your terminal, then re-check this agent.".to_string(),
        );
    } else if !info.installed {
        info.agent_note = Some(
            "Install Antigravity CLI with `curl -fsSL https://antigravity.google/cli/install.sh | bash`, then sign in with `agy`."
                .to_string(),
        );
    }
    Some(info)
}

pub(super) async fn read_plan(bin: &Path) -> Read {
    let mut cmd = system::process::tokio_command(bin);
    cmd.args(["usage", "--json"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    prepare_env(&mut cmd);
    cmd.env("NO_COLOR", "1");
    let out =
        match agents_shared::detect::detect_spawn_output_timed(cmd, USAGE_TIMEOUT).await {
            None => return Read::Failed(
                "Antigravity didn't report its quota within 15 seconds. Re-check when connected."
                    .into(),
            ),
            Some(Err(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                return Read::Failed(format!(
                    "Antigravity CLI isn't installed at {} anymore.",
                    bin.display()
                ))
            }
            Some(Err(error)) => {
                return Read::Failed(format!("Could not run `{} usage`: {error}", bin.display()))
            }
            Some(Ok(out)) => out,
        };
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        let stderr = stderr.trim();
        if stderr.contains("unknown command") || stderr.contains("flag provided but not defined") {
            return Read::Unsupported;
        }
        if is_signed_out_message(stderr) {
            return Read::Failed(
                "Antigravity is signed out. Sign in by running `agy`, then refresh usage.".into(),
            );
        }
        return Read::Failed(format!(
            "Antigravity couldn't read this plan's quota: {}",
            if stderr.is_empty() {
                "it exited without saying why"
            } else {
                stderr
            }
        ));
    }
    parse_usage(&String::from_utf8_lossy(&out.stdout))
}

#[derive(Deserialize)]
struct UsageReply {
    status: Option<String>,
    response: Option<String>,
    command: Option<UsageCommand>,
}

#[derive(Deserialize)]
struct UsageCommand {
    data: Option<UsageData>,
}

#[derive(Deserialize)]
struct UsageData {
    groups: Vec<UsageGroup>,
}

#[derive(Deserialize)]
struct UsageGroup {
    name: String,
    buckets: Vec<UsageBucket>,
}

#[derive(Deserialize)]
struct UsageBucket {
    window: Option<String>,
    remaining_fraction: Option<f64>,
    reset_time: Option<String>,
}

fn parse_usage(stdout: &str) -> Read {
    let Ok(reply) = serde_json::from_str::<UsageReply>(stdout.trim()) else {
        return Read::Failed("Antigravity reported its quota in a form orx can't read yet.".into());
    };
    if reply
        .status
        .as_deref()
        .is_some_and(|status| status != "SUCCESS")
    {
        let response = reply.response.unwrap_or_default();
        return Read::Failed(format!(
            "Antigravity couldn't read this plan's quota: {}",
            response.trim()
        ));
    }
    let Some(data) = reply.command.and_then(|command| command.data) else {
        return Read::Failed("Antigravity reported no quota for this account.".into());
    };
    let windows: Vec<PlanWindow> = data
        .groups
        .into_iter()
        .flat_map(|group| {
            let model = group_label(&group.name);
            group.buckets.into_iter().filter_map(move |bucket| {
                Some(PlanWindow {
                    minutes: bucket.window.as_deref().and_then(window_minutes),
                    model: Some(model.clone()),
                    remaining_percent: (bucket.remaining_fraction? * 100.0).clamp(0.0, 100.0),
                    resets_at: bucket.reset_time.filter(|time| !time.is_empty()),
                })
            })
        })
        .collect();
    if windows.is_empty() {
        return Read::Failed("Antigravity reported no quota for this account.".into());
    }
    Read::Plan(Snapshot {
        windows,
        ..Snapshot::default()
    })
}

fn group_label(name: &str) -> String {
    let name = name.trim();
    name.strip_suffix(" Models")
        .or_else(|| name.strip_suffix(" models"))
        .unwrap_or(name)
        .to_string()
}

fn window_minutes(window: &str) -> Option<u64> {
    match window {
        "weekly" => Some(10080),
        "daily" => Some(1440),
        "monthly" => None,
        _ => {
            let (count, unit) = window.split_at(window.find(|c: char| !c.is_ascii_digit())?);
            let count: u64 = count.parse().ok()?;
            match unit {
                "m" => Some(count),
                "h" => Some(count * 60),
                "d" => Some(count * 1440),
                _ => None,
            }
        }
    }
}
