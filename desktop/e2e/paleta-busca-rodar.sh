#!/bin/bash
# E2E da busca global (Ctrl+K): prefixos, chips, ações, recentes, resultados do banco e idioma. Uso a partir de desktop/: bash e2e/paleta-busca-rodar.sh
# Portas: Vite 1623, CDP 9623. Resultado: e2e/RESULTADO-paleta-busca.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=paleta-busca E2E_SCRIPT=paleta-busca.cdp.mjs IDENTIFIER=com.vokia.desktop.e2epaletabusca
export VITE_PORT=1623 CDP_PORT=9623
exec bash e2e/frontend-visual-rodar-comum.sh
