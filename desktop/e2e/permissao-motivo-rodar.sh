#!/bin/bash
# Recusa de permissão com motivo (AP-1), com CLI falsa. Uso a partir de desktop/: bash e2e/permissao-motivo-rodar.sh
# Portas: Vite 1506, CDP 9306.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=permissao-motivo E2E_SCRIPT=permissao-motivo.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eapmotivo
export VITE_PORT=1506 CDP_PORT=9306 PHASES="fake"
exec bash e2e/fases-rodar.sh
