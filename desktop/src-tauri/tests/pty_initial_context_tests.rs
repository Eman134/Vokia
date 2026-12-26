use super::projects_context;
use crate::db::Project;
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
