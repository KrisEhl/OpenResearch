use crate::commands::up::ProjectIdPath;
use crate::plane::local_plane::invoke;
use chats::commands::{EndResearch, SessionPath, StartResearch, StartResearchRequest};
use runs::commands::record::GetProjectResearch;
use system::error::{anyhow, Result};

pub async fn run(args: crate::ResearchArgs) -> Result<()> {
    let told = match args.command {
        crate::ResearchCommand::Check { project_id } => return check(project_id).await,
        crate::ResearchCommand::Start { goal } => {
            invoke::<StartResearch>(&SessionPath { id: chat()? }, &StartResearchRequest { goal })
                .await?;
            "Continuous research is on. After each of your turns, orx asks you to have a fresh reviewer check your progress and decide the next step. Run `orx research stop \"<why>\"` when the work is done."
        }
        crate::ResearchCommand::Stop { .. } => {
            invoke::<EndResearch>(&SessionPath { id: chat()? }, &()).await?;
            "Continuous research is off. End this turn with what you found and, if something blocks the work, what would unblock it."
        }
    };
    println!("{told}");
    Ok(())
}

fn chat() -> Result<String> {
    system::shell_env::launching_chat_session().ok_or_else(|| {
        anyhow!("`orx research start` and `stop` keep the chat they run in researching; run them from the agent's shell in an OpenResearch chat.")
    })
}

async fn check(project_id: Option<String>) -> Result<()> {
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
    for note in &research.notes {
        println!("Note, {}: {}", note.place, note.message);
    }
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
