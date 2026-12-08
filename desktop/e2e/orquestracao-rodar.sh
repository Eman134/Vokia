#!/bin/bash
# E2E da OR-8 (camadas, regras e limites da orquestração). Uso a partir de desktop/: bash e2e/orquestracao-rodar.sh fake
# Portas: Vite 1560, CDP 9360. Resultado: e2e/RESULTADO-orquestracao.md.
cd "$(dirname "$0")/.." || exit 9
[ "${1:-fake}" = fake ] || { echo "só o modo fake é suportado"; exit 2; }
export E2E_NAME=orquestracao E2E_SCRIPT=orquestracao.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eorq
export E2E_TAURI_FLAGS=--no-watch
export VITE_PORT=1560 CDP_PORT=9360 PHASES="fake"
exec bash e2e/fases-rodar.sh
