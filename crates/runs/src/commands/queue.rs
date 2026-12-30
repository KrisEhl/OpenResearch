use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use api::{bad_request, not_found, Agent, ApiError, Command, Method, StatusCode};
use compute::backend::ExpRunArgs;
use compute::handle::Key;
use compute::StoredRun;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use store::LocalExperiment;
use system::error::{anyhow, bail, Result};

use super::{Cx, Runs, Wiring};
use crate::db::{
    indices, is_terminal_status, After, MachineRow, NewEntry, QueueEntry, RunsDb, SchedulerEvent,
    CANCELLED, HELD, OPEN_STATES, STARTED, STARTING, WAITING,
};
use crate::runtime::LiveHost;
use ::ssh::transport::Status;

pub const LOCAL_MACHINE: &str = "local";
const RECENT_MS: i64 = 24 * 60 * 60 * 1000;
const SWEEP: Duration = Duration::from_secs(30);
const SAMPLE_AGE_MS: i64 = 20_000;
const GPU_FREE_SHARE: f64 = 0.9;
const KEEP_ROOM_AFTER_MS: i64 = 15 * 60 * 1000;

pub struct Share {
    pub swarm: String,
    pub title: String,
    pub status: String,
    pub cap: Option<usize>,
    pub used: usize,
}

pub enum Asked {
    Started {
        run_id: String,
        backend: String,
        warnings: Vec<String>,
    },
    Waiting {
        label: String,
        reason: String,
        position: usize,
    },
}

#[derive(Default)]
pub(super) struct Load {
    pub(super) cpus: i64,
    pub(super) gpus: Vec<u32>,
}

enum Decision {
    Start(Vec<u32>),
    StartOn(String, Vec<u32>),
    Short(String),
    Complain(String),
    Wait(String),
    Hold(String),
    Cancel(String),
}

struct Pass {
    claimed: Vec<QueueEntry>,
    told: Vec<(String, i64, String)>,
}

fn run_with_experiment(db: RunsDb<'_>, run: &StoredRun) -> Result<String> {
    let short = run.id.get(..8).unwrap_or(&run.id);
    Ok(match db.get_local_experiment(&run.experiment_id)? {
        Some(experiment) => format!(
            "run {short} of \"{}\"",
            experiment.title.as_deref().unwrap_or(&experiment.slug)
        ),
        None => format!("run {short}"),
    })
}

pub fn machine_name(id: &str) -> String {
    match id.strip_prefix("ssh:") {
        Some(host) => host.to_string(),
        None if id == LOCAL_MACHINE => "this computer".to_string(),
        None => id.to_string(),
    }
}

fn placed_text(entry: &QueueEntry, machine: &str) -> String {
    format!(
        "{} was asked for with --any-machine and {} cannot take it now, so it starts on {}.",
        entry.label(),
        entry
            .machine
            .as_deref()
            .map_or_else(String::new, machine_name),
        machine_name(machine)
    )
}

pub(super) fn is_on(from: i64, until: i64, minute: i64) -> bool {
    if from <= until {
        (from..until).contains(&minute)
    } else {
        minute >= from || minute < until
    }
}

pub(super) fn machine_of_key(key: &Key) -> Option<String> {
    match key {
        Key::Ssh { host, .. } => Some(format!("ssh:{host}")),
        Key::Local => Some(LOCAL_MACHINE.to_string()),
        _ => None,
    }
}

fn priority_of(name: Option<&str>) -> Result<i64> {
    Ok(match name {
        None | Some("normal") => 1,
        Some("low") => 0,
        Some("high") => 2,
        Some(other) => bail!("Priority is low, normal or high, not `{other}`."),
    })
}

fn entry_id(text: &str) -> Option<i64> {
    text.trim()
        .strip_prefix(['Q', 'q'])
        .unwrap_or(text.trim())
        .parse()
        .ok()
}

impl Runs {
    pub(super) fn occupancy(&self, db: RunsDb<'_>) -> Result<HashMap<String, Load>> {
        let mut used: HashMap<String, Load> = HashMap::new();
        for run in db.list_unfinished_runs()? {
            let Ok(key) = self.runtime.key(&run) else {
                continue;
            };
            let Some(machine) = machine_of_key(&key) else {
                continue;
            };
            let load = used.entry(machine).or_default();
            match db.queue_for_run(&run.id)? {
                Some(entry) => {
                    load.cpus += entry.needs_cpus;
                    load.gpus.extend(entry.devices());
                }
                None => load.cpus += 1,
            }
        }
        for entry in Self::unseen_starting(db)? {
            if let Some(machine) = &entry.machine {
                let load = used.entry(machine.clone()).or_default();
                load.cpus += entry.needs_cpus;
                load.gpus.extend(entry.devices());
            }
        }
        Ok(used)
    }

    fn unseen_starting(db: RunsDb<'_>) -> Result<Vec<QueueEntry>> {
        let mut unseen = Vec::new();
        for entry in db.queue_in(&[STARTING])? {
            if db
                .queue_run_after(&entry.experiment_id, entry.updated_at)?
                .is_none()
            {
                unseen.push(entry);
            }
        }
        Ok(unseen)
    }

