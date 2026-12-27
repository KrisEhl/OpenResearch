use api::{not_found, ApiError, Command, Method, ProjectIdPath};
use projects::research::{Research, ResearchProblem};
use serde::{Deserialize, Serialize};
use store::{LocalProject, Store};
use system::error::Result;

use super::Cx;
use crate::db::{is_terminal_status, RunsDb};

const UNUSED_WITHIN_MS: i64 = 14 * 24 * 60 * 60 * 1000;

fn queue_labels(text: &str) -> Vec<i64> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter_map(|word| word.strip_prefix('Q')?.parse().ok())
        .collect()
}

pub fn read(store: &Store, project: &LocalProject) -> Result<Option<Research>> {
    let Some(mut research) = projects::research::read(project)? else {
        return Ok(None);
    };
    let db = RunsDb(store);
    let experiments = crate::db::experiments(store, &project.id)?;
    let mut rested: Vec<String> = Vec::new();
    for finding in &research.findings {
        for name in finding
            .rests_on
            .iter()
            .filter_map(|rest| rest.strip_prefix("run "))
        {
            let name = name.trim();
            rested.push(name.to_string());
            let known = experiments
                .iter()
                .any(|experiment| experiment.slug == name || experiment.id == name)
                || db.get_run(name)?.is_some();
            if !known {
                research.problems.push(ResearchProblem {
                    place: finding.id.clone(),
                    message: format!(
                        "Rests on run {name}, and this project has no experiment with that slug. `orx experiment-tree` lists them."
                    ),
                });
            }
        }
    }
    for step in &research.next {
        for id in queue_labels(step) {
            if db.queue_get(id)?.is_none() {
                research.problems.push(ResearchProblem {
                    place: "## Next".into(),
                    message: format!(
                        "Names Q{id}, which is not in the queue. `orx queue` shows what waits."
                    ),
                });
            }
        }
    }
    let since = system::now_ms() - UNUSED_WITHIN_MS;
    for experiment in &experiments {
        let named = |name: &String| name == &experiment.slug || name == &experiment.id;
        if rested.iter().any(named) || research.unused.iter().any(|unused| named(&unused.run)) {
            continue;
        }
        let finished = db
            .list_runs_by_experiment(&experiment.id)?
            .into_iter()
            .any(|run| {
                run.status == "done" && is_terminal_status(&run.status) && run.updated_at >= since
            });
        if finished {
            research.notes.push(ResearchProblem {
                place: format!("run {}", experiment.slug),
                message: "It finished and no finding rests on it. Name it in a finding's `Rests on`, or list it under `## Runs not used` with the reason.".into(),
            });
        }
    }
    Ok(Some(research))
}

#[derive(Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProjectResearch {
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub research: Option<Research>,
}

pub struct GetProjectResearch;

impl Command for GetProjectResearch {
    const NAME: &'static str = "projects.research";
    const METHOD: Option<Method> = Some(Method::GET);
    const PATH: &'static str = "/api/projects/{id}/research";
    type Path = ProjectIdPath;
    type Input = ();
    type Output = ProjectResearch;
    type Error = ApiError;
    type Cx = Cx;

    async fn handle(
        cx: Cx,
        ProjectIdPath { id }: ProjectIdPath,
        (): (),
    ) -> std::result::Result<ProjectResearch, ApiError> {
        let store = cx.runs.store();
        let project =
            projects::get_local_project(&store, &id)?.ok_or_else(|| not_found("project"))?;
        Ok(ProjectResearch {
            path: projects::research::FILE.to_string(),
            research: read(&store, &project)?,
        })
    }
}
