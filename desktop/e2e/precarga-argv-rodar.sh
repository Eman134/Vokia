#!/bin/bash
# Uso a partir de desktop/: bash e2e/precarga-argv-rodar.sh
# Captura o argv real do app em LiveSession::open (CLI falso registra argv/cwd/papel). Portas: Vite 1426, CDP 9228.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=precarga-argv E2E_SCRIPT=precarga-argv.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e57
export VITE_PORT=1426 CDP_PORT=9228 PHASES=argv
exec bash e2e/fases-rodar.sh
