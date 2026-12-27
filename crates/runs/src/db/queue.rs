use super::schema::{home_state, machines, run_queue, runs, scheduler_events, standbys};
use super::RunsDb;
use diesel::prelude::*;
use diesel::OptionalExtension;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use system::error::Result;
use system::now_ms;

pub const WAITING: &str = "waiting";
pub const HELD: &str = "held";
pub const STARTING: &str = "starting";
pub const STARTED: &str = "started";
pub const CANCELLED: &str = "cancelled";

pub const OPEN_STATES: [&str; 3] = [WAITING, HELD, STARTING];

#[derive(Debug, Clone, Queryable, Selectable, Serialize, Deserialize, JsonSchema)]
#[diesel(table_name = run_queue)]
#[serde(rename_all = "camelCase")]
pub struct QueueEntry {
    pub id: i64,
    pub project_id: String,
    pub experiment_id: String,
    #[schemars(schema_with = "system::schema::nullable::<String>")]
    pub chat_session_id: Option<String>,
    #[schemars(schema_with = "system::schema::nullable::<String>")]
    pub machine: Option<String>,
    #[serde(skip)]
    pub args_json: String,
    pub needs_cpus: i64,
    pub needs_gpus: i64,
    #[serde(skip)]
    pub gpu_devices: Option<String>,
    #[serde(skip)]
    pub commit_sha: Option<String>,
    pub priority: i64,
    #[serde(skip)]
    pub rank: i64,
    #[serde(skip)]
    pub after_json: String,
    pub state: String,
    #[schemars(schema_with = "system::schema::nullable::<String>")]
    pub reason: Option<String>,
    #[schemars(schema_with = "system::schema::nullable::<String>")]
    pub run_id: Option<String>,
    pub resumable: bool,
    pub attempt: i64,
    #[serde(skip)]
    pub past_runs: String,
    #[schemars(schema_with = "system::schema::nullable::<i64>")]
    pub copied_at: Option<i64>,
    #[schemars(schema_with = "system::schema::nullable::<String>")]
    pub copy_error: Option<String>,
    #[serde(skip)]
    pub copy_done: bool,
    #[serde(skip)]
    pub told_lost_at: Option<i64>,
    pub stopped_for: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct After {
    pub id: String,
    pub ok: bool,
}

impl QueueEntry {
    pub fn label(&self) -> String {
        format!("Q{}", self.id)
    }

    pub fn devices(&self) -> Vec<u32> {
        indices(self.gpu_devices.as_deref())
    }

    pub fn checkpoint_name(&self) -> String {
        format!("q{}-{}", self.id, self.created_at)
    }

    pub fn checkpoint_dir(&self) -> std::path::PathBuf {
        system::paths::data_dir()
            .join("checkpoints")
            .join(self.checkpoint_name())
    }

    pub fn past(&self) -> Vec<String> {
        self.past_runs
            .split(',')
            .filter(|run| !run.is_empty())
            .map(str::to_string)
            .collect()
    }

