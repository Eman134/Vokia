use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::config::StdioMcpServerConfig;
use super::process::StdioMcpProcess;
use crate::i18n::{self, Locale};

const MAX_STARTS_IN_WINDOW: usize = 3;
const START_WINDOW: Duration = Duration::from_secs(60);

#[derive(Default)]
struct Slot {
    process: Option<Arc<StdioMcpProcess>>,
    starts: Vec<Instant>,
    initialize_params: Option<Value>,
}

// Um processo por servidor, iniciado na primeira chamada, reaproveitado e refeito quando morre ou muda de configuração.
#[derive(Default)]
pub(super) struct StdioClients {
    slots: HashMap<String, Slot>,
}

impl StdioClients {
    pub(super) fn client(
        &mut self,
        cfg: &StdioMcpServerConfig,
        locale: Locale,
    ) -> Result<(Arc<StdioMcpProcess>, Option<Arc<StdioMcpProcess>>), String> {
        let slot = self.slots.entry(cfg.name.clone()).or_default();
        if let Some(live) = slot.process.as_ref().filter(|process| process.serves(cfg)) {
            return Ok((Arc::clone(live), None));
        }
        let stale = slot.process.take();
        slot.starts.retain(|start| start.elapsed() < START_WINDOW);
        if slot.starts.len() >= MAX_STARTS_IN_WINDOW {
            if let Some(stale) = stale {
                stale.terminate();
            }
            return Err(i18n::format(
                locale,
                "mcpRelay.restartLimit",
                &[("name", &cfg.name), ("seconds", &START_WINDOW.as_secs().to_string())],
            ));
        }
        slot.starts.push(Instant::now());
        let created = StdioMcpProcess::spawn(cfg, locale)?;
        slot.process = Some(Arc::clone(&created));
        Ok((created, stale))
    }

    pub(super) fn remember_initialize(&mut self, name: &str, params: Value) {
        self.slots.entry(name.to_string()).or_default().initialize_params = Some(params);
    }

    // A CLI só se apresenta uma vez: num processo refeito, quem repete a apresentação é o relay.
    pub(super) fn initialize_params(&self, name: &str) -> Option<Value> {
        self.slots.get(name)?.initialize_params.clone()
    }

    pub(super) fn drain(&mut self) -> Vec<Arc<StdioMcpProcess>> {
        self.slots.drain().filter_map(|(_, slot)| slot.process).collect()
    }
}
