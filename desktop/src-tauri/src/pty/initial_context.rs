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
mod tests {
    use super::*;
    use crate::permissions::PermissionLevel;

    fn project(id: i64, name: &str, path: &str) -> Project {
        Project {
            id,
            name: name.to_string(),
            path: path.to_string(),
            selected: false,
            created_at: 0,
            symbol: String::new(),
            description: String::new(),
            origin_kind: crate::db::ORIGIN_FOLDER.to_string(),
            origin_repo: None,
            pinned: false,
            last_activity_at: None,
            permission_level: PermissionLevel::Edicao,
            color: None,
            setup_command: None,
            teardown_command: None,
            worktree_copy_paths: None,
            worktree_cache_node: false,
            worktree_cache_rust: false,
            verification_commands: None,
            verification_max_attempts: 3,
        }
    }

    #[test]
    fn lists_every_project_with_id_and_path_in_one_line() {
        let context = projects_context(&[
            project(1, "Vokia", "C:/Projetos/Vokia"),
            project(2, "Vokia", "C:/Projetos/Vokia-site"),
            project(3, "Rascunho", " "),
        ])
        .unwrap();
        assert_eq!(
            context,
            "Projetos cadastrados no Vokia (nome (#id): caminho): Vokia (#1): C:/Projetos/Vokia; \
             Vokia (#2): C:/Projetos/Vokia-site; Rascunho (#3): sem pasta"
        );
        assert!(!context.contains('\n'));
    }

    #[test]
    fn omits_context_without_projects() {
        assert_eq!(projects_context(&[]), None);
    }
}
