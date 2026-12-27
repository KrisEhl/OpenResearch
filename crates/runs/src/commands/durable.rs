use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use compute::handle::Key;
use compute::Contact;
use orx_host_proto::{Request, Response};
use remote::ssh::{Copy, SshTarget};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use system::error::{anyhow, bail, Result};

use super::queue::{machine_name, LOCAL_MACHINE};
use super::{Runs, Wiring};
use crate::db::{indices, is_terminal_status, MachineRow, QueueEntry, RunsDb};
use crate::runtime::LiveHost;
use remote::transport::Status;

const TEND: Duration = Duration::from_secs(60);
const COPY_EVERY: Duration = Duration::from_secs(10 * 60);
const LOST_AFTER: Duration = Duration::from_secs(10 * 60);
const QUIET_AFTER: Duration = Duration::from_secs(15 * 60);
const LOST_SHOWN_MS: i64 = 7 * 24 * 60 * 60 * 1000;
const COPY_LIMIT_KB: u64 = 4 * 1024 * 1024;
const EXEC_MS: u32 = 20_000;

fn ms(wait: Duration) -> i64 {
    system::clock::paced(wait).as_millis() as i64
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct StuckRun {
    pub id: i64,
    pub label: String,
    pub run_id: String,
    pub experiment: String,
    #[schemars(schema_with = "system::schema::nullable::<String>")]
    pub chat_session_id: Option<String>,
    pub machine: String,
    pub machine_name: String,
    pub cause: String,
    pub since: i64,
    pub resumable: bool,
    pub attempt: i64,
    #[schemars(schema_with = "system::schema::nullable::<i64>")]
    pub copied_at: Option<i64>,
    #[schemars(schema_with = "system::schema::nullable::<String>")]
    pub copy_error: Option<String>,
    pub saved: bool,
    pub room: Vec<String>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QuietRun {
    pub run_id: String,
    #[schemars(schema_with = "system::schema::nullable::<String>")]
    pub chat_session_id: Option<String>,
    pub since: i64,
}

fn remote_dir(root: &str, entry: &QueueEntry) -> String {
    compute::remote_checkpoint_dir(root, &entry.checkpoint_name())
}

impl Runs {
    fn reach(&self, machine: &str) -> Option<Status> {
        let alias = machine.strip_prefix("ssh:")?;
        self.runtime.host_status(alias).ok().flatten()
    }

    fn has_room(&self, db: RunsDb<'_>, row: &MachineRow, entry: &QueueEntry) -> Result<bool> {
        if row.held
            || matches!(
                self.reach(&row.id),
                Some(Status::Backoff | Status::NeedsAuth)
            )
        {
            return Ok(false);
        }
        let used = self.occupancy(db)?;
        let (cpus, gpus) = used
            .get(&row.id)
            .map_or((0, Vec::new()), |load| (load.cpus, load.gpus.clone()));
        if row
            .dedicated_cpus
            .or(row.cpus)
            .is_some_and(|total| total - cpus < entry.needs_cpus)
        {
            return Ok(false);
        }
        let pool: Option<Vec<u32>> = match (&row.dedicated_gpus, row.gpus) {
            (Some(list), _) => Some(indices(Some(list))),
            (None, Some(count)) => Some((0..count.max(0) as u32).collect()),
            (None, None) => None,
        };
        Ok(pool.is_none_or(|pool| {
            pool.iter().filter(|gpu| !gpus.contains(gpu)).count() >= entry.needs_gpus as usize
        }))
    }

    pub(super) fn stuck(&self, db: RunsDb<'_>, rows: &[MachineRow]) -> Result<Vec<StuckRun>> {
        let now = system::now_ms();
        let mut stuck = Vec::new();
        for (entry, run) in db.queue_tended(now - LOST_SHOWN_MS)? {
            let Some(machine) = entry.machine.clone() else {
                continue;
            };
            let held = rows.iter().any(|row| row.id == machine && row.held);
            let contact = db.engine_run_state(&run.id)?.map(|state| state.contact);
            let (cause, since) = match (run.status.as_str(), contact) {
                _ if entry.stopped_for.is_some() => {
                    ("hours", run.ended_at.unwrap_or(run.updated_at))
                }
                ("lost", _) => ("lost", run.ended_at.unwrap_or(run.updated_at)),
                (_, Some(Contact::Unreachable { since, .. })) if now - since >= ms(LOST_AFTER) => {
                    ("unreachable", since)
                }
                (status, _) if held && !is_terminal_status(status) => ("held", now),
                _ => continue,
            };
            let mut room = Vec::new();
            for row in rows {
                if self.has_room(db, row, &entry)? {
                    room.push(row.id.clone());
                }
            }
            let experiment = db.get_local_experiment(&entry.experiment_id)?;
            let saved = entry.resumable
                && entry
                    .checkpoint_dir()
                    .read_dir()
                    .is_ok_and(|mut files| files.next().is_some());
            stuck.push(StuckRun {
                id: entry.id,
                label: entry.label(),
                run_id: run.id,
                experiment: experiment.map_or_else(
                    || entry.experiment_id.clone(),
                    |e| e.display_name().to_string(),
                ),
                chat_session_id: entry.chat_session_id.clone(),
                machine_name: machine_name(&machine),
                machine,
                cause: cause.into(),
                since,
                resumable: entry.resumable,
                attempt: entry.attempt,
                copied_at: entry.copied_at,
                copy_error: entry.copy_error,
                saved,
                room,
            });
        }
        Ok(stuck)
    }

    pub(super) fn quiet(&self, db: RunsDb<'_>) -> Result<Vec<QuietRun>> {
        let now = system::now_ms();
        let mut quiet = Vec::new();
        for run in db.list_unfinished_runs()? {
            let Some(entry) = db
                .queue_for_run(&run.id)?
                .filter(|_| run.status == "running")
            else {
                continue;
            };
            let live = db
                .engine_run_state(&run.id)?
                .is_none_or(|state| state.contact == Contact::Live);
            let last = crate::monitor::checkpoint(db.0, &run.id)?
                .and_then(|snapshot| snapshot.timing.last_log_at);
            if let Some(since) = last.filter(|at| live && now - at >= ms(QUIET_AFTER)) {
                quiet.push(QuietRun {
                    run_id: run.id,
                    chat_session_id: entry.chat_session_id,
                    since,
                });
            }
        }
        Ok(quiet)
    }

    pub(crate) async fn exec(
        self: &Arc<Self>,
        alias: &str,
        command: String,
    ) -> Result<Option<String>> {
        let host = LiveHost::Alias {
            alias: alias.to_string(),
            slurm: false,
        };
        let request = Request::Exec {
            command,
            stdin: Vec::new(),
            timeout_ms: EXEC_MS,
        };
        match self.request_live(host, request).await? {
            None => Ok(None),
            Some(Response::Exec { result }) if result.code == Some(0) && !result.timed_out => {
                Ok(Some(String::from_utf8_lossy(&result.stdout).into_owned()))
            }
            Some(Response::Exec { result }) => bail!(
                "{}",
                String::from_utf8_lossy(&result.stderr)
                    .lines()
                    .next()
                    .unwrap_or("the machine did not answer in time")
            ),
            Some(Response::Error { message, .. }) => bail!("{message}"),
            Some(other) => bail!("orx-host answered with {other:?}"),
        }
    }

    async fn copy_home(self: &Arc<Self>, entry: &QueueEntry, root: &str) -> Result<()> {
        let alias = entry
            .machine
            .as_deref()
            .and_then(|machine| machine.strip_prefix("ssh:"))
            .ok_or_else(|| anyhow!("{} is not on an ssh machine", entry.label()))?;
        let remote = remote_dir(root, entry);
        let size = self
            .exec(
                alias,
                format!(
                    "d={}; [ -d \"$d\" ] || {{ echo 0; exit 0; }}; du -sk \"$d\" | cut -f1",
                    remote::ssh::remote_path(&remote).replace("~/", "$HOME/")
                ),
            )
            .await?
            .ok_or_else(|| anyhow!("{alias} is not connected"))?;
        let kb: u64 = size.trim().parse().unwrap_or(0);
        if kb == 0 {
            return Ok(());
        }
        if kb > COPY_LIMIT_KB {
            bail!(
                "the checkpoint folder holds {:.1} GB, over the limit of {} GB, so it is not copied home; keep fewer checkpoints",
                kb as f64 / 1_048_576.0,
                COPY_LIMIT_KB / 1_048_576
            );
        }
        remote::ssh::copy_dir(
            &SshTarget::alias(alias),
            Copy::Home {
                remote: &remote,
                local: &entry.checkpoint_dir(),
            },
        )
        .await
    }

    async fn copy_all(self: &Arc<Self>) -> Result<()> {
        let entries = RunsDb(&self.store()).queue_uncopied()?;
        let now = system::now_ms();
        for entry in entries {
            let Some(run) = entry
                .run_id
                .as_deref()
                .map(|id| RunsDb(&self.store()).get_run(id))
                .transpose()?
                .flatten()
            else {
                continue;
            };
            let ended = is_terminal_status(&run.status);
            let root = match self.runtime.key(&run) {
                Ok(Key::Ssh { root, .. }) if entry.resumable => root,
                _ => {
                    if ended {
                        RunsDb(&self.store()).queue_copied(entry.id, None, true)?;
                    }
                    continue;
                }
            };
            if !ended && entry.copied_at.is_some_and(|at| now - at < ms(COPY_EVERY)) {
                continue;
            }
            let copied = self.copy_home(&entry, &root).await;
            let error = copied.as_ref().err().map(|error| format!("{error:#}"));
            let done = ended && (copied.is_ok() || now - run.updated_at > LOST_SHOWN_MS);
            RunsDb(&self.store()).queue_copied(entry.id, error.as_deref(), done)?;
        }
        Ok(())
    }

    async fn stop_at_hours_end(self: &Arc<Self>) -> Result<()> {
        let due = {
            let store = self.store();
            let db = RunsDb(&store);
            let minute = db.minute_of_day()?;
            let off: Vec<String> =
                db.machines()?
                    .into_iter()
                    .filter(|row| {
                        row.stop_at_end
                            && row.on_from.zip(row.on_until).is_some_and(|(from, until)| {
                                !super::queue::is_on(from, until, minute)
                            })
                    })
                    .map(|row| row.id)
                    .collect();
            let mut due = Vec::new();
            if !off.is_empty() {
                for run in db.list_unfinished_runs()? {
                    let machine = self
                        .runtime
                        .key(&run)
                        .ok()
                        .and_then(|key| super::queue::machine_of_key(&key));
                    if let Some(machine) = machine.filter(|machine| off.contains(machine)) {
                        let entry = db.queue_for_run(&run.id)?;
                        if entry
                            .as_ref()
                            .is_some_and(|entry| entry.stopped_for.is_some())
                        {
                            continue;
                        }
                        due.push((run, entry, machine));
                    }
                }
            }
            due
        };
        for (run, entry, machine) in due {
            if let (Some(entry), Ok(Key::Ssh { root, .. })) = (&entry, self.runtime.key(&run)) {
                if entry.resumable {
                    if let Err(error) = self.copy_home(entry, &root).await {
                        eprintln!(
                            "orx queue: no last copy of {}'s checkpoints before its machine's hours ended: {error:#}",
                            entry.label()
                        );
                    }
                }
            }
            let stopped = self
                .cancel(
                    &run,
                    &format!("stopped because {}'s hours ended", machine_name(&machine)),
                    None,
                )
                .await;
            if let Err(error) = stopped {
                eprintln!(
                    "orx queue: could not stop run {} at the end of {}'s hours: {error:#}",
                    run.id,
                    machine_name(&machine)
                );
                continue;
            }
            let store = self.store();
            let db = RunsDb(&store);
            if let Some(entry) = &entry {
                db.queue_stopped(entry.id, "hours")?;
            }
            db.scheduler_event(
                entry.as_ref().map(|entry| entry.id),
                Some(&machine),
                "stopped",
                &format!("run {}: hours ended", run.id),
            )?;
        }
        Ok(())
    }

    fn lost_notices(&self) -> Result<Vec<(String, i64, String)>> {
        let store = self.store();
        let db = RunsDb(&store);
        let rows = db.machines()?;
        let stuck = self.stuck(db, &rows)?;
        let mut told = Vec::new();
        for (entry, _) in db.queue_tended(system::now_ms() - LOST_SHOWN_MS)? {
            let item = stuck
                .iter()
                .find(|item| item.id == entry.id && item.cause != "held");
            match (item, entry.told_lost_at) {
                (Some(item), None) => {
                    db.queue_told_lost(entry.id, Some(system::now_ms()))?;
                    db.scheduler_event(
                        Some(entry.id),
                        entry.machine.as_deref(),
                        &item.cause,
                        &format!("run {}", item.run_id),
                    )?;
                    if let Some(chat) = entry.chat_session_id.clone() {
                        told.push((chat, entry.id, lost_text(item)));
                    }
                }
                (None, Some(_)) => db.queue_told_lost(entry.id, None)?,
                _ => {}
            }
        }
        Ok(told)
    }

    async fn sleep_notices(self: &Arc<Self>) -> Result<Vec<(String, i64, String)>> {
        let mut on: HashMap<String, Vec<(QueueEntry, String)>> = HashMap::new();
        {
            let store = self.store();
            let db = RunsDb(&store);
            for run in db.list_unfinished_runs()? {
                if let Some(entry) = db.queue_for_run(&run.id)? {
                    if let Some(machine) = entry.machine.clone() {
                        on.entry(machine).or_default().push((entry, run.id));
                    }
                }
            }
        }
        let mut told = Vec::new();
        for (machine, runs) in on {
            let Some(alias) = machine.strip_prefix("ssh:") else {
                continue;
            };
            let count = self
                .exec(
                    alias,
                    "cat /sys/power/suspend_stats/success 2>/dev/null || echo".into(),
                )
                .await
                .ok()
                .flatten()
                .and_then(|text| text.trim().parse::<i64>().ok());
            let Some(count) = count else {
                continue;
            };
            let store = self.store();
            let db = RunsDb(&store);
            let before = db.machine(&machine)?.and_then(|row| row.suspends);
            if before == Some(count) {
                continue;
            }
            db.machine_suspends(&machine, count)?;
            let Some(slept) = before.map(|before| count - before).filter(|n| *n > 0) else {
                continue;
            };
            db.scheduler_event(
                None,
                Some(&machine),
                "slept",
                &format!("went to sleep {slept} time(s) with runs on it"),
            )?;
            for (entry, run) in runs {
                if let Some(chat) = entry.chat_session_id.clone() {
                    told.push((
                        chat,
                        entry.id,
                        format!(
                            "[QUEUE] {} went to sleep and woke again while run {run} was on it \
                             ({slept} time(s) since orx last looked). The run stood still for that \
                             time and carries on now. Tell the user: sleep is switched off on the \
                             machine itself.",
                            machine_name(&machine)
                        ),
                    ));
                }
            }
        }
        Ok(told)
    }

    pub async fn restart(self: &Arc<Self>, id: i64, machine: Option<String>) -> Result<()> {
        if let Some(by) = self.replaced()? {
            bail!("{}", super::home::replaced_text(&by));
        }
        let (entry, run) = {
            let store = self.store();
            let db = RunsDb(&store);
            let entry = db
                .queue_get(id)?
                .ok_or_else(|| anyhow!("Q{id} was not found."))?;
            let run = entry
                .run_id
                .as_deref()
                .map(|run| db.get_run(run))
                .transpose()?
                .flatten()
                .ok_or_else(|| anyhow!("{} has no run to restart.", entry.label()))?;
            (entry, run)
        };
        if entry.stopped_for.is_none()
            && matches!(run.status.as_str(), "done" | "failed" | "cancelled")
        {
            bail!(
                "Run {} ended {}. Run the experiment again with `orx exp run` instead.",
                run.id,
                run.status
            );
        }
        let from = entry
            .machine
            .clone()
            .ok_or_else(|| anyhow!("{} has no machine.", entry.label()))?;
        let to = machine.unwrap_or_else(|| from.clone());
        if to != LOCAL_MACHINE && !to.starts_with("ssh:") {
            bail!("`{to}` is not a machine orx places runs on.");
        }
        let old_root = match self.runtime.key(&run) {
            Ok(Key::Ssh { root, .. }) => Some(root),
            _ => None,
        };
        if let (Some(root), true) = (&old_root, entry.resumable) {
            if let Err(error) = self.copy_home(&entry, root).await {
                eprintln!(
                    "orx queue: no last copy of {}'s checkpoints from {}: {error:#}",
                    entry.label(),
                    machine_name(&from)
                );
            }
        }
        if let (Some(alias), true) = (to.strip_prefix("ssh:"), to != from) {
            let local = entry.checkpoint_dir();
            if entry.resumable
                && local
                    .read_dir()
                    .is_ok_and(|mut files| files.next().is_some())
            {
                let Key::Ssh { root, .. } = crate::runtime::Runtime::host_key(alias, false)? else {
                    bail!("{alias} isn't an SSH host");
                };
                remote::ssh::copy_dir(
                    &SshTarget::alias(alias),
                    Copy::Away {
                        local: &local,
                        remote: &remote_dir(&root, &entry),
                    },
                )
                .await
                .map_err(|error| {
                    anyhow!(
                        "Could not copy the run's checkpoints to {alias}, so it was not restarted: {error:#}"
                    )
                })?;
            }
        }
        if !is_terminal_status(&run.status) {
            self.cancel(
                &run,
                &format!("replaced by a restart on {}", machine_name(&to)),
                None,
            )
            .await?;
        }
        let store = self.store();
        let db = RunsDb(&store);
        db.machine_seen(&to)?;
        if !db.queue_restart(id, &to, run.commit_sha.as_deref())? {
            bail!("{} is no longer a started run.", entry.label());
        }
        db.scheduler_event(
            Some(id),
            Some(&to),
            "restart",
            &format!(
                "by the user; attempt {} replaces run {} on {}",
                entry.attempt + 1,
                run.id,
                machine_name(&from)
            ),
        )?;
        self.queue_wake.notify_one();
        Ok(())
    }

    pub async fn run_tending(self: Arc<Self>, wiring: Arc<Wiring>) {
        let mut events = self.events();
        loop {
            let mut told = Vec::new();
            if let Err(error) = self.stop_at_hours_end().await {
                eprintln!(
                    "orx queue: could not stop runs at the end of a machine's hours: {error:#}"
                );
            }
            match self.lost_notices() {
                Ok(notices) => told.extend(notices),
                Err(error) => eprintln!("orx queue: could not check for lost runs: {error:#}"),
            }
            match self.sleep_notices().await {
                Ok(notices) => told.extend(notices),
                Err(error) => eprintln!("orx queue: could not check machines for sleep: {error:#}"),
            }
            for (chat, entry, text) in told {
                let wiring = wiring.clone();
                tokio::spawn(async move { (wiring.queue.tell)(chat, entry, text).await });
            }
            if let Err(error) = self.home_markers().await {
                eprintln!("orx home: could not check the machines' home markers: {error:#}");
            }
            if let Err(error) = self.copy_all().await {
                eprintln!("orx queue: could not copy checkpoints home: {error:#}");
            }
            loop {
                tokio::select! {
                    () = tokio::time::sleep(system::clock::paced(TEND)) => break,
                    event = events.recv() => match event {
                        Ok(crate::RunEvent::Changed { phase, .. }) if phase.is_terminal() => break,
                        Ok(_) => {}
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => break,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
                    },
                }
            }
        }
    }
}

fn lost_text(item: &StuckRun) -> String {
    let what = match item.cause.as_str() {
        "lost" => format!(
            "Run {} ({}) was lost: {} restarted or dropped it.",
            item.run_id, item.label, item.machine_name
        ),
        "hours" => format!(
            "Run {} ({}) was stopped because {}'s hours ended.",
            item.run_id, item.label, item.machine_name
        ),
        _ => format!(
            "Run {} ({}) on {} has not answered for {} minutes.",
            item.run_id,
            item.label,
            item.machine_name,
            (system::now_ms() - item.since) / 60_000
        ),
    };
    let from = match (item.resumable, item.saved) {
        (true, true) => "It was started with --resumable and its checkpoints are on this computer, so a restart continues from them.",
        (true, false) => "It was started with --resumable, but no checkpoint has reached this computer yet, so a restart on another machine starts from zero.",
        (false, _) => "It was not started with --resumable, so a restart starts from zero.",
    };
    let room = if item.room.is_empty() {
        "No machine has room for it right now.".to_string()
    } else {
        format!(
            "Room for it: {}.",
            item.room
                .iter()
                .map(|id| machine_name(id))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    format!(
        "[QUEUE] {what}\n\n\
         orx never restarts a run by itself, and you cannot either. Tell the user: only they can \
         restart it, with \"Restart\" next to the run in this chat's runs list. {from} {room} \
         If the machine comes back first, the run carries on by itself."
    )
}
