#!/bin/bash
# E2E do Mapa do time sobre dados reais (OR-8). Uso a partir de desktop/: bash e2e/mapa-rodar.sh fake
# Portas: Vite 1561, CDP 9361. Resultado: e2e/RESULTADO-mapa.md.
cd "$(dirname "$0")/.." || exit 9
[ "${1:-fake}" = fake ] || { echo "só o modo fake é suportado"; exit 2; }
export E2E_NAME=mapa E2E_SCRIPT=mapa.cdp.mjs IDENTIFIER=com.vokia.desktop.e2emapa
export E2E_TAURI_FLAGS=--no-watch
export VITE_PORT=1561 CDP_PORT=9361 PHASES="fake"
exec bash e2e/fases-rodar.sh
