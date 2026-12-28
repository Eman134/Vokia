use std::ffi::OsString;
use std::path::PathBuf;

use super::version_manager_dirs;

// Falhas possíveis:
// 1. v9 ordenada como mais nova que v20 (ordem de texto).
// 2. Variável do gerenciador (NVM_DIR, VOLTA_HOME) ignorada.
// 3. Gerenciador ausente gera erro em vez de nenhum diretório de versão.

fn temp_home(label: &str) -> PathBuf {
    let home = crate::test_dirs::temp_dir().join(format!("vokia-vm-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("home");
    home
}

#[test]
fn lista_as_versoes_do_node_da_mais_nova_para_a_mais_antiga() {
    let home = temp_home("ordem");
    for version in ["v9.11.2", "v20.3.0", "v18.20.1"] {
        std::fs::create_dir_all(home.join(".nvm/versions/node").join(version)).expect("versão");
    }
    let dirs = version_manager_dirs(&home, |_| None);
    let nvm: Vec<_> = dirs.iter().filter(|dir| dir.starts_with(home.join(".nvm"))).collect();
    let expected: Vec<_> = ["v20.3.0", "v18.20.1", "v9.11.2"]
        .map(|version| home.join(".nvm/versions/node").join(version).join("bin"))
        .to_vec();
    assert_eq!(nvm, expected.iter().collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn respeita_as_variaveis_dos_gerenciadores() {
    let home = temp_home("env");
    let volta = home.join("outro-volta");
    let dirs = version_manager_dirs(&home, |name| {
        (name == "VOLTA_HOME").then(|| OsString::from(volta.as_os_str()))
    });
    assert!(dirs.contains(&volta.join("bin")));
    assert!(!dirs.contains(&home.join(".volta").join("bin")));
    assert!(dirs.contains(&home.join(".asdf").join("shims")));
    let _ = std::fs::remove_dir_all(&home);
}