    fn decide(
        &self,
        db: RunsDb<'_>,
        wiring: &Wiring,
        entry: &QueueEntry,
        used: &HashMap<String, Load>,
        claimed: &HashMap<String, usize>,
        minute: i64,
    ) -> Result<(Decision, Option<String>)> {
        match db.get_local_experiment(&entry.experiment_id)? {
            None => return Ok((Decision::Cancel("its experiment was deleted".into()), None)),
            Some(experiment) if experiment.archived => {
                return Ok((Decision::Cancel("its experiment was archived".into()), None))
            }
            Some(_) => {}
        }
        for dep in entry.after() {
            let run_id = match entry_id(&dep.id).filter(|_| dep.id.starts_with(['Q', 'q'])) {
                Some(id) => match db.queue_get(id)? {
                    None => return Ok((Decision::Hold(format!("{} was not found", dep.id)), None)),
                    Some(before) if before.state == CANCELLED && dep.ok => {
                        return Ok((Decision::Hold(format!("Q{id} was cancelled")), None))
                    }
                    Some(before) if before.state == CANCELLED => continue,
                    Some(before) => match before.run_id {
                        Some(run) if before.state == STARTED => run,
                        _ => return Ok((Decision::Wait(format!("waiting for Q{id}")), None)),
                    },
                },
                None => dep.id.clone(),
            };
            let Some(run) = db.get_run(&run_id)? else {
                return Ok((Decision::Hold(format!("run {run_id} was not found")), None));
            };
            if !is_terminal_status(&run.status) {
                let name = run_with_experiment(db, &run)?;
                return Ok((Decision::Wait(format!("waiting for {name}")), None));
            }
            if dep.ok && run.status != "done" {
                let name = run_with_experiment(db, &run)?;
                return Ok((Decision::Hold(format!("{name} ended {}", run.status)), None));
            }
        }
        let mut swarm = None;
        if let Some(chat) = &entry.chat_session_id {
            if let Some(share) = (wiring.queue.share)(chat)? {
                if share.status != "running" {
                    return Ok((
                        Decision::Wait(format!("swarm \"{}\" is {}", share.title, share.status)),
                        None,
                    ));
                }
                let taken = share.used + claimed.get(&share.swarm).copied().unwrap_or(0);
                if let Some(cap) = share.cap.filter(|&cap| taken >= cap) {
                    return Ok((
                        Decision::Wait(format!(
                            "swarm \"{}\" already has {taken} of its {cap} runs in flight",
                            share.title
                        )),
                        None,
                    ));
                }
                swarm = Some(share.swarm);
            }
        }
        let Some(own) = &entry.machine else {
            return Ok((Decision::Start(Vec::new()), swarm));
        };
        let first = self.fits(db, entry, own, used, minute)?;
        let anywhere =
            serde_json::from_str::<ExpRunArgs>(&entry.args_json).is_ok_and(|args| args.any_machine);
        if !anywhere || matches!(first, Decision::Start(_)) {
            return Ok((first, swarm));
        }
        let mut later = false;
        for row in db.machines()? {
            let sized = row.dedicated_cpus.or(row.cpus).is_some()
                && (entry.needs_gpus == 0 || row.dedicated_gpus.is_some() || row.gpus.is_some());
            if row.id == *own || !sized {
                continue;
            }
            match self.fits(db, entry, &row.id, used, minute)? {
                Decision::Start(devices) => return Ok((Decision::StartOn(row.id, devices), swarm)),
                Decision::Hold(_) => {}
                _ => later = true,
            }
        }
        Ok((
            match first {
                Decision::Hold(_) if later => {
                    Decision::Wait("no machine that fits it has room right now".into())
                }
                other => other,
            },
            swarm,
        ))
    }

    fn fits(
        &self,
        db: RunsDb<'_>,
        entry: &QueueEntry,
        machine: &str,
        used: &HashMap<String, Load>,
        minute: i64,
    ) -> Result<Decision> {
        let mut devices = Vec::new();
        {
            let row = db.machine(machine)?.unwrap_or_default();
            let name = machine_name(machine);
            if row.held {
                return Ok(Decision::Wait(format!("{name} is held")));
            }
            let hours = row.on_from.zip(row.on_until);
            if let Some((from, until)) = hours {
                if !is_on(from, until, minute) {
                    return Ok(Decision::Wait(format!(
                        "{name} is only on from {} to {}",
                        clock(from),
                        clock(until)
                    )));
                }
            }
            if let Some(alias) = machine.strip_prefix("ssh:") {
                match self.runtime.host_status(alias)? {
                    Some(Status::Backoff) => {
                        let decision = match hours {
                            Some((_, until)) => Decision::Complain(format!(
                                "{name} cannot be reached, though it should be on until {}",
                                clock(until)
                            )),
                            None => Decision::Wait(format!("{name} cannot be reached")),
                        };
                        return Ok(decision);
                    }
                    Some(Status::NeedsAuth) => {
                        return Ok(Decision::Wait(format!(
                            "{name} needs you to sign in to it again"
                        )));
                    }
                    _ => {}
                }
            }
            let none = Load::default();
            let load = used.get(machine).unwrap_or(&none);
            if let Some(total) = row.dedicated_cpus.or(row.cpus) {
                let needs = entry.needs_cpus;
                if needs > total {
                    return Ok(Decision::Hold(format!(
                        "it needs {needs} core(s) and {name} gives orx {total}"
                    )));
                }
                let free = (total - load.cpus).max(0);
                if needs > free {
                    return Ok(Decision::Short(format!(
                        "needs {needs} core(s); {free} of {total} free on {name}"
                    )));
                }
            }
            if entry.needs_gpus > 0 {
                let needs = entry.needs_gpus as usize;
                let pool: Option<Vec<u32>> = match (&row.dedicated_gpus, row.gpus) {
                    (Some(list), _) => Some(indices(Some(list))),
                    (None, Some(count)) => Some((0..count.max(0) as u32).collect()),
                    (None, None) => None,
                };
                match pool {
                    Some(pool) => {
                        if needs > pool.len() {
                            return Ok(Decision::Hold(format!(
                                "it needs {needs} GPU(s) and {name} gives orx {}",
                                pool.len()
                            )));
                        }
                        let unheld: Vec<u32> = pool
                            .iter()
                            .copied()
                            .filter(|gpu| !load.gpus.contains(gpu))
                            .collect();
                        let busy = indices(row.gpus_busy.as_deref());
                        let free: Vec<u32> = unheld
                            .iter()
                            .copied()
                            .filter(|gpu| !busy.contains(gpu))
                            .collect();
                        if free.len() < needs {
                            let reason = if unheld.len() >= needs {
                                format!("GPU memory on {name} is in use by other work")
                            } else {
                                format!(
                                    "needs {needs} GPU(s); {} of {} free on {name}",
                                    unheld.len(),
                                    pool.len()
                                )
                            };
                            return Ok(Decision::Short(reason));
                        }
                        devices = free.into_iter().take(needs).collect();
                    }
                    None => {
                        devices = (0..)
                            .filter(|gpu| !load.gpus.contains(gpu))
                            .take(needs)
                            .collect();
                    }
                }
            }
        }
        Ok(Decision::Start(devices))
    }

