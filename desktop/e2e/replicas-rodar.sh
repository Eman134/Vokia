#!/bin/bash
# E2E de aceite da OR-10 (réplicas). Uso a partir de desktop/: bash e2e/replicas-rodar.sh
# Portas: Vite 1572, CDP 9372. Resultado: e2e/RESULTADO-replicas.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=replicas E2E_SCRIPT=replicas.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eorq10
export E2E_TAURI_FLAGS=--no-watch
export VITE_PORT=1572 CDP_PORT=9372 PHASES="replicas"
exec bash e2e/fases-rodar.sh
