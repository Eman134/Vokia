#!/bin/bash
# E2E: o histórico do protótipo guarda a conversa real de cada turno do agente. Uso a partir de desktop/: bash e2e/prototipo-turno-historico-rodar.sh
# Portas: Vite 1582, CDP 9382. Resultado: e2e/RESULTADO-prototipo-turno-historico.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=prototipo-turno-historico E2E_SCRIPT=prototipo-turno-historico.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eprototurno
export E2E_TAURI_FLAGS=--no-watch
export VITE_PORT=1582 CDP_PORT=9382 PHASES="historico"
exec bash e2e/fases-rodar.sh
