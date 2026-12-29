#!/bin/bash
# E2E do seletor de branch/worktree com o git mexido por fora do app. Uso a partir de desktop/: bash e2e/seletor-refs-rodar.sh
# Portas: Vite 1642, CDP 9642. Resultado: e2e/RESULTADO-seletor-refs.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=seletor-refs E2E_SCRIPT=seletor-refs.cdp.mjs IDENTIFIER=com.vokia.desktop.e2erefs
export VITE_PORT=1642 CDP_PORT=9642
exec bash e2e/frontend-visual-rodar-comum.sh