    pub fn after(&self) -> Vec<After> {
        serde_json::from_str(&self.after_json).unwrap_or_default()
    }
}

pub fn indices(list: Option<&str>) -> Vec<u32> {
    list.unwrap_or_default()
        .split(',')
        .filter_map(|index| index.trim().parse().ok())
        .collect()
}

pub fn index_list(indices: &[u32]) -> String {
    indices
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

pub struct NewEntry<'a> {
    pub project_id: &'a str,
    pub experiment_id: &'a str,
    pub chat_session_id: Option<&'a str>,
    pub machine: Option<&'a str>,
    pub args_json: &'a str,
    pub needs_cpus: i64,
    pub needs_gpus: i64,
    pub commit_sha: Option<&'a str>,
    pub priority: i64,
    pub after: &'a [After],
    pub resumable: bool,
}

#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = home_state)]
pub struct HomeState {
    pub counter: i64,
    pub name: String,
    pub replaced_by: Option<String>,
    pub replaced_counter: Option<i64>,
    pub replaced_at: Option<i64>,
    pub rehome: bool,
}

#[derive(Debug, Clone, Queryable, Selectable)]
#[diesel(table_name = standbys)]
pub struct Standby {
    pub id: i64,
    pub target: String,
    pub created_at: i64,
    pub copied_at: Option<i64>,
    pub copy_error: Option<String>,
    pub copy_ms: Option<i64>,
}

#[derive(Debug, Clone, Default, Queryable, Selectable)]
#[diesel(table_name = machines)]
pub struct MachineRow {
    pub id: String,
    pub cpus: Option<i64>,
    pub gpus: Option<i64>,
    pub gpus_busy: Option<String>,
    pub dedicated_cpus: Option<i64>,
    pub dedicated_gpus: Option<String>,
    pub sampled_at: Option<i64>,
    pub on_from: Option<i64>,
    pub on_until: Option<i64>,
    pub held: bool,
    pub suspends: Option<i64>,
    pub stop_at_end: bool,
}

#[derive(Debug, Clone, Queryable, Selectable, Serialize, Deserialize, JsonSchema)]
#[diesel(table_name = scheduler_events)]
#[serde(rename_all = "camelCase")]
pub struct SchedulerEvent {
    pub id: i64,
    pub at: i64,
    #[schemars(schema_with = "system::schema::nullable::<i64>")]
    pub entry_id: Option<i64>,
    #[schemars(schema_with = "system::schema::nullable::<String>")]
    pub machine: Option<String>,
    pub kind: String,
    pub detail: String,
}

impl RunsDb<'_> {
    pub fn queue_insert(self, new: NewEntry<'_>) -> Result<QueueEntry> {
        let now = now_ms();
        Ok(diesel::insert_into(run_queue::table)
            .values((
                run_queue::project_id.eq(new.project_id),
                run_queue::experiment_id.eq(new.experiment_id),
                run_queue::chat_session_id.eq(new.chat_session_id),
                run_queue::machine.eq(new.machine),
                run_queue::args_json.eq(new.args_json),
                run_queue::needs_cpus.eq(new.needs_cpus),
                run_queue::needs_gpus.eq(new.needs_gpus),
                run_queue::commit_sha.eq(new.commit_sha),
                run_queue::priority.eq(new.priority),
                run_queue::resumable.eq(new.resumable),
                run_queue::rank.eq(now),
                run_queue::after_json.eq(serde_json::to_string(new.after)?),
                run_queue::state.eq(WAITING),
                run_queue::created_at.eq(now),
                run_queue::updated_at.eq(now),
            ))
            .returning(QueueEntry::as_returning())
            .get_result(&mut *self.conn())?)
    }

    pub fn queue_get(self, id: i64) -> Result<Option<QueueEntry>> {
        Ok(run_queue::table
            .find(id)
            .select(QueueEntry::as_select())
            .first(&mut *self.conn())
            .optional()?)
    }

    pub fn queue_in(self, states: &[&str]) -> Result<Vec<QueueEntry>> {
        Ok(run_queue::table
            .filter(run_queue::state.eq_any(states))
            .order((
                run_queue::priority.desc(),
                run_queue::rank.asc(),
                run_queue::id.asc(),
            ))
            .select(QueueEntry::as_select())
            .load(&mut *self.conn())?)
    }

    pub fn queue_recent(self, since: i64) -> Result<Vec<QueueEntry>> {
        Ok(run_queue::table
            .filter(run_queue::state.ne_all(OPEN_STATES))
            .filter(run_queue::updated_at.ge(since))
            .order(run_queue::updated_at.desc())
            .limit(100)
            .select(QueueEntry::as_select())
            .load(&mut *self.conn())?)
    }

    pub fn queue_open_for_experiment(self, experiment_id: &str) -> Result<Option<QueueEntry>> {
        Ok(run_queue::table
            .filter(run_queue::experiment_id.eq(experiment_id))
            .filter(run_queue::state.eq_any(OPEN_STATES))
            .select(QueueEntry::as_select())
            .first(&mut *self.conn())
            .optional()?)
    }

