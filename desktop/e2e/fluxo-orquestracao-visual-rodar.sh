#!/bin/bash
# E2E visual da VIS-2 (Fluxo de Orquestração). Uso a partir de desktop/: bash e2e/fluxo-orquestracao-visual-rodar.sh
# Portas: Vite 1592, CDP 9392. Resultado: e2e/RESULTADO-fluxo-orquestracao-visual.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=fluxo-orquestracao-visual E2E_SCRIPT=fluxo-orquestracao-visual.cdp.mjs IDENTIFIER=com.vokia.desktop.e2evis2
export VITE_PORT=1592 CDP_PORT=9392
exec bash e2e/frontend-visual-rodar-comum.sh
