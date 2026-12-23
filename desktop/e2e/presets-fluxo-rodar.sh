#!/bin/bash
# E2E dos presets de time na página de fluxos. Uso a partir de desktop/: bash e2e/presets-fluxo-rodar.sh
# Portas: Vite 1671, CDP 9671. Resultado: e2e/RESULTADO-presets-fluxo.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=presets-fluxo E2E_SCRIPT=presets-fluxo.cdp.mjs IDENTIFIER=com.vokia.desktop.e2epresetsfluxo
export VITE_PORT=1671 CDP_PORT=9671
exec bash e2e/frontend-visual-rodar-comum.sh