    fn pass(&self, wiring: &Wiring) -> Result<Pass> {
        let store = self.store();
        let db = RunsDb(&store);
        let mut pass = Pass {
            claimed: Vec::new(),
            told: Vec::new(),
        };
        let waiting = db.queue_in(&[WAITING])?;
        if waiting.is_empty()
            || db
                .home(&super::standby::this_computer())?
                .replaced_by
                .is_some()
        {
            return Ok(pass);
        }
        let mut used = self.occupancy(db)?;
        let mut claimed: HashMap<String, usize> = HashMap::new();
        for entry in Self::unseen_starting(db)? {
            let share = match &entry.chat_session_id {
                Some(chat) => (wiring.queue.share)(chat)?,
                None => None,
            };
            if let Some(share) = share {
                *claimed.entry(share.swarm).or_default() += 1;
            }
        }
        let now = system::now_ms();
        let minute = db.minute_of_day()?;
        let mut kept: HashMap<String, String> = HashMap::new();
        for entry in waiting {
            let (mut decision, swarm) = self.decide(db, wiring, &entry, &used, &claimed, minute)?;
            if let (Decision::Start(_) | Decision::Short(_), Some(machine)) =
                (&decision, &entry.machine)
            {
                if let Some(first) = kept.get(machine) {
                    decision = Decision::Wait(format!(
                        "room on {} is kept for {first}, which has waited longer",
                        machine_name(machine)
                    ));
                } else if matches!(decision, Decision::Short(_))
                    && now - entry.created_at > KEEP_ROOM_AFTER_MS
                {
                    kept.insert(machine.clone(), entry.label());
                }
            }
            let mut entry = entry;
            let decision = match decision {
                Decision::StartOn(machine, devices) => match kept.get(&machine) {
                    Some(first) => Decision::Wait(format!(
                        "room on {} is kept for {first}, which has waited longer",
                        machine_name(&machine)
                    )),
                    None => {
                        db.queue_move(entry.id, &machine)?;
                        db.scheduler_event(
                            Some(entry.id),
                            Some(&machine),
                            "placed",
                            &format!(
                                "instead of {}",
                                entry
                                    .machine
                                    .as_deref()
                                    .map_or_else(String::new, machine_name)
                            ),
                        )?;
                        if let Some(chat) = entry.chat_session_id.clone() {
                            pass.told.push((
                                chat,
                                entry.id,
                                format!("[QUEUE] {}", placed_text(&entry, &machine)),
                            ));
                        }
                        entry.machine = Some(machine);
                        Decision::Start(devices)
                    }
                },
                other => other,
            };
            match decision {
                Decision::StartOn(..) => {}
                Decision::Start(devices) => {
                    if !db.queue_claim(entry.id, &devices)? {
                        continue;
                    }
                    if let Some(machine) = &entry.machine {
                        let load = used.entry(machine.clone()).or_default();
                        load.cpus += entry.needs_cpus;
                        load.gpus.extend(devices);
                    }
                    if let Some(swarm) = swarm {
                        *claimed.entry(swarm).or_default() += 1;
                    }
                    pass.claimed.push(entry);
                }
                Decision::Wait(reason) | Decision::Short(reason) => {
                    if entry.reason.as_deref() != Some(reason.as_str()) {
                        db.queue_set_reason(entry.id, &reason)?;
                    }
                }
                Decision::Complain(reason) => {
                    if entry.reason.as_deref() != Some(reason.as_str()) {
                        db.queue_set_reason(entry.id, &reason)?;
                        db.scheduler_event(
                            Some(entry.id),
                            entry.machine.as_deref(),
                            "unreachable",
                            &reason,
                        )?;
                        if let Some(chat) = entry.chat_session_id.clone() {
                            pass.told
                                .push((chat, entry.id, unreachable_text(&entry, &reason)));
                        }
                    }
                }
                Decision::Hold(reason) => {
                    db.queue_set_state(entry.id, &[WAITING], HELD, Some(&reason), None)?;
                    db.scheduler_event(Some(entry.id), entry.machine.as_deref(), "held", &reason)?;
                    if let Some(chat) = entry.chat_session_id.clone() {
                        pass.told.push((chat, entry.id, held_text(&entry, &reason)));
                    }
                }
                Decision::Cancel(reason) => {
                    db.queue_set_state(entry.id, &[WAITING], CANCELLED, Some(&reason), None)?;
                    db.scheduler_event(
                        Some(entry.id),
                        entry.machine.as_deref(),
                        "cancelled",
                        &reason,
                    )?;
                }
            }
        }
        Ok(pass)
    }

