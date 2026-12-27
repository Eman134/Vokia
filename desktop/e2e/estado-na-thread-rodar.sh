#!/bin/bash
# E2E do lugar em que o estado de cada agente aparece. Uso a partir de desktop/: bash e2e/estado-na-thread-rodar.sh
# Portas: Vite 1684, CDP 9684. Resultado: e2e/RESULTADO-estado-na-thread.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=estado-na-thread E2E_SCRIPT=estado-na-thread.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eestadonathread
export VITE_PORT=1684 CDP_PORT=9684 E2E_EMIT_EVENTS=1
exec bash e2e/frontend-visual-rodar-comum.sh
