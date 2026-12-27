use std::collections::HashMap;
use std::path::PathBuf;

use crate::plane::local_plane::invoke;
use runs::commands::home::{ChangeHome, GetHome, HomeChange, HomeView};
use runs::commands::standby::{this_computer, NOT_COPIED};
use serde::Deserialize;
use system::error::{anyhow, bail, Context, Result};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    from: String,
    version: String,
    data_dir: PathBuf,
    #[serde(default)]
    outside: HashMap<String, PathBuf>,
}

const MACHINE_SETTINGS: [&str; 6] = [
    "dataDir",
    "cacheDir",
    "orxBinaryPath",
    "installId",
    "harnessSnapshot",
    "acpHarnessSnapshot",
];

pub async fn run(args: crate::HomeArgs) -> Result<()> {
    let change = match args.command {
        None | Some(crate::HomeCommand::Status) => {
            print(&invoke::<GetHome>(&(), &()).await?);
            return Ok(());
        }
        Some(crate::HomeCommand::TakeOver { from, replace }) => {
            return take_over(from, replace).await
        }
        Some(crate::HomeCommand::HandOff { target }) => HomeChange {
            action: "handOff".into(),
            target: Some(target),
        },
        Some(crate::HomeCommand::Claim) => HomeChange {
            action: "claim".into(),
            target: None,
        },
    };
    print(&invoke::<ChangeHome>(&(), &change).await?);
    Ok(())
}

fn print(view: &HomeView) {
    match &view.replaced_by {
        Some(by) => println!(
            "{by} is the home. This computer ({}) no longer starts runs. `orx home claim` makes it the home again.",
            view.name
        ),
        None => println!("This computer ({}) is the home.", view.name),
    }
    if let Some(next) = &view.next {
        println!("{next}");
    }
}

fn only_copy() -> Result<PathBuf> {
    let root = system::paths::home_dir()
        .ok_or_else(|| anyhow!("This computer has no home folder."))?
        .join(".orx")
        .join("standby");
    let copies: Vec<PathBuf> = match std::fs::read_dir(&root) {
        Ok(entries) => entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.join("home").join("standby.json").is_file())
            .collect(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => bail!("Could not read {}: {error}", root.display()),
    };
    match copies.as_slice() {
        [copy] => Ok(copy.clone()),
        [] => bail!(
            "There is no standby copy under {}. Name the copy's folder with --from.",
            root.display()
        ),
        _ => bail!(
            "There are {} standby copies under {}. Name one with --from.",
            copies.len(),
            root.display()
        ),
    }
}

async fn take_over(from: Option<PathBuf>, replace: bool) -> Result<()> {
    let from = match from {
        Some(from) => from,
        None => only_copy()?,
    };
    let manifest_path = from.join("home").join("standby.json");
    let manifest: Manifest =
        serde_json::from_slice(&std::fs::read(&manifest_path).with_context(|| {
            format!(
                "{} is not a complete standby copy: {} is missing",
                from.display(),
                manifest_path.display()
            )
        })?)
        .with_context(|| format!("Could not read {}", manifest_path.display()))?;
    if manifest.version != env!("CARGO_PKG_VERSION") {
        bail!(
            "The copy was made by orx {}, and this is orx {}. Install the same version here, then take over again. Nothing was changed.",
            manifest.version,
            env!("CARGO_PKG_VERSION")
        );
    }
    let data = system::paths::data_dir();
    let mut lock = system::lock::open_lifecycle_lock()?;
    let _guard = lock.try_write().map_err(|_| {
        anyhow!(
            "orx is running on this computer. Stop it, then take over again. Nothing was changed."
        )
    })?;
    let store = data.join(store::STORE_FILE);
    let kept = if store.try_exists()? {
        if !replace {
            bail!(
                "This computer already has a store at {}. Pass --replace to take over anyway; the old store is kept beside the new one. Nothing was changed.",
                store.display()
            );
        }
        let kept = data.join(format!("store.db.before-takeover-{}", system::now_ms()));
        std::fs::rename(&store, &kept)
            .with_context(|| format!("Could not set {} aside", store.display()))?;
        for side in ["store.db-wal", "store.db-shm"] {
            let side = data.join(side);
            if side.exists() {
                std::fs::remove_file(&side)
                    .with_context(|| format!("Could not remove {}", side.display()))?;
            }
        }
        Some(kept)
    } else {
        None
    };
    let rules: Vec<String> = NOT_COPIED
        .iter()
        .map(|rule| format!("--exclude={rule}"))
        .chain(["--exclude=/moved/".to_string()])
        .collect();
    remote::ssh::push_dir(None, &from.join("data"), &data.to_string_lossy(), &rules)
        .await
        .context("Could not put the data folder in place")?;
    std::fs::copy(from.join("home").join("store.db"), &store)
        .context("Could not put the store in place")?;
    let mut mappings: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (id, old) in &manifest.outside {
        let copy = from.join("outside").join(id);
        if !copy.is_dir() {
            continue;
        }
        let new = data.join("moved").join(id);
        remote::ssh::push_dir(None, &copy, &new.to_string_lossy(), &[])
            .await
            .with_context(|| format!("Could not put {} in place", old.display()))?;
        if *old != new {
            mappings.push((old.clone(), new));
        }
    }
    if manifest.data_dir != data {
        mappings.push((manifest.data_dir.clone(), data.clone()));
    }
    let name = this_computer();
    let counter = {
        let _owner = store::claim_owner();
        if !mappings.is_empty() {
            crate::local::storage::repair_paths(&data, &mappings)
                .context("Could not point the store at this computer's folders")?;
        }
        let store = store::Store::open_at(data.clone())?;
        runs::commands::home::claim_after_takeover(&store, &name)?
    };
    let settings = system::settings::settings_path();
    let copied = from.join("home").join("settings.json");
    if !settings.exists() && copied.is_file() {
        let mut value: serde_json::Value = serde_json::from_slice(&std::fs::read(&copied)?)
            .with_context(|| format!("Could not read {}", copied.display()))?;
        if let Some(map) = value.as_object_mut() {
            for key in MACHINE_SETTINGS {
                map.remove(key);
            }
        }
        if let Some(parent) = settings.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&settings, serde_json::to_vec_pretty(&value)?)
            .with_context(|| format!("Could not write {}", settings.display()))?;
    }
    println!(
        "\u{2713} {name} is the home now (takeover {counter}), from the copy {} made.",
        manifest.from
    );
    println!("  Data folder: {}", data.display());
    if let Some(kept) = kept {
        println!("  The store that was here is kept at {}.", kept.display());
    }
    if !manifest.outside.is_empty() {
        println!(
            "  {} project folder(s) from outside the old data folder are now under {}.",
            manifest.outside.len(),
            data.join("moved").display()
        );
    }
    println!(
        "  Start it with `orx up`. Each chat's agent starts a new session from what is stored."
    );
    println!("  Not copied: agent sign-ins, ssh keys and API keys. Sign each agent in here, and make sure this computer can ssh to the machines the runs are on.");
    Ok(())
}
