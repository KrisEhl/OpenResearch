use super::*;
use crate::research::Research;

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
    type Cx = super::Cx;

    async fn handle(
        _: Cx,
        ProjectIdPath { id }: ProjectIdPath,
        (): (),
    ) -> std::result::Result<ProjectResearch, ApiError> {
        let store = Store::open()?;
        let project = crate::get_local_project(&store, &id)?.ok_or_else(|| not_found("project"))?;
        Ok(ProjectResearch {
            path: crate::research::FILE.to_string(),
            research: crate::research::read(&project)?,
        })
    }
}
