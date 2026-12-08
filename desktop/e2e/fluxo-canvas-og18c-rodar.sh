#!/bin/bash
# E2E do ajuste visual do canvas do fluxo (OG-18). Uso a partir de desktop/: bash e2e/fluxo-canvas-og18c-rodar.sh
# Portas: Vite 1595, CDP 9395. Resultado: e2e/RESULTADO-fluxo-canvas-og18c.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=fluxo-canvas-og18c E2E_SCRIPT=fluxo-canvas-og18c.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eog18c
export VITE_PORT=1595 CDP_PORT=9395
exec bash e2e/frontend-visual-rodar-comum.sh
