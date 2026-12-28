use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::{kill_process_tree, terminate_process_group};

// Falhas possíveis:
// 1. Só o pid pai morre e o neto segue rodando.
// 2. Neto reparentado (o intermediário já saiu) escapa da varredura por ppid.
// 3. Neto que abriu grupo próprio escapa do sinal ao grupo.
// 4. O sinal ao grupo vira `kill -1` e derruba processos que não são do grupo.

fn alive(pid: u32) -> bool {
    let output = Command::new("ps").args(["-o", "stat=", "-p", &pid.to_string()]).output().expect("ps");
    let state = String::from_utf8_lossy(&output.stdout);
    !state.trim().is_empty() && !state.trim().starts_with('Z')
}

fn assert_tree_dies(script: &str) {
    let mut parent = Command::new("sh")
        .args(["-c", script])
        .process_group(0)
        .stdout(Stdio::piped())
        .spawn()
        .expect("sh");
    let mut line = String::new();
    BufReader::new(parent.stdout.take().expect("stdout")).read_line(&mut line).expect("pid do neto");
    let grandchild: u32 = line.trim().parse().expect("pid");

    kill_process_tree(parent.id());
    let _ = parent.wait();

    let deadline = Instant::now() + Duration::from_secs(5);
    while alive(grandchild) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!alive(grandchild), "neto {grandchild} sobreviveu: {script}");
}

#[test]
fn encerra_o_neto_direto() {
    assert_tree_dies("sleep 60 >/dev/null & echo $!; wait");
}

#[test]
fn encerra_o_neto_reparentado_pelo_grupo() {
    assert_tree_dies("(sleep 60 >/dev/null & echo $!); sleep 60");
}

#[test]
fn encerra_o_neto_que_abriu_grupo_proprio() {
    assert_tree_dies("setsid sleep 60 >/dev/null & echo $!; wait");
}

fn sleeper() -> std::process::Child {
    Command::new("sleep").arg("60").process_group(0).spawn().expect("sleep")
}

#[test]
fn o_sinal_ao_grupo_nao_atinge_processos_de_fora() {
    let (mut target, mut bystander) = (sleeper(), sleeper());

    terminate_process_group(target.id());
    let status = target.wait().expect("alvo");

    assert!(!status.success());
    assert!(alive(bystander.id()), "processo de fora do grupo foi encerrado");
    kill_process_tree(bystander.id());
    let _ = bystander.wait();
}

