#!/bin/bash
# E2E do erro da thread (persistência e dispensa). Uso a partir de desktop/: bash e2e/erro-da-thread-rodar.sh
# Portas: Vite 1694, CDP 9694. Resultado: e2e/RESULTADO-erro-da-thread.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=erro-da-thread E2E_SCRIPT=erro-da-thread.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eerrodathread
export VITE_PORT=1694 CDP_PORT=9694
exec bash e2e/frontend-visual-rodar-comum.sh
