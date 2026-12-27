use crate::plane::local_plane::invoke;
use runs::commands::queue::{ChangeQueue, GetQueue, QueueChange, QueueItem, QueueView};
use system::error::Result;

pub async fn run(args: crate::QueueArgs) -> Result<()> {
    let (id, action, priority, machine) = match args.command {
        None | Some(crate::QueueCommand::List) => {
            print(&invoke::<GetQueue>(&(), &()).await?);
            return Ok(());
        }
        Some(crate::QueueCommand::Cancel { id }) => (id, "cancel", None, None),
        Some(crate::QueueCommand::Hold { id }) => (id, "hold", None, None),
        Some(crate::QueueCommand::Release { id }) => (id, "release", None, None),
        Some(crate::QueueCommand::First { id }) => (id, "first", None, None),
        Some(crate::QueueCommand::Priority { id, level }) => (id, "priority", Some(level), None),
        Some(crate::QueueCommand::Restart { id, on }) => (id, "restart", None, on),
    };
    let view = invoke::<ChangeQueue>(
        &(),
        &QueueChange {
            id: id.clone(),
            action: action.into(),
            priority,
            machine,
        },
    )
    .await?;
    println!("\u{2713} {id}: {action} done.");
    print(&view);
    Ok(())
}

fn line(item: &QueueItem) -> String {
    let entry = &item.entry;
    let mut line = format!(
        "{}  {}  {}  on {}",
        item.label,
        entry.state,
        item.experiment,
        item.machine_name.as_deref().unwrap_or("its own backend"),
    );
    if let Some(reason) = entry.reason.as_deref().filter(|reason| !reason.is_empty()) {
        line.push_str(&format!("  ({reason})"));
    }
    if let Some(run) = &entry.run_id {
        line.push_str(&format!("  run {run}"));
    }
    if entry.attempt > 1 {
        line.push_str(&format!("  attempt {}", entry.attempt));
    }
    if let Some(error) = &entry.copy_error {
        line.push_str(&format!("  (checkpoints not copied home: {error})"));
    }
    line
}

fn print(view: &QueueView) {
    println!("Machines:");
    for machine in &view.machines {
        let total = machine.dedicated_cpus.or(machine.cpus);
        let gpus = machine
            .dedicated_gpus
            .as_ref()
            .map(Vec::len)
            .or(machine.gpus.map(|gpus| gpus as usize));
        println!(
            "  {}: {} running, cores {} of {} in use, GPUs {} of {} in use, {} waiting{}",
            machine.name,
            machine.runs.len(),
            machine.used_cpus,
            total.map_or_else(|| "?".to_string(), |total| total.to_string()),
            machine.used_gpus.len(),
            gpus.map_or_else(|| "?".to_string(), |gpus| gpus.to_string()),
            machine.waiting,
            match (machine.held, machine.reach.as_deref()) {
                (true, _) => ", held",
                (_, Some("unreachable")) => ", cannot be reached",
                (_, Some("needsAuth")) => ", needs the user to sign in again",
                _ => "",
            },
        );
        if let (Some(from), Some(until)) = (machine.on_from, machine.on_until) {
            println!(
                "    on from {} to {}; runs start only then",
                runs::commands::queue::clock(from),
                runs::commands::queue::clock(until)
            );
        }
    }
    if view.open.is_empty() {
        println!("Queue: empty.");
    } else {
        println!("Queue, in the order it will start:");
        for item in &view.open {
            println!("  {}", line(item));
        }
    }
    if !view.stuck.is_empty() {
        println!("Runs only the user can restart:");
        for run in &view.stuck {
            println!(
                "  {}  run {}  on {}: {}; {}",
                run.label,
                run.run_id,
                run.machine_name,
                match run.cause.as_str() {
                    "lost" => "lost",
                    "held" => "its machine is held",
                    "hours" => "stopped when its machine's hours ended",
                    _ => "its machine does not answer",
                },
                match (run.resumable, run.saved) {
                    (true, true) => "resumable, checkpoints are on this computer",
                    (true, false) => "resumable, no checkpoint on this computer yet",
                    (false, _) => "not resumable, a restart starts from zero",
                }
            );
        }
    }
    for run in &view.quiet {
        println!(
            "Run {} has printed nothing since {}.",
            run.run_id,
            system::iso8601_utc(run.since)
        );
    }
    if !view.recent.is_empty() {
        println!("Last 24 hours:");
        for item in view.recent.iter().take(10) {
            println!("  {}", line(item));
        }
    }
}
