use crate::db::Project;
use crate::orchestrator::project_context::project_label;

const PROJECTS_HEADER: &str = "Projetos cadastrados no Vokia (nome (#id): caminho): ";
const PROJECT_SEPARATOR: &str = "; ";
const PATH_SEPARATOR: &str = ": ";
const NO_FOLDER: &str = "sem pasta";

// Uma linha só: CLIs instaladas como .cmd passam por `cmd.exe /C`, que corta o argumento na primeira quebra.
pub fn projects_context(projects: &[Project]) -> Option<String> {
    if projects.is_empty() {
        return None;
    }
    let entries: Vec<String> = projects
        .iter()
        .map(|project| {
            let path = project.path.trim();
            let path = if path.is_empty() { NO_FOLDER } else { path };
            format!(
                "{}{PATH_SEPARATOR}{path}",
                project_label(&project.name, project.id)
            )
        })
        .collect();
    Some(format!("{PROJECTS_HEADER}{}", entries.join(PROJECT_SEPARATOR)))
}

#[cfg(test)]
#[path = "../../tests/pty_initial_context_tests.rs"]
mod tests;
