use std::sync::Arc;

use api::{bad_request, ApiError, Command, Method, StatusCode};
use remote::ssh::SshTarget;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use system::error::{anyhow, bail, Result};

use super::queue::machine_name;
use super::standby::{place, this_computer};
use super::{Cx, Runs};
use crate::db::{HomeState, RunsDb};

const MARKER: &str = "$HOME/.orx/home.json";
const ORX: &str = "PATH=\"$HOME/.local/bin:$HOME/.cargo/bin:$PATH\" orx --no-telemetry";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct HomeView {
    pub counter: i64,
    pub name: String,
    pub replaced_by: Option<String>,
    pub replaced_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct HomeChange {
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Marker {
    counter: i64,
    name: String,
}

pub fn replaced_text(by: &str) -> String {
    format!(
        "This computer is no longer the home: {by} took over, and runs are started from there. \
         Only the user can make this computer the home again, with `orx home claim` or in Settings, Compute."
    )
}

fn local_marker() -> Option<std::path::PathBuf> {
    Some(system::paths::home_dir()?.join(".orx").join("home.json"))
}

fn write_local_marker(counter: i64, name: &str) -> Result<()> {
    let Some(path) = local_marker() else {
        return Ok(());
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(
        &path,
        serde_json::to_vec(&Marker {
            counter,
            name: name.to_string(),
        })?,
    )?;
    Ok(())
}

pub fn claim_after_takeover(store: &store::Store, name: &str) -> Result<i64> {
    let db = RunsDb(store);
    let before = db.home(name)?;
    let counter = before.counter.max(before.replaced_counter.unwrap_or(0)) + 1;
    db.home_claim(counter, name, true)?;
    write_local_marker(counter, name)?;
    Ok(counter)
}

impl Runs {
    pub fn home_state(&self) -> Result<HomeState> {
        RunsDb(&self.store()).home(&this_computer())
    }

    pub fn replaced(&self) -> Result<Option<String>> {
        Ok(self.home_state()?.replaced_by)
    }

    pub fn take_rehome(&self) -> Result<bool> {
        let state = self.home_state()?;
        if state.rehome {
            RunsDb(&self.store()).home_rehomed()?;
        }
        Ok(state.rehome)
    }

    pub fn home_view(&self) -> Result<HomeView> {
        let state = self.home_state()?;
        Ok(HomeView {
            counter: state.counter,
            name: state.name,
            replaced_by: state.replaced_by,
            replaced_at: state.replaced_at,
            next: None,
        })
    }

    pub(crate) async fn home_markers(self: &Arc<Self>) -> Result<()> {
        let state = self.home_state()?;
        let here = local_marker()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice::<Marker>(&bytes).ok());
        if let Some(theirs) = here.filter(|theirs| theirs.counter > state.counter) {
            if state.replaced_counter != Some(theirs.counter) {
                let store = self.store();
                let db = RunsDb(&store);
                db.home_replaced(Some((&theirs.name, theirs.counter)))?;
                db.scheduler_event(None, None, "replaced", &theirs.name)?;
            }
            return Ok(());
        }
        {
            let store = self.store();
            let db = RunsDb(&store);
            for machine in self.occupancy(db)?.into_keys() {
                db.machine_seen(&machine)?;
            }
        }
        let machines: Vec<String> = RunsDb(&self.store())
            .machines()?
            .into_iter()
            .filter_map(|row| row.id.strip_prefix("ssh:").map(str::to_string))
            .collect();
        for alias in machines {
            let Ok(Some(text)) = self
                .exec(&alias, format!("cat \"{MARKER}\" 2>/dev/null || true"))
                .await
            else {
                continue;
            };
            let theirs = serde_json::from_str::<Marker>(text.trim()).ok();
            match theirs {
                Some(theirs) if theirs.counter > state.counter => {
                    if state.replaced_counter != Some(theirs.counter) {
                        let store = self.store();
                        let db = RunsDb(&store);
                        db.home_replaced(Some((&theirs.name, theirs.counter)))?;
                        db.scheduler_event(None, None, "replaced", &theirs.name)?;
                    }
                }
                Some(theirs) if theirs.counter == state.counter => {}
                _ if state.replaced_by.is_none() => {
                    let marker = serde_json::to_string(&Marker {
                        counter: state.counter,
                        name: state.name.clone(),
                    })?;
                    let _ = self
                        .exec(
                            &alias,
                            format!(
                                "mkdir -p \"$HOME/.orx\" && printf %s {} > \"{MARKER}\"",
                                system::process::sh_quote(&marker)
                            ),
                        )
                        .await;
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn home_claim(&self) -> Result<HomeView> {
        let state = self.home_state()?;
        let counter = state.counter.max(state.replaced_counter.unwrap_or(0)) + 1;
        {
            let store = self.store();
            let db = RunsDb(&store);
            db.home_claim(counter, &this_computer(), false)?;
            db.scheduler_event(None, None, "claimed", &counter.to_string())?;
        }
        write_local_marker(counter, &this_computer())?;
        self.queue_wake.notify_one();
        self.home_view()
    }

    pub async fn hand_off(self: &Arc<Self>, target: &str) -> Result<HomeView> {
        let Some(alias) = target.strip_prefix("ssh:") else {
            bail!("The home moves to an ssh machine, written `ssh:<name>`.");
        };
        if let Some(by) = self.replaced()? {
            bail!("{}", replaced_text(&by));
        }
        let ssh = SshTarget::alias(alias);
        let version = env!("CARGO_PKG_VERSION");
        let said = remote::ssh::run_direct(
            &ssh,
            &format!("{ORX} version 2>/dev/null; {ORX} home --help >/dev/null 2>&1 && echo fork-home-ok; true"),
        )
        .await
        .map_err(|error| anyhow!("Could not reach {alias}: {error:#}"))?;
        if !said.contains("fork-home-ok") || !said.contains(version) {
            bail!(
                "{alias} needs this build of orx {version} before it can be the home. Install it there with \
                 `node scripts/install-fork-remote.mjs {alias}` from this fork's checkout, then hand off again. Nothing was changed."
            );
        }
        let local: Vec<String> = RunsDb(&self.store())
            .list_unfinished_runs()?
            .into_iter()
            .filter(|run| matches!(self.runtime.key(run), Ok(compute::handle::Key::Local)))
            .map(|run| run.id)
            .collect();
        if !local.is_empty() {
            bail!(
                "{} run(s) are still going on this computer and would be cut off from the new home: {}. \
                 Wait for them or cancel them, then hand off again. Nothing was changed.",
                local.len(),
                local.join(", ")
            );
        }
        self.standby_add(target)
            .map_err(|ApiError(_, message)| anyhow!("{message}"))?;
        let standby = RunsDb(&self.store())
            .standbys()?
            .into_iter()
            .find(|row| row.target == target)
            .ok_or_else(|| anyhow!("{target} is not a standby."))?;
        let before = self.home_state()?;
        RunsDb(&self.store()).home_replaced(Some((alias, before.counter + 1)))?;
        let moved: Result<()> = async {
            let started = std::time::Instant::now();
            self.standby_copy(&standby)
                .await
                .map_err(|error| anyhow!("The last copy to {alias} failed: {error:#}"))?;
            RunsDb(&self.store()).standby_copied(
                standby.id,
                None,
                started.elapsed().as_millis() as i64,
            )?;
            let (_, dest) = place(target);
            remote::ssh::run_direct(
                &ssh,
                &format!(
                    "{ORX} home take-over --replace --from {}",
                    remote::ssh::remote_path(&dest).replace("~/", "$HOME/")
                ),
            )
            .await
            .map_err(|error| anyhow!("{alias} could not take over: {error:#}"))?;
            Ok(())
        }
        .await;
        if let Err(error) = moved {
            RunsDb(&self.store()).home_replaced(None)?;
            self.queue_wake.notify_one();
            return Err(anyhow!("{error:#} This computer is still the home."));
        }
        RunsDb(&self.store()).scheduler_event(None, Some(target), "handed off", alias)?;
        let mut view = self.home_view()?;
        view.next = Some(format!(
            "{} is the home now. Open it from this computer with Connect to remote, or run `orx up` there. \
             Sign each agent in on {} once; sign-ins were not copied.",
            machine_name(target),
            machine_name(target)
        ));
        Ok(view)
    }
}

pub struct GetHome;

impl Command for GetHome {
    const NAME: &'static str = "home.get";
    const METHOD: Option<Method> = Some(Method::GET);
    const PATH: &'static str = "/api/home";
    type Path = ();
    type Input = ();
    type Output = HomeView;
    type Error = ApiError;
    type Cx = Cx;

    async fn handle(cx: Cx, (): (), (): ()) -> Result<HomeView, ApiError> {
        Ok(cx.runs.home_view()?)
    }
}

pub struct ChangeHome;

impl Command for ChangeHome {
    const NAME: &'static str = "home.change";
    const METHOD: Option<Method> = Some(Method::POST);
    const PATH: &'static str = "/api/home";
    type Path = ();
    type Input = HomeChange;
    type Output = HomeView;
    type Error = ApiError;
    type Cx = Cx;

    async fn handle(cx: Cx, (): (), change: HomeChange) -> Result<HomeView, ApiError> {
        if cx.chat?.is_some() {
            return Err(ApiError(
                StatusCode::FORBIDDEN,
                "Only the user moves the home.".into(),
            ));
        }
        match change.action.as_str() {
            "handOff" => {
                let target = change
                    .target
                    .ok_or_else(|| bad_request("Say which machine becomes the home."))?;
                Ok(cx.runs.hand_off(&target).await?)
            }
            "claim" => Ok(cx.runs.home_claim()?),
            other => Err(bad_request(format!(
                "`{other}` is not something to do with the home. Use handOff or claim."
            ))),
        }
    }
}
