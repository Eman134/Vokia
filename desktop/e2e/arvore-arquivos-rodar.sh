#!/bin/bash
# E2E do painel da árvore de arquivos (popup, filtro, teclado, menu, alterados, arrasto, idioma). Uso a partir de desktop/: bash e2e/arvore-arquivos-rodar.sh
# Portas: Vite 1625, CDP 9625. Resultado: e2e/RESULTADO-arvore-arquivos.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=arvore-arquivos E2E_SCRIPT=arvore-arquivos.cdp.mjs IDENTIFIER=com.vokia.desktop.e2earvorearquivos
export VITE_PORT=1625 CDP_PORT=9625
exec bash e2e/frontend-visual-rodar-comum.sh
