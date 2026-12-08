#!/bin/bash
# ERR-1: balão de erro de pedido na Actionbar, em 1440 e 375 px, com CLI falsa. Uso a partir de desktop/: bash e2e/erro-balao-rodar.sh
# Portas: Vite 1508, CDP 9308.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=erro-balao E2E_SCRIPT=erro-balao.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eerrobalao
export VITE_PORT=1508 CDP_PORT=9308 PHASES="fake"
exec bash e2e/fases-rodar.sh
