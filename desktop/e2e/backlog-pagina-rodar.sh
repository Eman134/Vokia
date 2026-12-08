#!/bin/bash
# Etapa SD-2 (backlog real na tela). Uso a partir de desktop/: bash e2e/backlog-pagina-rodar.sh
# App Tauri real com identificador isolado; itens semeados por invoke('save_backlog_item') e linha adulterada no banco entre as fases.
# Portas: Vite 1432, CDP 9232. Resultado: e2e/RESULTADO-backlog-real.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=backlog-real E2E_SCRIPT=backlog-pagina.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e-sd2
export VITE_PORT=1432 CDP_PORT=9232 PHASES="vazio semeia reabre"
exec bash e2e/fases-rodar.sh
