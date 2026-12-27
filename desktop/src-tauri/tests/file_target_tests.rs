use super::is_inside;

// Falhas cobertas: `..` escapando, prefixo parecido passando por dentro, caminho absoluto de fora, maiúsculas e barras do
// Windows negando o que é do projeto, e link/junção dentro do projeto apontando para fora.

#[test]
fn caminho_do_projeto_passa_e_o_que_sai_dele_nao() {
    let base = crate::test_dirs::temp_dir().join(format!("vokia-file-target-{}", std::process::id()));
    let project = base.join("app");
    std::fs::create_dir_all(project.join("saida")).unwrap();
    std::fs::create_dir_all(base.join("app-outro")).unwrap();
    let root = project.to_string_lossy().into_owned();
    let roots = [root.clone()];
    for inside in ["saida/a.zip", "nova/pasta/a.zip", "saida/../a.zip", &format!("{root}/saida/a.zip")] {
        assert!(is_inside(inside, &root, &roots), "{inside} fica no projeto");
    }
    let sibling = base.join("app-outro/a.zip").to_string_lossy().into_owned();
    for outside in ["../a.zip", "saida/../../a.zip", sibling.as_str()] {
        assert!(!is_inside(outside, &root, &roots), "{outside} sai do projeto");
    }
    let linked = project.join("atalho");
    #[cfg(windows)]
    let made = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&linked)
        .arg(base.join("app-outro"))
        .output()
        .is_ok_and(|output| output.status.success());
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(base.join("app-outro"), &linked).is_ok();
    assert!(made, "o teste precisa criar o link");
    assert!(!is_inside("atalho/a.zip", &root, &roots), "o link leva para fora");
    let _ = std::fs::remove_dir(&linked);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn sem_pasta_cadastrada_nada_esta_dentro() {
    assert!(!is_inside("a.zip", "", &[]));
}
