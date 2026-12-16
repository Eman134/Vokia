use std::path::PathBuf;

use crate::i18n::Locale;

use super::access::WorkspaceRoot;
use super::git_parse::{parse_hunk_header, parse_porcelain_z, parse_unified_diff};

#[test]
fn bloqueia_path_traversal_fora_da_raiz() {
    let root = WorkspaceRoot { path: PathBuf::from("C:/repo"), locale: Locale::PtBr };
    assert!(root.join(Some("../segredo.txt")).is_err());
    assert!(root.join(Some("src/main.rs")).is_ok());
}

#[test]
fn interpreta_porcelain_z_com_espacos_e_untracked() {
    let raw = b" M src/app.ts\0?? novo arquivo.md\0A  added.rs\0";
    let parsed = parse_porcelain_z(raw);
    assert_eq!(parsed.len(), 3);
    assert_eq!(parsed[0].path, "added.rs");
    assert_eq!(parsed[0].status, "added");
    assert_eq!(parsed[1].path, "novo arquivo.md");
    assert_eq!(parsed[1].status, "untracked");
    assert_eq!(parsed[2].path, "src/app.ts");
    assert_eq!(parsed[2].status, "modified");
}

#[test]
fn interpreta_unified_diff_com_numeros_de_linha() {
    let diff = "\
diff --git a/a.txt b/a.txt
--- a/a.txt
+++ b/a.txt
@@ -10,3 +10,3 @@
 ctx
-old
+new";
    assert_eq!(parse_hunk_header("@@ -10,3 +10,3 @@"), Some((10, 10)));
    let lines = parse_unified_diff(diff);
    assert_eq!(lines.len(), 4);
    assert_eq!(lines[0].kind, "hunk");
    assert_eq!(lines[1].kind, "ctx");
    assert_eq!(lines[1].old_line, Some(10));
    assert_eq!(lines[2].kind, "del");
    assert_eq!(lines[2].old_line, Some(11));
    assert_eq!(lines[3].kind, "add");
    assert_eq!(lines[3].new_line, Some(11));
}
