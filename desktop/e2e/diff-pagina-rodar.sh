#!/bin/bash
# E2E da página de diff (mudanças, commit, desfazer, histórico, comentário de revisão, idioma). Uso a partir de desktop/: bash e2e/diff-pagina-rodar.sh
# Portas: Vite 1628, CDP 9628. Resultado: e2e/RESULTADO-diff-pagina.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=diff-pagina E2E_SCRIPT=diff-pagina.cdp.mjs IDENTIFIER=com.vokia.desktop.e2ediffpagina
export VITE_PORT=1628 CDP_PORT=9628
exec bash e2e/frontend-visual-rodar-comum.sh