    async fn sample_machines(self: &Arc<Self>) {
        let stale: Vec<String> = {
            let store = self.store();
            let db = RunsDb(&store);
            let now = system::now_ms();
            let Ok(waiting) = db.queue_in(&[WAITING]) else {
                return;
            };
            let mut machines: Vec<String> = waiting
                .into_iter()
                .filter_map(|entry| entry.machine)
                .collect();
            if let Ok(rows) = db.machines() {
                machines.extend(
                    rows.into_iter()
                        .filter(|row| {
                            row.sampled_at.is_none()
                                && row.id.strip_prefix("ssh:").is_none_or(|alias| {
                                    matches!(
                                        self.runtime.host_status(alias),
                                        Ok(Some(Status::Live))
                                    )
                                })
                        })
                        .map(|row| row.id),
                );
            }
            machines.sort();
            machines.dedup();
            machines
                .into_iter()
                .filter(|id| {
                    db.machine(id)
                        .ok()
                        .flatten()
                        .and_then(|row| row.sampled_at)
                        .is_none_or(|at| now - at > SAMPLE_AGE_MS)
                })
                .collect()
        };
        for id in stale {
            let usage = match id.strip_prefix("ssh:") {
                Some(alias) => {
                    let host = LiveHost::Alias {
                        alias: alias.to_string(),
                        slurm: false,
                    };
                    match super::usage::sample(self, host).await {
                        Ok(usage) => usage,
                        Err(error) => {
                            eprintln!("orx queue: could not read {alias}'s load: {error:#}");
                            None
                        }
                    }
                }
                None => tokio::task::spawn_blocking(super::usage::this_computer)
                    .await
                    .ok(),
            };
            let Some(usage) = usage else {
                continue;
            };
            let busy: Vec<u32> = usage
                .gpus
                .iter()
                .filter(
                    |gpu| match (gpu.memory_used_bytes, gpu.memory_total_bytes) {
                        (Some(used), Some(total)) if total > 0 => {
                            (used as f64) > (total as f64) * (1.0 - GPU_FREE_SHARE)
                        }
                        _ => false,
                    },
                )
                .map(|gpu| gpu.index)
                .collect();
            let stored = RunsDb(&self.store()).machine_sampled(
                &id,
                usage.cpu_cores as i64,
                usage.gpus.len() as i64,
                &busy,
            );
            if let Err(error) = stored {
                eprintln!("orx queue: could not store {id}'s size: {error:#}");
            }
        }
    }

    fn branch_head(&self, experiment: &LocalExperiment) -> Result<Option<String>> {
        let project = ::projects::get_local_project(&self.store(), &experiment.project_id)?;
        Ok(project.and_then(|project| {
            system::git::local_head_sha(
                std::path::Path::new(&project.repo_path),
                &experiment.branch_name,
            )
            .ok()
        }))
    }

    async fn start_entry(self: &Arc<Self>, wiring: &Wiring, entry: &QueueEntry) -> Result<Asked> {
        let launched = async {
            let mut args: ExpRunArgs = serde_json::from_str(&entry.args_json)?;
            args.chat_session_id = entry.chat_session_id.clone();
            args.force |= entry.attempt > 1;
            if let Some(machine) = &entry.machine {
                let asked = (wiring.queue.machine)(&entry.project_id, &args)?;
                if asked.as_deref() != Some(machine.as_str()) {
                    match machine.strip_prefix("ssh:") {
                        Some(alias) => {
                            args.backend = Some("ssh".into());
                            args.host = Some(alias.to_string());
                        }
                        None => {
                            args.backend = Some("local".into());
                            args.host = None;
                        }
                    }
                    args.flavor = None;
                    args.container = None;
                }
            }
            let experiment = RunsDb(&self.store())
                .get_local_experiment(&entry.experiment_id)?
                .ok_or_else(|| anyhow!("Local experiment {} not found.", entry.experiment_id))?;
            if let Some(asked) = &entry.commit_sha {
                let now = self.branch_head(&experiment)?;
                if now.as_deref().is_some_and(|now| now != asked) {
                    bail!(
                        "the experiment's branch has new commits since the run was queued ({} then, {} now); releasing it runs the new code",
                        short_sha(asked),
                        short_sha(now.as_deref().unwrap_or_default())
                    );
                }
            }
            (wiring.launch)(experiment, args).await
        }
        .await;
        let started = match launched {
            Ok((run_id, backend, warnings)) => {
                let store = self.store();
                let db = RunsDb(&store);
                db.queue_set_state(entry.id, &[STARTING], STARTED, None, Some(&run_id))?;
                db.scheduler_event(
                    Some(entry.id),
                    entry.machine.as_deref(),
                    "started",
                    &format!("run {run_id}"),
                )?;
                Ok(Asked::Started {
                    run_id,
                    backend,
                    warnings,
                })
            }
            Err(error) => Err(error),
        };
        self.queue_wake.notify_one();
        started
    }

