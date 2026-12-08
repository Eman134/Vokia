#!/bin/bash
# Item 107 (CLI ausente ou não logada, com "Verificar de novo"). Uso a partir de desktop/: bash e2e/cli-problema-rodar.sh
# App Tauri real: a fase "ausente" sobe sem o codex no PATH; "texto" sobe com HOME vazio e sem credenciais (provedor sem login).
# Portas: Vite 1487, CDP 9287. Resultado: e2e/RESULTADO-cli-problema.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=cli-problema E2E_SCRIPT=cli-problema.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e-cli-problema
export VITE_PORT=1487 CDP_PORT=9287 PHASES="ausente texto" E2E_FAKE_HOME_PHASE="texto" E2E_NO_PROGRAMS="ausente=codex"
bash e2e/fases-rodar.sh
