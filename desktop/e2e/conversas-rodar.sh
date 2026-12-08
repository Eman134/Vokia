#!/bin/bash
# E2E 32T da página Conversas. Uso a partir de desktop/: bash e2e/conversas-rodar.sh fake
# Portas: Vite 1499, CDP 9299.
cd "$(dirname "$0")/.." || exit 9
[ "${1:-fake}" = fake ] || { echo "só o modo fake é suportado"; exit 2; }
export E2E_NAME=conversas E2E_SCRIPT=conversas.cdp.mjs IDENTIFIER=com.vokia.desktop.e2econv
export VITE_PORT=1499 CDP_PORT=9299 PHASES="fake"
exec bash e2e/fases-rodar.sh