    async fn dispatch(
        self: &Arc<Self>,
        wiring: &Arc<Wiring>,
        mine: Option<i64>,
    ) -> Result<Option<QueueEntry>> {
        let _pass = self.queue_pass.lock().await;
        self.dispatch_in_pass(wiring, mine).await
    }

    async fn dispatch_in_pass(
        self: &Arc<Self>,
        wiring: &Arc<Wiring>,
        mine: Option<i64>,
    ) -> Result<Option<QueueEntry>> {
        self.sample_machines().await;
        let pass = self.pass(wiring)?;
        for (chat, entry, text) in pass
            .told
            .into_iter()
            .filter(|(_, entry, _)| Some(*entry) != mine)
        {
            let wiring = wiring.clone();
            tokio::spawn(async move { (wiring.queue.tell)(chat, entry, text).await });
        }
        let mut own = None;
        for entry in pass.claimed {
            if Some(entry.id) == mine {
                own = Some(entry);
                continue;
            }
            let (runs, wiring) = (self.clone(), wiring.clone());
            tokio::spawn(async move {
                let Err(error) = runs.start_entry(&wiring, &entry).await else {
                    return;
                };
                let reason = format!("{error:#}");
                let held = (|| -> Result<()> {
                    let store = runs.store();
                    let db = RunsDb(&store);
                    db.queue_set_state(entry.id, &[STARTING], HELD, Some(&reason), None)?;
                    db.scheduler_event(Some(entry.id), entry.machine.as_deref(), "held", &reason)
                })();
                if let Err(error) = held {
                    eprintln!("orx queue: could not hold Q{}: {error:#}", entry.id);
                }
                if let Some(chat) = entry.chat_session_id.clone() {
                    (wiring.queue.tell)(chat, entry.id, held_text(&entry, &reason)).await;
                }
            });
        }
        Ok(own)
    }

    pub async fn ask(
        self: &Arc<Self>,
        wiring: &Arc<Wiring>,
        experiment: &LocalExperiment,
        args: ExpRunArgs,
    ) -> Result<Asked> {
        if let Some(by) = self.replaced()? {
            bail!("{}", super::home::replaced_text(&by));
        }
        let machine = (wiring.queue.machine)(&experiment.project_id, &args)?;
        let priority = priority_of(args.priority.as_deref())?;
        let after: Vec<After> = args
            .after
            .iter()
            .map(|id| (id, false))
            .chain(args.after_ok.iter().map(|id| (id, true)))
            .map(|(id, ok)| After { id: id.clone(), ok })
            .collect();
        let head = self.branch_head(experiment)?;
        let pass = self.queue_pass.lock().await;
        let entry = {
            let store = self.store();
            let db = RunsDb(&store);
            if !args.force {
                if let Some(open) = db.queue_open_for_experiment(&experiment.id)? {
                    bail!(
                        "Experiment {} is already queued as {label} ({}). Cancel it with \
                         `orx queue cancel {label}`, or pass --force to queue it again.",
                        experiment.id,
                        open.state,
                        label = open.label()
                    );
                }
                if let Some(run) = db
                    .list_runs_by_experiment(&experiment.id)?
                    .into_iter()
                    .find(|run| !is_terminal_status(&run.status))
                {
                    bail!(
                        "Run {} is already in flight for this experiment ({}). Wait for it with \
                         `orx exp wait {exp}`; cancel it with `orx exp cancel {exp}` only if it \
                         should stop, or pass --force to launch anyway.",
                        run.id,
                        run.status,
                        exp = experiment.id
                    );
                }
            }
            for dep in &after {
                let known = match entry_id(&dep.id).filter(|_| dep.id.starts_with(['Q', 'q'])) {
                    Some(id) => db.queue_get(id)?.is_some(),
                    None => db.get_run(&dep.id)?.is_some(),
                };
                if !known {
                    bail!(
                        "`{}` is neither a run id nor a queued run like Q12. See `orx queue` and `orx runs`.",
                        dep.id
                    );
                }
            }
            if let Some(machine) = &machine {
                db.machine_seen(machine)?;
            }
            let entry = db.queue_insert(NewEntry {
                project_id: &experiment.project_id,
                experiment_id: &experiment.id,
                chat_session_id: args.chat_session_id.as_deref(),
                machine: machine.as_deref(),
                args_json: &serde_json::to_string(&args)?,
                needs_cpus: i64::from(args.cpus.unwrap_or(1)),
                needs_gpus: i64::from(args.gpus.unwrap_or(0)),
                commit_sha: head.as_deref(),
                priority,
                after: &after,
                resumable: args.resumable,
            })?;
            db.scheduler_event(Some(entry.id), machine.as_deref(), "asked", &experiment.id)?;
            entry
        };
        let own = self.dispatch_in_pass(wiring, Some(entry.id)).await;
        drop(pass);
        if let Some(own) = own? {
            let (runs, wiring, starting) = (self.clone(), wiring.clone(), own.clone());
            let started = tokio::spawn(async move {
                let started = runs.start_entry(&wiring, &starting).await;
                if let Err(error) = &started {
                    let reason = format!("{error:#}");
                    let store = runs.store();
                    let db = RunsDb(&store);
                    db.queue_set_state(starting.id, &[STARTING], CANCELLED, Some(&reason), None)?;
                    db.scheduler_event(
                        Some(starting.id),
                        starting.machine.as_deref(),
                        "refused",
                        &reason,
                    )?;
                }
                started
            })
            .await
            .map_err(|error| anyhow!("Starting {} stopped unexpectedly: {error}", own.label()))?;
            return match started {
                Ok(Asked::Started {
                    run_id,
                    backend,
                    mut warnings,
                }) => {
                    let placed = own
                        .machine
                        .as_ref()
                        .filter(|to| entry.machine.as_ref() != Some(*to));
                    if let Some(to) = placed {
                        warnings.push(placed_text(&entry, to));
                    }
                    Ok(Asked::Started {
                        run_id,
                        backend,
                        warnings,
                    })
                }
                other => other,
            };
        }
        let store = self.store();
        let db = RunsDb(&store);
        let entry = db
            .queue_get(entry.id)?
            .ok_or_else(|| anyhow!("Q{} vanished from the queue.", entry.id))?;
        if entry.state == HELD {
            db.queue_set_state(entry.id, &[HELD], CANCELLED, entry.reason.as_deref(), None)?;
            bail!(
                "This run was not queued: {}.",
                entry.reason.as_deref().unwrap_or("it cannot start")
            );
        }
        if entry.state == WAITING && system::settings::read()?.queue_runs != Some(true) {
            db.queue_set_state(
                entry.id,
                &[WAITING],
                CANCELLED,
                Some("queueing is off"),
                None,
            )?;
            let share = match &entry.chat_session_id {
                Some(chat) => (wiring.queue.share)(chat)?,
                None => None,
            };
            if let Some((share, cap)) = share
                .and_then(|share| Some((share.cap.filter(|&cap| share.used >= cap)?, share)))
                .map(|(cap, share)| (share, cap))
            {
                bail!(
                    "Swarm \"{}\" is at its limit of {cap} concurrent run(s), so this run was not started. \
                     Commit your next experiment, post it with `swarm_post` so peers know it is ready, \
                     and run `orx exp run` again when `swarm_read` shows a free slot.",
                    share.title
                );
            }
            bail!(
                "This run was not started: {}. Run `orx exp run` again when that has cleared.",
                entry.reason.as_deref().unwrap_or("it has to wait")
            );
        }
        let position = db
            .queue_in(&[WAITING])?
            .iter()
            .position(|other| other.id == entry.id)
            .map_or(0, |index| index + 1);
        Ok(Asked::Waiting {
            label: entry.label(),
            reason: entry.reason.unwrap_or_default(),
            position,
        })
    }