    pub fn queue_waiting_for_chats(self, chats: &[String]) -> Result<i64> {
        Ok(run_queue::table
            .filter(run_queue::chat_session_id.eq_any(chats))
            .filter(run_queue::state.eq(WAITING))
            .count()
            .get_result(&mut *self.conn())?)
    }

    pub fn queue_set_state(
        self,
        id: i64,
        from: &[&str],
        state: &str,
        reason: Option<&str>,
        run_id: Option<&str>,
    ) -> Result<bool> {
        let changed = diesel::update(
            run_queue::table
                .find(id)
                .filter(run_queue::state.eq_any(from)),
        )
        .set((
            run_queue::state.eq(state),
            run_queue::reason.eq(reason),
            run_queue::run_id.eq(run_id),
            run_queue::updated_at.eq(now_ms()),
        ))
        .execute(&mut *self.conn())?;
        Ok(changed == 1)
    }

    pub fn queue_set_reason(self, id: i64, reason: &str) -> Result<()> {
        diesel::update(
            run_queue::table
                .find(id)
                .filter(run_queue::state.eq(WAITING))
                .filter(run_queue::reason.is_null().or(run_queue::reason.ne(reason))),
        )
        .set((
            run_queue::reason.eq(reason),
            run_queue::updated_at.eq(now_ms()),
        ))
        .execute(&mut *self.conn())?;
        Ok(())
    }

    pub fn queue_set_priority(self, id: i64, priority: i64) -> Result<()> {
        diesel::update(run_queue::table.find(id))
            .set((
                run_queue::priority.eq(priority),
                run_queue::updated_at.eq(now_ms()),
            ))
            .execute(&mut *self.conn())?;
        Ok(())
    }

    pub fn queue_move_first(self, id: i64) -> Result<()> {
        let conn = &mut *self.conn();
        let first: Option<i64> = run_queue::table
            .filter(run_queue::state.eq_any(OPEN_STATES))
            .select(diesel::dsl::min(run_queue::rank))
            .first(conn)?;
        let top: Option<i64> = run_queue::table
            .filter(run_queue::state.eq_any(OPEN_STATES))
            .select(diesel::dsl::max(run_queue::priority))
            .first(conn)?;
        diesel::update(run_queue::table.find(id))
            .set((
                run_queue::rank.eq(first.unwrap_or_else(now_ms) - 1),
                run_queue::priority.eq(top.unwrap_or(1)),
                run_queue::updated_at.eq(now_ms()),
            ))
            .execute(conn)?;
        Ok(())
    }

    pub fn queue_run_after(self, experiment_id: &str, since: i64) -> Result<Option<String>> {
        Ok(runs::table
            .filter(runs::experiment_id.eq(experiment_id))
            .filter(runs::created_at.ge(since))
            .order(runs::created_at.asc())
            .select(runs::id)
            .first(&mut *self.conn())
            .optional()?)
    }

    pub fn machine(self, id: &str) -> Result<Option<MachineRow>> {
        Ok(machines::table
            .find(id)
            .select(MachineRow::as_select())
            .first(&mut *self.conn())
            .optional()?)
    }

    pub fn machines(self) -> Result<Vec<MachineRow>> {
        Ok(machines::table
            .order(machines::id.asc())
            .select(MachineRow::as_select())
            .load(&mut *self.conn())?)
    }

    pub fn machine_seen(self, id: &str) -> Result<()> {
        diesel::insert_into(machines::table)
            .values((machines::id.eq(id), machines::updated_at.eq(now_ms())))
            .on_conflict_do_nothing()
            .execute(&mut *self.conn())?;
        Ok(())
    }

    pub fn machine_sampled(self, id: &str, cpus: i64, gpus: i64, busy: &[u32]) -> Result<()> {
        self.machine_seen(id)?;
        diesel::update(machines::table.find(id))
            .set((
                machines::cpus.eq(cpus),
                machines::gpus.eq(gpus),
                machines::gpus_busy.eq(index_list(busy)),
                machines::sampled_at.eq(now_ms()),
            ))
            .execute(&mut *self.conn())?;
        Ok(())
    }

