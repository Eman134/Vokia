#!/bin/bash
# Permitir sempre (regra por projeto e comando), com CLI falsa. Uso a partir de desktop/: bash e2e/permissao-sempre-rodar.sh
# Portas: Vite 1507, CDP 9307.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=permissao-sempre E2E_SCRIPT=permissao-sempre.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eapsempre
export VITE_PORT=1507 CDP_PORT=9307 PHASES="fake"
exec bash e2e/fases-rodar.sh
