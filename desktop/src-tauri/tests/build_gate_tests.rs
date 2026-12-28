use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use super::{
    classify_command, max_concurrent_heavy_builds, parse_meminfo, should_defer_for_memory_pressure,
    BuildGate, CommandWeight, MemorySnapshot,
};

const GB: u64 = 1024 * 1024 * 1024;

// Falhas possíveis:
// 1. Comandos pesados encadeados (cd ... && cargo test, npx tauri build, bash e2e/*-rodar.sh) escapam da classificação.
// 2. Comandos leves contendo a palavra "cargo" como argumento (rg cargo src, echo "cargo build") são classificados como pesados.
// 3. Dois builds pesados rodam simultaneamente em um gate de 1 vaga.
// 4. Dropar/cancelar um BuildPermit não devolve a vaga, travando os próximos builds.
// 5. Pressão de memória bloqueia o primeiro build (active == 0), causando deadlock.
// 6. Cálculo de vagas retorna 0 em pouca RAM ou ultrapassa o teto em máquinas muito grandes.

#[test]
fn classifies_heavy_builds_even_when_chained_or_wrapped() {
    let heavy = [
        "cargo test --quiet -- --skip live_session",
        "cd desktop/src-tauri && cargo check --bins",
        "CARGO_TARGET_DIR=/tmp/x cargo build --release",
        "rtk cargo clippy --all-targets",
        "npx tauri build --debug --no-bundle",
        "cd desktop && npm run typecheck",
        "timeout 900 bash e2e/prototipo-importado-rodar.sh",
        "bash e2e/suite-rodar.sh canais",
        "bash -c 'cd desktop/src-tauri && cargo test --quiet'",
        "cmd /C \"cargo build --bins\"",
        "powershell -NoProfile -Command \"cargo check\"",
    ];
    for cmd in heavy {
        assert_eq!(
            classify_command(cmd),
            CommandWeight::HeavyBuild,
            "esperava HeavyBuild para: {cmd}"
        );
    }
}

#[test]
fn keeps_light_commands_unthrottled_even_when_mentioning_cargo() {
    let light = [
        "git status --short",
        "rg -n cargo desktop/src-tauri/src/",
        "echo \"cargo build\"",
        "ls -la desktop/src-tauri",
        "cargo metadata --no-deps",
        "npm view @discordjs/ws version",
    ];
    for cmd in light {
        assert_eq!(
            classify_command(cmd),
            CommandWeight::Light,
            "esperava Light para: {cmd}"
        );
    }
}

#[test]
fn adaptive_slots_scale_with_ram_and_clamp_safely() {
    assert_eq!(max_concurrent_heavy_builds(None), 1);
    assert_eq!(max_concurrent_heavy_builds(Some(8 * GB)), 1);
    assert_eq!(max_concurrent_heavy_builds(Some(16 * GB)), 1);
    assert_eq!(max_concurrent_heavy_builds(Some(24 * GB)), 2);
    assert_eq!(max_concurrent_heavy_builds(Some(32 * GB)), 2);
    assert_eq!(max_concurrent_heavy_builds(Some(48 * GB)), 4);
    assert_eq!(max_concurrent_heavy_builds(Some(128 * GB)), 4);
}

#[test]
fn memory_pressure_never_blocks_first_build_but_defers_parallel_ones() {
    let low_ram = Some(MemorySnapshot {
        total_bytes: 16 * GB,
        available_bytes: GB,
    });
    let plenty_ram = Some(MemorySnapshot {
        total_bytes: 32 * GB,
        available_bytes: 10 * GB,
    });
    assert!(!should_defer_for_memory_pressure(0, low_ram));
    assert!(should_defer_for_memory_pressure(1, low_ram));
    assert!(!should_defer_for_memory_pressure(1, plenty_ram));
    assert!(!should_defer_for_memory_pressure(1, None));
}

#[tokio::test]
async fn single_slot_gate_serializes_builds_and_releases_on_drop() {
    let gate = Arc::new(BuildGate::with_slots(1));
    let in_flight = Arc::new(AtomicUsize::new(0));
    let peak = Arc::new(AtomicUsize::new(0));

    let mut handles = Vec::new();
    for _ in 0..3 {
        let gate = Arc::clone(&gate);
        let in_flight = Arc::clone(&in_flight);
        let peak = Arc::clone(&peak);
        handles.push(tokio::spawn(async move {
            let _permit = gate.acquire_with_memory_probe(|| None).await;
            let current = in_flight.fetch_add(1, Ordering::SeqCst) + 1;
            peak.fetch_max(current, Ordering::SeqCst);
            tokio::time::sleep(Duration::from_millis(25)).await;
            in_flight.fetch_sub(1, Ordering::SeqCst);
        }));
    }

    for handle in handles {
        handle.await.unwrap();
    }

    assert_eq!(peak.load(Ordering::SeqCst), 1);
    assert_eq!(gate.active_count(), 0);
}

// Falhas possíveis: valor em kB lido como bytes; `MemFree` confundido com `MemAvailable`;
// campo ausente virando zero e travando builds paralelos para sempre.
#[test]
fn le_a_memoria_do_proc_meminfo_em_bytes() {
    let meminfo = "MemTotal:       16384 kB\nMemFree:          128 kB\nMemAvailable:    8192 kB\n";
    let expected = MemorySnapshot { total_bytes: 16384 * 1024, available_bytes: 8192 * 1024 };
    assert_eq!(parse_meminfo(meminfo), Some(expected));
    assert_eq!(parse_meminfo("MemTotal: 16384 kB\n"), None);
    assert_eq!(parse_meminfo(""), None);
}