    pub fn machine_set(
        self,
        id: &str,
        dedicated_cpus: Option<Option<i64>>,
        dedicated_gpus: Option<Option<Vec<u32>>>,
        hours: Option<Option<(i64, i64)>>,
        held: Option<bool>,
        stop_at_end: Option<bool>,
    ) -> Result<()> {
        self.machine_seen(id)?;
        let conn = &mut *self.conn();
        let row = machines::table.find(id);
        if let Some(cpus) = dedicated_cpus {
            diesel::update(row)
                .set(machines::dedicated_cpus.eq(cpus))
                .execute(conn)?;
        }
        if let Some(gpus) = dedicated_gpus {
            diesel::update(row)
                .set(machines::dedicated_gpus.eq(gpus.as_deref().map(index_list)))
                .execute(conn)?;
        }
        if let Some(hours) = hours {
            diesel::update(row)
                .set((
                    machines::on_from.eq(hours.map(|(from, _)| from)),
                    machines::on_until.eq(hours.map(|(_, until)| until)),
                ))
                .execute(conn)?;
        }
        if let Some(held) = held {
            diesel::update(row)
                .set(machines::held.eq(held))
                .execute(conn)?;
        }
        if let Some(stop) = stop_at_end {
            diesel::update(row)
                .set(machines::stop_at_end.eq(stop))
                .execute(conn)?;
        }
        diesel::update(row)
            .set(machines::updated_at.eq(now_ms()))
            .execute(conn)?;
        Ok(())
    }

    pub fn queue_claim(self, id: i64, devices: &[u32]) -> Result<bool> {
        let changed = diesel::update(
            run_queue::table
                .find(id)
                .filter(run_queue::state.eq(WAITING)),
        )
        .set((
            run_queue::state.eq(STARTING),
            run_queue::reason.eq(None::<String>),
            run_queue::gpu_devices.eq(index_list(devices)),
            run_queue::updated_at.eq(now_ms()),
        ))
        .execute(&mut *self.conn())?;
        Ok(changed == 1)
    }

    pub fn queue_release(self, id: i64) -> Result<()> {
        diesel::update(run_queue::table.find(id).filter(run_queue::state.eq(HELD)))
            .set((
                run_queue::state.eq(WAITING),
                run_queue::reason.eq(None::<String>),
                run_queue::commit_sha.eq(None::<String>),
                run_queue::updated_at.eq(now_ms()),
            ))
            .execute(&mut *self.conn())?;
        Ok(())
    }

    pub fn queue_uncopied(self) -> Result<Vec<QueueEntry>> {
        Ok(run_queue::table
            .filter(run_queue::state.eq(STARTED))
            .filter(run_queue::copy_done.eq(false))
            .select(QueueEntry::as_select())
            .load(&mut *self.conn())?)
    }

    pub fn queue_tended(self, lost_since: i64) -> Result<Vec<(QueueEntry, compute::StoredRun)>> {
        let entries: Vec<QueueEntry> = run_queue::table
            .filter(run_queue::state.eq(STARTED))
            .filter(
                run_queue::stopped_for
                    .is_not_null()
                    .and(run_queue::updated_at.ge(lost_since))
                    .or(run_queue::run_id.eq_any(
                        runs::table
                            .filter(
                                runs::status
                                    .ne_all(["done", "failed", "cancelled", "lost"])
                                    .or(runs::status
                                        .eq("lost")
                                        .and(runs::updated_at.ge(lost_since))),
                            )
                            .select(runs::id.nullable()),
                    )),
            )
            .select(QueueEntry::as_select())
            .load(&mut *self.conn())?;
        let mut tended = Vec::new();
        for entry in entries {
            if let Some(run) = entry
                .run_id
                .as_deref()
                .map(|id| self.get_run(id))
                .transpose()?
                .flatten()
            {
                tended.push((entry, run));
            }
        }
        Ok(tended)
    }

