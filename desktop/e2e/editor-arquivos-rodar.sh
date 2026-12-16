#!/bin/bash
# E2E do editor de arquivos do workspace (abas, diff, edição, prévia, menu da aba, idioma). Uso a partir de desktop/: bash e2e/editor-arquivos-rodar.sh
# Portas: Vite 1619, CDP 9619. Resultado: e2e/RESULTADO-editor-arquivos.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=editor-arquivos E2E_SCRIPT=editor-arquivos.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eeditorarquivos
export VITE_PORT=1619 CDP_PORT=9619
exec bash e2e/frontend-visual-rodar-comum.sh
