use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use api::{bad_request, ApiError, Command, Method, StatusCode};
use remote::ssh::SshTarget;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use system::error::{anyhow, bail, Context, Result};

use super::{Cx, Runs};
use crate::db::{RunsDb, Standby};

const TICK: Duration = Duration::from_secs(60);
const COPY_EVERY: Duration = Duration::from_secs(10 * 60);
const OLD_AFTER_MS: i64 = 30 * 60 * 1000;
const STAGE: &str = "standby-stage";
pub const NOT_COPIED: [&str; 7] = [
    "/store.db*",
    "/orx.db*",
    "/standby-stage/",
    "/host-bin/",
    "/agents/",
    "/agent-*",
    "*.lock",
];

#[derive(Default)]
pub(crate) struct State {
    wake: tokio::sync::Notify,
    now: AtomicBool,
    copying: Mutex<Option<i64>>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct StandbyView {
    pub id: i64,
    pub target: String,
    pub place: String,
    pub copied_at: Option<i64>,
    pub copy_error: Option<String>,
    pub copy_ms: Option<i64>,
    pub old: bool,
    pub copying: bool,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct StandbysView {
    pub standbys: Vec<StandbyView>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct StandbyChange {
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
}

pub fn this_computer() -> String {
    let name = system::process::command("hostname")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .unwrap_or_default();
    let name: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_'))
        .collect();
    if name.is_empty() {
        "home".into()
    } else {
        name
    }
}

pub(crate) fn place(target: &str) -> (Option<SshTarget>, String) {
    match target.strip_prefix("ssh:") {
        Some(alias) => (
            Some(SshTarget::alias(alias)),
            format!("~/.orx/standby/{}", this_computer()),
        ),
        None => (
            None,
            Path::new(target)
                .join("openresearch-standby")
                .to_string_lossy()
                .into_owned(),
        ),
    }
}

impl Runs {
    pub fn standbys(&self) -> Result<StandbysView> {
        let rows = RunsDb(&self.store()).standbys()?;
        let copying = *self.standby.copying.lock().unwrap();
        let now = system::now_ms();
        Ok(StandbysView {
            standbys: rows
                .into_iter()
                .map(|row| StandbyView {
                    place: match place(&row.target) {
                        (Some(_), path) => {
                            format!("{}:{path}", row.target.trim_start_matches("ssh:"))
                        }
                        (None, path) => path,
                    },
                    old: now - row.copied_at.unwrap_or(row.created_at) > OLD_AFTER_MS,
                    copying: copying == Some(row.id),
                    id: row.id,
                    target: row.target,
                    copied_at: row.copied_at,
                    copy_error: row.copy_error,
                    copy_ms: row.copy_ms,
                })
                .collect(),
        })
    }

    pub(crate) fn standby_add(&self, target: &str) -> Result<(), ApiError> {
        let target = target.trim();
        match target.strip_prefix("ssh:") {
            Some(alias) => {
                if alias.is_empty()
                    || !alias
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '@'))
                {
                    return Err(bad_request(format!(
                        "`{alias}` is not an ssh machine name. Use the name it has under Settings, Compute, like `ssh:gpu-box`."
                    )));
                }
            }
            None => {
                let folder = Path::new(target);
                if !folder.is_absolute() {
                    return Err(bad_request(
                        "A standby is an ssh machine, written `ssh:<name>`, or a folder with its full path, like `/Volumes/Backup`.",
                    ));
                }
                if folder.starts_with(&self.data_dir) || self.data_dir.starts_with(folder) {
                    return Err(bad_request(format!(
                        "{} holds the data being copied, so the copy cannot go there. Choose a folder on another disk.",
                        self.data_dir.display()
                    )));
                }
                if !folder.is_dir() {
                    return Err(bad_request(format!(
                        "{target} is not a folder on this computer. Create it or connect its disk, then add it again."
                    )));
                }
            }
        }
        RunsDb(&self.store()).standby_add(target)?;
        Ok(())
    }

    fn outside_projects(&self) -> Result<Vec<(String, PathBuf)>> {
        let store = self.store();
        Ok(projects::list(&store)?
            .into_iter()
            .map(|project| (project.id, PathBuf::from(project.repo_path)))
            .filter(|(_, path)| !path.starts_with(&self.data_dir) && path.is_dir())
            .collect())
    }

    pub(crate) async fn standby_copy(self: &Arc<Self>, standby: &Standby) -> Result<()> {
        let (target, dest) = place(&standby.target);
        if target.is_none() && !Path::new(&standby.target).is_dir() {
            bail!(
                "{} is not there; connect its disk or remove this standby",
                standby.target
            );
        }
        let stage = self.data_dir.join(STAGE);
        std::fs::create_dir_all(&stage)
            .with_context(|| format!("could not create {}", stage.display()))?;
        let snapshot = stage.join("store.db");
        if snapshot.exists() {
            std::fs::remove_file(&snapshot)
                .with_context(|| format!("could not replace {}", snapshot.display()))?;
        }
        let to = snapshot.clone();
        tokio::task::spawn_blocking(move || -> Result<()> {
            let store = store::Store::open()?;
            RunsDb(&store).snapshot(&to)
        })
        .await
        .map_err(|error| anyhow!("the store copy stopped: {error}"))?
        .context("could not copy the store")?;
        let settings = system::settings::settings_path();
        if settings.exists() {
            std::fs::copy(&settings, stage.join("settings.json"))
                .with_context(|| format!("could not copy {}", settings.display()))?;
        }
        let outside = self.outside_projects()?;
        let under = |part: &str| format!("{dest}/{part}");
        let rules: Vec<String> = NOT_COPIED
            .iter()
            .map(|rule| format!("--exclude={rule}"))
            .collect();
        remote::ssh::push_dir(target.as_ref(), &self.data_dir, &under("data"), &rules)
            .await
            .context("could not copy the data folder")?;
        for (id, path) in &outside {
            remote::ssh::push_dir(
                target.as_ref(),
                path,
                &under(&format!("outside/{id}")),
                &["--filter=:- .gitignore".to_string()],
            )
            .await
            .with_context(|| format!("could not copy {}", path.display()))?;
        }
        let manifest = serde_json::json!({
            "copiedAt": system::now_ms(),
            "from": this_computer(),
            "version": env!("CARGO_PKG_VERSION"),
            "dataDir": self.data_dir,
            "outside": outside.iter().cloned().collect::<HashMap<_, _>>(),
            "notCopied": "Agent sign-ins, ssh keys and API keys. Each home signs in itself.",
        });
        std::fs::write(
            stage.join("standby.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        remote::ssh::push_dir(target.as_ref(), &stage, &under("home"), &[])
            .await
            .context("could not copy the store")
    }

    pub async fn run_standby(self: Arc<Self>) {
        let mut tried: HashMap<i64, Instant> = HashMap::new();
        loop {
            let forced = self.standby.now.swap(false, Ordering::SeqCst);
            let rows = match RunsDb(&self.store()).standbys() {
                Ok(rows) => rows,
                Err(error) => {
                    eprintln!("orx standby: could not read the standbys: {error:#}");
                    Vec::new()
                }
            };
            let rows = match self.replaced() {
                Ok(None) => rows,
                Ok(Some(_)) => Vec::new(),
                Err(error) => {
                    eprintln!("orx standby: could not read the home's state: {error:#}");
                    Vec::new()
                }
            };
            for row in rows {
                let due = tried
                    .get(&row.id)
                    .is_none_or(|at| at.elapsed() >= system::clock::paced(COPY_EVERY));
                if !forced && !due {
                    continue;
                }
                tried.insert(row.id, Instant::now());
                *self.standby.copying.lock().unwrap() = Some(row.id);
                let started = Instant::now();
                let result = self.standby_copy(&row).await;
                *self.standby.copying.lock().unwrap() = None;
                let error = result.err().map(|error| format!("{error:#}"));
                if let Err(error) = RunsDb(&self.store()).standby_copied(
                    row.id,
                    error.as_deref(),
                    started.elapsed().as_millis() as i64,
                ) {
                    eprintln!("orx standby: could not record a copy: {error:#}");
                }
            }
            tokio::select! {
                () = tokio::time::sleep(system::clock::paced(TICK)) => {}
                () = self.standby.wake.notified() => {}
            }
        }
    }
}

pub struct GetStandbys;

impl Command for GetStandbys {
    const NAME: &'static str = "standbys.get";
    const METHOD: Option<Method> = Some(Method::GET);
    const PATH: &'static str = "/api/standbys";
    type Path = ();
    type Input = ();
    type Output = StandbysView;
    type Error = ApiError;
    type Cx = Cx;

    async fn handle(cx: Cx, (): (), (): ()) -> Result<StandbysView, ApiError> {
        Ok(cx.runs.standbys()?)
    }
}

pub struct ChangeStandbys;

impl Command for ChangeStandbys {
    const NAME: &'static str = "standbys.change";
    const METHOD: Option<Method> = Some(Method::POST);
    const PATH: &'static str = "/api/standbys";
    type Path = ();
    type Input = StandbyChange;
    type Output = StandbysView;
    type Error = ApiError;
    type Cx = Cx;

    async fn handle(cx: Cx, (): (), change: StandbyChange) -> Result<StandbysView, ApiError> {
        if cx.chat?.is_some() {
            return Err(ApiError(
                StatusCode::FORBIDDEN,
                "Only the user decides where copies of their research go.".into(),
            ));
        }
        match change.action.as_str() {
            "add" => {
                let target = change
                    .target
                    .ok_or_else(|| bad_request("Say where the copy goes."))?;
                cx.runs.standby_add(&target)?;
            }
            "remove" => {
                let id = change
                    .id
                    .ok_or_else(|| bad_request("Say which standby to remove."))?;
                if !RunsDb(&cx.runs.store()).standby_remove(id)? {
                    return Err(bad_request(format!("There is no standby {id}.")));
                }
                return Ok(cx.runs.standbys()?);
            }
            "copy" => {}
            other => {
                return Err(bad_request(format!(
                    "`{other}` is not something to do with a standby. Use add, remove or copy."
                )))
            }
        }
        cx.runs.standby.now.store(true, Ordering::SeqCst);
        cx.runs.standby.wake.notify_one();
        Ok(cx.runs.standbys()?)
    }
}
