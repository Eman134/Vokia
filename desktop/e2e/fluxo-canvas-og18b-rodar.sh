#!/bin/bash
# E2E do ajuste visual do canvas do fluxo (OG-18). Uso a partir de desktop/: bash e2e/fluxo-canvas-og18b-rodar.sh
# Portas: Vite 1594, CDP 9394. Resultado: e2e/RESULTADO-fluxo-canvas-og18b.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=fluxo-canvas-og18b E2E_SCRIPT=fluxo-canvas-og18b.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eog18b
export VITE_PORT=1594 CDP_PORT=9394
exec bash e2e/frontend-visual-rodar-comum.sh
