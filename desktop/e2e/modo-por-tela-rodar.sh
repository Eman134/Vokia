#!/bin/bash
# Modo de execução por tela e fechamento de menus. Uso a partir de desktop/: bash e2e/modo-por-tela-rodar.sh
# Portas: Vite 1447, CDP 9247. Resultado: e2e/RESULTADO-modo-por-tela.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=modo-por-tela E2E_SCRIPT=modo-por-tela.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e-modo-tela
export VITE_PORT=1447 CDP_PORT=9247 PHASES="modo"
exec bash e2e/fases-rodar.sh
