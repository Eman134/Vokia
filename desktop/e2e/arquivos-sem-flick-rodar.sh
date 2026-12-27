#!/bin/bash
# E2E do panel sem flick ao criar, editar e apagar arquivos. Uso a partir de desktop/: bash e2e/arquivos-sem-flick-rodar.sh
# Portas: Vite 1627, CDP 9627. Resultado: e2e/RESULTADO-arquivos-sem-flick.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=arquivos-sem-flick E2E_SCRIPT=arquivos-sem-flick.cdp.mjs IDENTIFIER=com.vokia.desktop.e2esemflick
export VITE_PORT=1627 CDP_PORT=9627
exec bash e2e/frontend-visual-rodar-comum.sh
