#!/bin/bash
# Item 106: a barra troca de input para textarea e mantém foco e cursor. Uso a partir de desktop/: bash e2e/composer-foco-rodar.sh
# Portas: Vite 1488, CDP 9288. Resultado: e2e/RESULTADO-composer-foco.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=composer-foco E2E_SCRIPT=composer-foco.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e-composer-foco
export VITE_PORT=1488 CDP_PORT=9288 PHASES="fake"
exec bash e2e/fases-rodar.sh
