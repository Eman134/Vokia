#!/bin/bash
# E2E: perguntas no texto viram decisão curta, com uma nova rodada para o agente seguir o formato. Uso a partir de desktop/: bash e2e/decisao-curta-rodar.sh
# Portas: Vite 1583, CDP 9383. Resultado: e2e/RESULTADO-decisao-curta.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=decisao-curta E2E_SCRIPT=decisao-curta.cdp.mjs IDENTIFIER=com.vokia.desktop.e2edeccurta
export E2E_TAURI_FLAGS=--no-watch
export VITE_PORT=1583 CDP_PORT=9383 PHASES="formato"
exec bash e2e/fases-rodar.sh
