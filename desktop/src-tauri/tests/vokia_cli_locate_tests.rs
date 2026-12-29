use super::locate_beside;

// Falhas possíveis: binário instalado em usr/lib/Vokia (deb/AppImage) não é achado a partir de usr/bin;
// diretório sem o binário devolve um caminho inexistente.
#[test]
fn acha_o_vokia_cli_nos_recursos_do_pacote_linux() {
    let root = crate::test_dirs::temp_dir().join(format!("vokia-cli-locate-{}", std::process::id()));
    let bin_dir = root.join("usr").join("bin");
    let resources = root.join("usr").join("lib").join("Vokia");
    std::fs::create_dir_all(&bin_dir).expect("usr/bin");
    std::fs::create_dir_all(&resources).expect("usr/lib/Vokia");
    assert_eq!(locate_beside(&bin_dir), None);

    let cli = resources.join(if cfg!(windows) { "vokia-cli.exe" } else { "vokia-cli" });
    std::fs::write(&cli, b"").expect("vokia-cli");
    assert_eq!(locate_beside(&bin_dir), Some(cli));
    let _ = std::fs::remove_dir_all(&root);
}
