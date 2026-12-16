#!/bin/bash
# E2E da página Agentes (filtros, seções, arrasto, ficha, janela avançada, idioma). Uso a partir de desktop/: bash e2e/agentes-painel-rodar.sh
# Portas: Vite 1618, CDP 9618. Resultado: e2e/RESULTADO-agentes-painel.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=agentes-painel E2E_SCRIPT=agentes-painel.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eagentespainel
export VITE_PORT=1618 CDP_PORT=9618
exec bash e2e/frontend-visual-rodar-comum.sh