    pub fn queue_copied(self, id: i64, error: Option<&str>, done: bool) -> Result<()> {
        diesel::update(run_queue::table.find(id))
            .set((
                run_queue::copied_at.eq(now_ms()),
                run_queue::copy_error.eq(error),
                run_queue::copy_done.eq(done),
                run_queue::updated_at.eq(now_ms()),
            ))
            .execute(&mut *self.conn())?;
        Ok(())
    }

    pub fn home(self, name: &str) -> Result<HomeState> {
        diesel::insert_or_ignore_into(home_state::table)
            .values((
                home_state::id.eq(1),
                home_state::counter.eq(1),
                home_state::name.eq(name),
            ))
            .execute(&mut *self.conn())?;
        Ok(home_state::table
            .find(1)
            .select(HomeState::as_select())
            .first(&mut *self.conn())?)
    }

    pub fn home_claim(self, counter: i64, name: &str, rehome: bool) -> Result<()> {
        self.home(name)?;
        diesel::update(home_state::table.find(1))
            .set((
                home_state::counter.eq(counter),
                home_state::name.eq(name),
                home_state::replaced_by.eq(None::<String>),
                home_state::replaced_counter.eq(None::<i64>),
                home_state::replaced_at.eq(None::<i64>),
                home_state::rehome.eq(rehome),
            ))
            .execute(&mut *self.conn())?;
        Ok(())
    }

    pub fn home_replaced(self, by: Option<(&str, i64)>) -> Result<()> {
        diesel::update(home_state::table.find(1))
            .set((
                home_state::replaced_by.eq(by.map(|(name, _)| name)),
                home_state::replaced_counter.eq(by.map(|(_, counter)| counter)),
                home_state::replaced_at.eq(by.map(|_| now_ms())),
            ))
            .execute(&mut *self.conn())?;
        Ok(())
    }

    pub fn home_rehomed(self) -> Result<()> {
        diesel::update(home_state::table.find(1))
            .set(home_state::rehome.eq(false))
            .execute(&mut *self.conn())?;
        Ok(())
    }

    pub fn standbys(self) -> Result<Vec<Standby>> {
        Ok(standbys::table
            .order(standbys::id.asc())
            .select(Standby::as_select())
            .load(&mut *self.conn())?)
    }

    pub fn standby_add(self, target: &str) -> Result<()> {
        diesel::insert_or_ignore_into(standbys::table)
            .values((
                standbys::target.eq(target),
                standbys::created_at.eq(now_ms()),
            ))
            .execute(&mut *self.conn())?;
        Ok(())
    }

    pub fn standby_remove(self, id: i64) -> Result<bool> {
        Ok(diesel::delete(standbys::table.find(id)).execute(&mut *self.conn())? > 0)
    }

    pub fn standby_copied(self, id: i64, error: Option<&str>, took_ms: i64) -> Result<()> {
        let now = now_ms();
        let update = diesel::update(standbys::table.find(id));
        match error {
            Some(error) => update
                .set(standbys::copy_error.eq(error))
                .execute(&mut *self.conn())?,
            None => update
                .set((
                    standbys::copied_at.eq(now),
                    standbys::copy_error.eq(None::<String>),
                    standbys::copy_ms.eq(took_ms),
                ))
                .execute(&mut *self.conn())?,
        };
        Ok(())
    }

    pub fn snapshot(self, path: &std::path::Path) -> Result<()> {
        store_sql::copy_into(&mut self.conn(), &path.to_string_lossy())?;
        Ok(())
    }

    pub fn queue_stopped(self, id: i64, why: &str) -> Result<()> {
        diesel::update(run_queue::table.find(id))
            .set((
                run_queue::stopped_for.eq(why),
                run_queue::updated_at.eq(now_ms()),
            ))
            .execute(&mut *self.conn())?;
        Ok(())
    }

    pub fn queue_move(self, id: i64, machine: &str) -> Result<()> {
        diesel::update(run_queue::table.find(id))
            .set((
                run_queue::machine.eq(machine),
                run_queue::updated_at.eq(now_ms()),
            ))
            .execute(&mut *self.conn())?;
        Ok(())
    }

