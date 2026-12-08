#!/bin/bash
# E2E visual da VIS-1 (planos como artefatos). Uso a partir de desktop/: bash e2e/frontend-planos-artefatos-rodar.sh
# Portas: Vite 1591, CDP 9391. Resultado: e2e/RESULTADO-frontend-planos-artefatos.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=frontend-planos-artefatos E2E_SCRIPT=frontend-planos-artefatos.cdp.mjs IDENTIFIER=com.vokia.desktop.e2evis1
export VITE_PORT=1591 CDP_PORT=9391
exec bash e2e/frontend-visual-rodar-comum.sh
