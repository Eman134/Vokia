#!/bin/bash
# E2E da seleção de projeto e da dica de troca ao criar o segundo projeto. Uso a partir de desktop/: bash e2e/selecao-projeto-rodar.sh
# Portas: Vite 1638, CDP 9638. Resultado: e2e/RESULTADO-selecao-projeto.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=selecao-projeto E2E_SCRIPT=selecao-projeto.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eselecao
export VITE_PORT=1638 CDP_PORT=9638
exec bash e2e/frontend-visual-rodar-comum.sh