    fn recover_queue(&self) -> Result<()> {
        let store = self.store();
        let db = RunsDb(&store);
        for entry in db.queue_in(&[STARTING])? {
            match db.queue_run_after(&entry.experiment_id, entry.updated_at)? {
                Some(run) => {
                    db.queue_set_state(entry.id, &[STARTING], STARTED, None, Some(&run))?
                }
                None => db.queue_set_state(
                    entry.id,
                    &[STARTING],
                    HELD,
                    Some("orx stopped while this run was starting; release it to start it"),
                    None,
                )?,
            };
        }
        Ok(())
    }

    pub async fn run_queue(self: Arc<Self>, wiring: Arc<Wiring>) {
        if let Err(error) = self.recover_queue() {
            eprintln!("orx queue: could not check runs that were starting: {error:#}");
        }
        let mut events = self.events();
        loop {
            if let Err(error) = self.dispatch(&wiring, None).await {
                eprintln!("orx queue: could not work through the queue: {error:#}");
            }
            loop {
                tokio::select! {
                    () = self.queue_wake.notified() => break,
                    () = tokio::time::sleep(system::clock::paced(SWEEP)) => break,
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

pub fn clock(minute: i64) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

fn unreachable_text(entry: &QueueEntry, reason: &str) -> String {
    format!(
        "[QUEUE] Your queued run {label} for experiment {} cannot start: {reason}.\n\n\
         It stays queued and starts when the machine answers. Tell the user the machine is not \
         reachable. To run it elsewhere, cancel it with `orx queue cancel {label}` and run the \
         experiment again on another machine; `orx queue` lists the machines and their hours.",
        entry.experiment_id,
        label = entry.label()
    )
}

fn short_sha(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}

fn held_text(entry: &QueueEntry, reason: &str) -> String {
    format!(
        "[QUEUE] Your queued run {label} for experiment {} is on hold: {reason}.\n\n\
         It will not start by itself. Fix the cause and release it with `orx queue release {label}`, \
         or drop it with `orx queue cancel {label}`.",
        entry.experiment_id,
        label = entry.label()
    )
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueueItem {
    #[serde(flatten)]
    pub entry: QueueEntry,
    pub label: String,
    pub experiment: String,
    #[schemars(schema_with = "system::schema::nullable::<String>")]
    pub purpose: Option<String>,
    #[schemars(schema_with = "system::schema::nullable::<String>")]
    pub machine_name: Option<String>,
    pub after: Vec<After>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MachineView {
    pub id: String,
    pub name: String,
    #[schemars(schema_with = "system::schema::nullable::<i64>")]
    pub cpus: Option<i64>,
    #[schemars(schema_with = "system::schema::nullable::<i64>")]
    pub gpus: Option<i64>,
    #[schemars(schema_with = "system::schema::nullable::<i64>")]
    pub dedicated_cpus: Option<i64>,
    #[schemars(schema_with = "system::schema::nullable::<Vec<u32>>")]
    pub dedicated_gpus: Option<Vec<u32>>,
    pub used_cpus: i64,
    pub used_gpus: Vec<u32>,
    pub busy_gpus: Vec<u32>,
    #[schemars(schema_with = "system::schema::nullable::<i64>")]
    pub on_from: Option<i64>,
    #[schemars(schema_with = "system::schema::nullable::<i64>")]
    pub on_until: Option<i64>,
    pub held: bool,
    pub stop_at_end: bool,
    #[schemars(schema_with = "system::schema::nullable::<String>")]
    pub reach: Option<String>,
    pub runs: Vec<String>,
    pub waiting: usize,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueueView {
    pub open: Vec<QueueItem>,
    pub recent: Vec<QueueItem>,
    pub machines: Vec<MachineView>,
    pub events: Vec<SchedulerEvent>,
    pub stuck: Vec<super::durable::StuckRun>,
    pub quiet: Vec<super::durable::QuietRun>,
}

fn item(db: RunsDb<'_>, entry: QueueEntry) -> Result<QueueItem> {
    let experiment = db.get_local_experiment(&entry.experiment_id)?;
    Ok(QueueItem {
        label: entry.label(),
        experiment: experiment.as_ref().map_or_else(
            || entry.experiment_id.clone(),
            |e| e.display_name().to_string(),
        ),
        purpose: experiment
            .and_then(|e| e.description)
            .filter(|text| !text.trim().is_empty()),
        machine_name: entry.machine.as_deref().map(machine_name),
        after: entry.after(),
        entry,
    })
}

fn view(runs: &Runs) -> Result<QueueView> {
    let store = runs.store();
    let db = RunsDb(&store);
    let open_entries = db.queue_in(&OPEN_STATES)?;
    let mut on: HashMap<String, Vec<String>> = HashMap::new();
    for run in db.list_unfinished_runs()? {
        if let Some(machine) = runs
            .runtime
            .key(&run)
            .ok()
            .as_ref()
            .and_then(machine_of_key)
        {
            on.entry(machine).or_default().push(run.id);
        }
    }
    let mut loads = runs.occupancy(db)?;
    let mut rows: Vec<MachineRow> = db.machines()?;
    let settings = system::settings::read()?;
    let known = std::iter::once(LOCAL_MACHINE.to_string())
        .chain(settings.ssh.hosts.keys().map(|host| format!("ssh:{host}")))
        .chain(
            settings
                .ssh
                .default_host
                .iter()
                .map(|host| format!("ssh:{host}")),
        )
        .chain(on.keys().cloned())
        .chain(
            open_entries
                .iter()
                .filter_map(|entry| entry.machine.clone()),
        );
    for id in known {
        if !rows.iter().any(|row| row.id == id) {
            rows.push(MachineRow {
                id,
                ..MachineRow::default()
            });
        }
    }
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    let stuck = runs.stuck(db, &rows)?;
    let quiet = runs.quiet(db)?;
    let machines = rows
        .into_iter()
        .map(|row| {
            let load = loads.remove(&row.id).unwrap_or_default();
            MachineView {
                name: machine_name(&row.id),
                cpus: row.cpus,
                gpus: row.gpus,
                dedicated_cpus: row.dedicated_cpus,
                dedicated_gpus: row
                    .dedicated_gpus
                    .as_deref()
                    .map(|list| indices(Some(list))),
                used_cpus: load.cpus,
                used_gpus: load.gpus,
                busy_gpus: indices(row.gpus_busy.as_deref()),
                on_from: row.on_from,
                on_until: row.on_until,
                held: row.held,
                stop_at_end: row.stop_at_end,
                reach: row.id.strip_prefix("ssh:").and_then(|alias| {
                    match runs.runtime.host_status(alias).ok().flatten()? {
                        Status::Backoff => Some("unreachable".to_string()),
                        Status::NeedsAuth => Some("needsAuth".to_string()),
                        _ => Some("ok".to_string()),
                    }
                }),
                runs: on.remove(&row.id).unwrap_or_default(),
                waiting: open_entries
                    .iter()
                    .filter(|entry| {
                        entry.state == WAITING && entry.machine.as_deref() == Some(row.id.as_str())
                    })
                    .count(),
                id: row.id,
            }
        })
        .collect();
    Ok(QueueView {
        open: open_entries
            .into_iter()
            .map(|entry| item(db, entry))
            .collect::<Result<_>>()?,
        recent: db
            .queue_recent(system::now_ms() - RECENT_MS)?
            .into_iter()
            .map(|entry| item(db, entry))
            .collect::<Result<_>>()?,
        machines,
        events: db.scheduler_events(100)?,
        stuck,
        quiet,
    })
}

pub struct GetQueue;

impl Command for GetQueue {
    const NAME: &'static str = "queue.get";
    const METHOD: Option<Method> = Some(Method::GET);
    const PATH: &'static str = "/api/queue";
    const AGENT: Agent = Agent::CLI;
    type Path = ();
    type Input = ();
    type Output = QueueView;
    type Error = ApiError;
    type Cx = Cx;

    async fn handle(cx: Cx, (): (), (): ()) -> Result<QueueView, ApiError> {
        Ok(view(&cx.runs)?)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct QueueChange {
    pub id: String,
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
}

pub struct ChangeQueue;

impl Command for ChangeQueue {
    const NAME: &'static str = "queue.change";
    const METHOD: Option<Method> = Some(Method::POST);
    const PATH: &'static str = "/api/queue";
    const AGENT: Agent = Agent::CLI;
    type Path = ();
    type Input = QueueChange;
    type Output = QueueView;
    type Error = ApiError;
    type Cx = Cx;

    async fn handle(cx: Cx, (): (), change: QueueChange) -> Result<QueueView, ApiError> {
        let caller = cx.chat?;
        let id = entry_id(&change.id)
            .ok_or_else(|| bad_request(format!("`{}` is not a queued run like Q12.", change.id)))?;
        if change.action == "restart" {
            if caller.is_some() {
                return Err(ApiError(
                    StatusCode::FORBIDDEN,
                    "Only the user restarts a run. Ask them to press Restart next to the run in the chat's runs list.".into(),
                ));
            }
            cx.runs.restart(id, change.machine).await?;
            return Ok(view(&cx.runs)?);
        }
        {
            let store = cx.runs.store();
            let db = RunsDb(&store);
            let entry = db.queue_get(id)?.ok_or_else(|| not_found("queued run"))?;
            if let Some(caller) = &caller {
                let own = entry.chat_session_id.as_deref() == Some(caller.as_str());
                let directs = match &entry.chat_session_id {
                    Some(owner) if !own => (cx.wiring.queue.directs)(caller, owner)?,
                    _ => false,
                };
                if !own && !directs {
                    return Err(ApiError(
                        StatusCode::FORBIDDEN,
                        format!(
                            "{} was queued by another chat. Only that chat, its swarm's director or the user can change it.",
                            entry.label()
                        ),
                    ));
                }
            }
            let who = if caller.is_some() {
                "by an agent"
            } else {
                "by the user"
            };
            match change.action.as_str() {
                "cancel" => {
                    if !db.queue_set_state(id, &[WAITING, HELD], CANCELLED, Some(who), None)? {
                        return Err(bad_request(format!(
                            "{} is {}, so it can no longer be cancelled here. Stop a started run with `orx exp cancel`.",
                            entry.label(),
                            entry.state
                        )));
                    }
                }
                "hold" => {
                    db.queue_set_state(id, &[WAITING], HELD, Some(&format!("held {who}")), None)?;
                }
                "release" => {
                    db.queue_release(id)?;
                }
                "first" => db.queue_move_first(id)?,
                "priority" => {
                    db.queue_set_priority(id, priority_of(change.priority.as_deref())?)?;
                }
                other => {
                    return Err(bad_request(format!(
                    "Unknown queue action `{other}`: use cancel, hold, release, first or priority."
                )))
                }
            }
            db.scheduler_event(Some(id), entry.machine.as_deref(), &change.action, who)?;
        }
        cx.runs.queue_wake.notify_one();
        Ok(view(&cx.runs)?)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MachineChange {
    pub id: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "projects::routes::double_option"
    )]
    #[schemars(with = "Option<i64>")]
    pub dedicated_cpus: Option<Option<i64>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "projects::routes::double_option"
    )]
    #[schemars(with = "Option<Vec<u32>>")]
    pub dedicated_gpus: Option<Option<Vec<u32>>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "projects::routes::double_option"
    )]
    #[schemars(with = "Option<MachineHours>")]
    pub hours: Option<Option<MachineHours>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_at_end: Option<bool>,
}

#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct MachineHours {
    pub from: i64,
    pub until: i64,
}

pub struct ChangeMachine;

impl Command for ChangeMachine {
    const NAME: &'static str = "machines.change";
    const METHOD: Option<Method> = Some(Method::POST);
    const PATH: &'static str = "/api/machines";
    type Path = ();
    type Input = MachineChange;
    type Output = QueueView;
    type Error = ApiError;
    type Cx = Cx;

    async fn handle(cx: Cx, (): (), change: MachineChange) -> Result<QueueView, ApiError> {
        if cx.chat?.is_some() {
            return Err(ApiError(
                StatusCode::FORBIDDEN,
                "Only the user changes what a machine may run.".into(),
            ));
        }
        if change
            .dedicated_cpus
            .flatten()
            .is_some_and(|cpus| !(0..=4096).contains(&cpus))
        {
            return Err(bad_request("Cores for orx must be between 0 and 4096."));
        }
        if change.hours.flatten().is_some_and(|hours| {
            !(0..1440).contains(&hours.from)
                || !(0..1440).contains(&hours.until)
                || hours.from == hours.until
        }) {
            return Err(bad_request(
                "A machine's hours need a start and a different end, each a time of day.",
            ));
        }
        {
            let store = cx.runs.store();
            let db = RunsDb(&store);
            let detail = [
                change.dedicated_cpus.map(|cpus| match cpus {
                    Some(cpus) => format!("orx may use {cpus} core(s)"),
                    None => "orx may use every core".to_string(),
                }),
                change.dedicated_gpus.as_ref().map(|gpus| match gpus {
                    Some(gpus) => format!("orx may use GPU(s) {}", crate::db::index_list(gpus)),
                    None => "orx may use every GPU".to_string(),
                }),
                change.hours.map(|hours| match hours {
                    Some(hours) => {
                        format!("on from {} to {}", clock(hours.from), clock(hours.until))
                    }
                    None => "on at any time".to_string(),
                }),
                change
                    .held
                    .map(|held| if held { "held" } else { "released" }.to_string()),
                change.stop_at_end.map(|stop| {
                    if stop {
                        "runs stop when its hours end"
                    } else {
                        "runs go on when its hours end"
                    }
                    .to_string()
                }),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("; ");
            db.machine_set(
                &change.id,
                change.dedicated_cpus,
                change.dedicated_gpus,
                change
                    .hours
                    .map(|hours| hours.map(|hours| (hours.from, hours.until))),
                change.held,
                change.stop_at_end,
            )?;
            db.scheduler_event(None, Some(&change.id), "machine", &detail)?;
        }
        cx.runs.queue_wake.notify_one();
        Ok(view(&cx.runs)?)
    }
}
