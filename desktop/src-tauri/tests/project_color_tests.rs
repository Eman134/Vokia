use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

struct TempDb {
    dir: PathBuf,
    db: Db,
}

impl TempDb {
    fn open() -> TempDb {
        let dir = crate::test_dirs::temp_dir().join(format!(
            "vokia-project-color-test-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::SeqCst)
        ));
        let db = Db::open(&dir).expect("o banco de teste deveria abrir");
        TempDb { dir, db }
    }

    fn project(&self) -> Project {
        self.db
            .insert_project(&NewProject {
                name: "alfa",
                symbol: "folder",
                description: "",
                path: "C:/projetos/alfa",
                origin_kind: ORIGIN_FOLDER,
                origin_repo: None,
            })
            .expect("o projeto deveria ser criado")
    }
}

impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn edit(color: &str) -> ProjectEdit {
    ProjectEdit {
        name: "alfa".into(),
        symbol: "folder".into(),
        description: String::new(),
        color: color.into(),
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
fn projeto_novo_nasce_sem_cor_gravada() {
    let temp = TempDb::open();

    assert_eq!(temp.project().color, None);
}

#[test]
fn cor_da_paleta_fica_gravada_e_volta_na_listagem() {
    let temp = TempDb::open();
    let id = temp.project().id;

    update_project(&temp.db, id, edit("teal")).expect("a cor da paleta deveria ser aceita");

    assert_eq!(
        temp.db.project(id).unwrap().color.as_deref(),
        Some("teal")
    );
}

#[test]
fn cor_fora_da_paleta_e_recusada_e_a_gravada_continua() {
    let temp = TempDb::open();
    let id = temp.project().id;
    update_project(&temp.db, id, edit("blue")).unwrap();

    for invalid in ["", "#ff00", "#gg0000", "ff0000", "Blue", "magenta"] {
        let error = update_project(&temp.db, id, edit(invalid))
            .expect_err("a cor fora da paleta deveria ser recusada");
        assert_eq!(
            serde_json::to_value(&error).unwrap()["code"],
            "InvalidColor",
            "cor {invalid:?}"
        );
    }

    assert_eq!(
        temp.db.project(id).unwrap().color.as_deref(),
        Some("blue")
    );
}

#[test]
fn patch_de_descricao_preserva_campos_omitidos_incluindo_cor_nula() {
    let temp = TempDb::open();
    let project = temp.project();
    assert_eq!(project.color, None);

    let updated = patch_project(
        &temp.db,
        project.id,
        ProjectPatch {
            description: Some("Nisruksha V3".into()),
            ..ProjectPatch::default()
        },
    )
    .expect("patch apenas de descrição deveria funcionar sem exigir cor/nome/símbolo");

    assert_eq!(updated.name, project.name);
    assert_eq!(updated.symbol, project.symbol);
    assert_eq!(updated.color, None);
    assert_eq!(updated.description, "Nisruksha V3");
}

#[test]
fn patch_aceita_cor_valida_e_preserva_em_patch_seguinte() {
    let temp = TempDb::open();
    let id = temp.project().id;

    let with_color = patch_project(
        &temp.db,
        id,
        ProjectPatch {
            color: Some("purple".into()),
            ..ProjectPatch::default()
        },
    )
    .unwrap();
    assert_eq!(with_color.color.as_deref(), Some("purple"));

    let with_desc = patch_project(
        &temp.db,
        id,
        ProjectPatch {
            description: Some("nova desc".into()),
            ..ProjectPatch::default()
        },
    )
    .unwrap();
    assert_eq!(with_desc.color.as_deref(), Some("purple"));
    assert_eq!(with_desc.description, "nova desc");
}

#[test]
fn cor_hex_do_seletor_e_aceita() {
    let temp = TempDb::open();
    let id = temp.project().id;
    update_project(&temp.db, id, edit("#ff0000")).unwrap();

    assert_eq!(temp.db.project(id).unwrap().color.as_deref(), Some("#ff0000"));
}

#[test]
fn banco_criado_com_a_coluna_de_nivel_continua_abrindo_e_aceitando_projetos() {
    let temp = TempDb::open();
    temp.db
        .conn()
        .unwrap()
        .execute_batch("ALTER TABLE projects ADD COLUMN permission_level TEXT NOT NULL DEFAULT 'liberado' CHECK (permission_level IN ('liberado','edicao','leitura'))")
        .unwrap();
    let created = temp.project();
    temp.db.conn().unwrap().execute("UPDATE projects SET permission_level = 'leitura', color = '#112233'", []).unwrap();

    let reopened = Db::open(&temp.dir).expect("banco antigo abre");
    let project = reopened.project(created.id).unwrap();
    assert_eq!((project.name.as_str(), project.color.as_deref(), project.verification_max_attempts), ("alfa", Some("#112233"), 3));
}