    pub fn queue_told_lost(self, id: i64, at: Option<i64>) -> Result<()> {
        diesel::update(run_queue::table.find(id))
            .set((
                run_queue::told_lost_at.eq(at),
                run_queue::updated_at.eq(now_ms()),
            ))
            .execute(&mut *self.conn())?;
        Ok(())
    }

    pub fn queue_restart(self, id: i64, machine: &str, commit: Option<&str>) -> Result<bool> {
        let conn = &mut *self.conn();
        let Some(entry) = run_queue::table
            .find(id)
            .filter(run_queue::state.eq(STARTED))
            .select(QueueEntry::as_select())
            .first(conn)
            .optional()?
        else {
            return Ok(false);
        };
        let first: Option<i64> = run_queue::table
            .filter(run_queue::state.eq_any(OPEN_STATES))
            .select(diesel::dsl::min(run_queue::rank))
            .first(conn)?;
        let mut past = entry.past();
        past.extend(entry.run_id.clone());
        diesel::update(run_queue::table.find(id))
            .set((
                run_queue::state.eq(WAITING),
                run_queue::machine.eq(machine),
                run_queue::attempt.eq(entry.attempt + 1),
                run_queue::past_runs.eq(past.join(",")),
                run_queue::run_id.eq(None::<String>),
                run_queue::reason.eq(None::<String>),
                run_queue::gpu_devices.eq(None::<String>),
                run_queue::commit_sha.eq(commit),
                run_queue::copy_done.eq(false),
                run_queue::told_lost_at.eq(None::<i64>),
                run_queue::stopped_for.eq(None::<String>),
                run_queue::priority.eq(2),
                run_queue::rank.eq(first.unwrap_or_else(now_ms) - 1),
                run_queue::updated_at.eq(now_ms()),
            ))
            .execute(conn)?;
        Ok(true)
    }

    pub fn machine_suspends(self, id: &str, suspends: i64) -> Result<()> {
        self.machine_seen(id)?;
        diesel::update(machines::table.find(id))
            .set(machines::suspends.eq(suspends))
            .execute(&mut *self.conn())?;
        Ok(())
    }

    pub fn minute_of_day(self) -> Result<i64> {
        let now = now_ms();
        let (_, start) = self.local_day(now, 0)?;
        Ok((now - start) / 60_000)
    }

    pub fn queue_stamp(self) -> Result<(i64, Option<i64>)> {
        use diesel::dsl::{count_star, max};
        Ok(run_queue::table
            .select((count_star(), max(run_queue::updated_at)))
            .first(&mut *self.conn())?)
    }

    pub fn queue_for_run(self, run_id: &str) -> Result<Option<QueueEntry>> {
        Ok(run_queue::table
            .filter(run_queue::run_id.eq(run_id))
            .select(QueueEntry::as_select())
            .first(&mut *self.conn())
            .optional()?)
    }

    pub fn queue_starting_for_experiment(self, experiment_id: &str) -> Result<Option<QueueEntry>> {
        Ok(run_queue::table
            .filter(run_queue::experiment_id.eq(experiment_id))
            .filter(run_queue::state.eq(STARTING))
            .order(run_queue::updated_at.desc())
            .select(QueueEntry::as_select())
            .first(&mut *self.conn())
            .optional()?)
    }

    pub fn scheduler_event(
        self,
        entry_id: Option<i64>,
        machine: Option<&str>,
        kind: &str,
        detail: &str,
    ) -> Result<()> {
        diesel::insert_into(scheduler_events::table)
            .values((
                scheduler_events::at.eq(now_ms()),
                scheduler_events::entry_id.eq(entry_id),
                scheduler_events::machine.eq(machine),
                scheduler_events::kind.eq(kind),
                scheduler_events::detail.eq(detail),
            ))
            .execute(&mut *self.conn())?;
        Ok(())
    }

    pub fn scheduler_events(self, limit: i64) -> Result<Vec<SchedulerEvent>> {
        Ok(scheduler_events::table
            .order(scheduler_events::id.desc())
            .limit(limit)
            .select(SchedulerEvent::as_select())
            .load(&mut *self.conn())?)
    }
}
