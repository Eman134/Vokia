#!/bin/bash
# E2E do ajuste visual do canvas do fluxo (OG-18). Uso a partir de desktop/: bash e2e/fluxo-canvas-og18d-rodar.sh
# Portas: Vite 1596, CDP 9396. Resultado: e2e/RESULTADO-fluxo-canvas-og18d.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=fluxo-canvas-og18d E2E_SCRIPT=fluxo-canvas-og18d.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eog18d
export VITE_PORT=1596 CDP_PORT=9396
exec bash e2e/frontend-visual-rodar-comum.sh
