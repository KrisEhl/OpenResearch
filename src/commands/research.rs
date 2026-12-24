use crate::commands::up::ProjectIdPath;
use crate::plane::local_plane::invoke;
use projects::routes::research::GetProjectResearch;
use system::error::{anyhow, Result};

pub async fn run(args: crate::ResearchArgs) -> Result<()> {
    let crate::ResearchCommand::Check { project_id } = args.command;
    let project = project_id
        .as_deref()
        .unwrap_or(crate::local::resolve::CURRENT_PROJECT);
    let found = invoke::<GetProjectResearch>(
        &ProjectIdPath {
            id: project.to_owned(),
        },
        &(),
    )
    .await?;
    let Some(research) = found.research else {
        return Err(anyhow!(
            "This project has no research record yet. Write `{}` in the artifacts directory; the `orx-research-record` skill has the format.",
            found.path
        ));
    };
    if research.problems.is_empty() {
        println!("\u{2713} {} has no problems.", found.path);
        return Ok(());
    }
    let mut message = format!(
        "{} has {} to fix:",
        found.path,
        match research.problems.len() {
            1 => "1 problem".to_string(),
            count => format!("{count} problems"),
        }
    );
    for problem in &research.problems {
        message.push_str(&format!("\n- {}: {}", problem.place, problem.message));
    }
    Err(anyhow!(message))
}
