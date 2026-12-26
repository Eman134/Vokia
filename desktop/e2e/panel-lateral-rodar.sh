#!/bin/bash
# E2E do panel lateral (seletor, abas, Files, edição, diff, terminal, janela estreita). Uso a partir de desktop/: bash e2e/panel-lateral-rodar.sh
# Portas: Vite 1667, CDP 9667. Resultado: e2e/RESULTADO-panel-lateral.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=panel-lateral E2E_SCRIPT=panel-lateral.cdp.mjs IDENTIFIER=com.vokia.desktop.e2epanellateral
export VITE_PORT=1667 CDP_PORT=9667
exec bash e2e/frontend-visual-rodar-comum.sh
