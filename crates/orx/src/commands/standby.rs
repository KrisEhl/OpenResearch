use crate::plane::local_plane::invoke;
use runs::commands::standby::{ChangeStandbys, GetStandbys, StandbyChange, StandbysView};
use system::error::Result;

pub async fn run(args: crate::StandbyArgs) -> Result<()> {
    let change = match args.command {
        None | Some(crate::StandbyCommand::List) => {
            print(&invoke::<GetStandbys>(&(), &()).await?);
            return Ok(());
        }
        Some(crate::StandbyCommand::Add { target }) => StandbyChange {
            action: "add".into(),
            target: Some(target),
            id: None,
        },
        Some(crate::StandbyCommand::Remove { id }) => StandbyChange {
            action: "remove".into(),
            target: None,
            id: Some(id),
        },
        Some(crate::StandbyCommand::Copy) => StandbyChange {
            action: "copy".into(),
            target: None,
            id: None,
        },
    };
    let copying = change.action != "remove";
    let view = invoke::<ChangeStandbys>(&(), &change).await?;
    if copying {
        println!("\u{2713} Copying now. `orx standby` shows when it is done.");
    }
    print(&view);
    Ok(())
}

fn print(view: &StandbysView) {
    if view.standbys.is_empty() {
        println!(
            "No standby. Add one with `orx standby add ssh:<machine>` or `orx standby add <folder>`."
        );
        return;
    }
    let now = system::now_ms();
    for standby in &view.standbys {
        let age = match standby.copied_at {
            Some(at) => format!("copied {} min ago", (now - at).max(0) / 60_000),
            None => "not copied yet".to_string(),
        };
        let mut line = format!("{}  {}  {age}", standby.id, standby.place);
        if standby.copying {
            line.push_str("  (copying now)");
        }
        if standby.old {
            line.push_str("  (old: no copy in the last 30 minutes)");
        }
        if let Some(error) = &standby.copy_error {
            line.push_str(&format!("  last try failed: {error}"));
        }
        println!("{line}");
    }
}
