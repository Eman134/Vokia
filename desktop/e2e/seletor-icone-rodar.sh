#!/bin/bash
# E2E do seletor de ícone no Novo projeto. Uso a partir de desktop/: bash e2e/seletor-icone-rodar.sh
# Portas: Vite 1668, CDP 9668. Resultado: e2e/RESULTADO-seletor-icone.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=seletor-icone E2E_SCRIPT=seletor-icone.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eseletoricone
export VITE_PORT=1668 CDP_PORT=9668
exec bash e2e/frontend-visual-rodar-comum.sh
