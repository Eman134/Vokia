#!/bin/bash
# Item 107 (erros das CLIs com UX clara). Uso a partir de desktop/: bash e2e/erros-cli-rodar.sh
# App Tauri real com identificador isolado e CLI falso que cai com saída técnica. Portas: Vite 1486, CDP 9286. Resultado: e2e/RESULTADO-erros-cli.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=erros-cli E2E_SCRIPT=erros-cli.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e-erros-cli
export VITE_PORT=1486 CDP_PORT=9286 PHASES="pilha limite limite-data login"
bash e2e/fases-rodar.sh
