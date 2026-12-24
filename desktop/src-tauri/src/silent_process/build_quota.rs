// Cota de compilação comum a todos os agentes. Cada `cargo` abriria um job por CPU: quatro agentes disputariam 4x as
// CPUs e a memória de tantos `rustc`. Com um jobserver só, um agente sozinho usa tudo e vários dividem.
// Só no Windows: lá a cota é um semáforo nomeado; no Unix são descritores herdados, que o PTY fecha ao abrir o processo.

#[cfg(windows)]
pub use windows_quota::{build_quota_env, spawn_quota_recovery};

#[cfg(not(windows))]
pub fn build_quota_env() -> Option<(String, String)> {
    None
}

#[cfg(not(windows))]
pub fn spawn_quota_recovery() {}

#[cfg(windows)]
mod windows_quota {
    use std::process::Command;
    use std::sync::OnceLock;
    use std::time::Duration;

    use jobserver::Client;

    const RECOVERY_INTERVAL: Duration = Duration::from_secs(30);
    const BUILD_PROCESSES: &[&str] = &["cargo.exe", "rustc.exe"];

    struct BuildQuota {
        client: Client,
        env: (String, String),
        // Cada `cargo` já entra com uma vaga implícita; o semáforo guarda só as demais.
        shared_slots: usize,
    }

    impl BuildQuota {
        fn create() -> Option<Self> {
            let cpus = std::thread::available_parallelism().ok()?.get();
            let shared_slots = cpus.checked_sub(1).filter(|slots| *slots > 0)?;
            let client = Client::new(shared_slots).ok()?;
            let mut probe = Command::new("cargo");
            client.configure(&mut probe);
            let env = probe.get_envs().find_map(|(key, value)| {
                Some((key.to_str()?.to_string(), value?.to_str()?.to_string()))
            })?;
            Some(Self { client, env, shared_slots })
        }

        fn has_missing_slots(&self) -> bool {
            self.client.available().is_ok_and(|free| free < self.shared_slots)
        }

        // O semáforo recusa passar do máximo: a recusa marca o fim da reposição.
        fn refill(&self) {
            while self.client.release_raw().is_ok() {}
        }
    }

    fn quota() -> Option<&'static BuildQuota> {
        static QUOTA: OnceLock<Option<BuildQuota>> = OnceLock::new();
        QUOTA.get_or_init(BuildQuota::create).as_ref()
    }

    /// Variável de ambiente que liga os builds de um processo de agente à cota comum.
    pub fn build_quota_env() -> Option<(String, String)> {
        quota().map(|quota| quota.env.clone())
    }

    /// Um build morto à força não devolve as vagas que tinha. Sem nenhum build rodando em duas leituras seguidas,
    /// toda vaga ausente é vaga perdida.
    pub fn spawn_quota_recovery() {
        tauri::async_runtime::spawn(async {
            let mut was_quiet = false;
            loop {
                tokio::time::sleep(RECOVERY_INTERVAL).await;
                let quiet = tauri::async_runtime::spawn_blocking(|| {
                    quota().is_some_and(BuildQuota::has_missing_slots)
                        && !crate::claude::is_any_process_running(BUILD_PROCESSES)
                })
                .await
                .unwrap_or(false);
                if quiet && was_quiet {
                    if let Some(quota) = quota() {
                        quota.refill();
                    }
                }
                was_quiet = quiet;
            }
        });
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        // Falhas possíveis: a variável não chega ao cargo com nome que ele lê; vagas perdidas nunca voltam;
        // a reposição cria vagas além do limite.
        #[test]
        fn lost_slots_return_without_exceeding_the_limit() {
            let quota = BuildQuota::create().expect("máquina de teste com mais de uma CPU");
            assert_eq!(quota.env.0, "CARGO_MAKEFLAGS");
            assert!(quota.env.1.contains("--jobserver-auth="), "{}", quota.env.1);

            quota.client.acquire_raw().unwrap();
            assert!(quota.has_missing_slots());

            quota.refill();
            assert!(!quota.has_missing_slots());
            assert_eq!(quota.client.available().unwrap(), quota.shared_slots);
        }
    }
}
