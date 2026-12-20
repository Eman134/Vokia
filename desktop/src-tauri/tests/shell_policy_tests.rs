use super::needs_shell;

#[test]
fn sintaxe_de_shell_mesmo_entre_aspas_vai_para_o_shell() {
    assert!(needs_shell("rg -n 'a|b' src"));
    assert!(needs_shell("echo *.rs"));
    assert!(needs_shell("RUST_LOG=debug cargo run"));
    assert!(!needs_shell("git log --oneline -5"));
    assert!(!needs_shell("rg -n \"fn main\" src"));
}
