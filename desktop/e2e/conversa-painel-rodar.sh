#!/bin/bash
# E2E do painel da conversa (título, feed vazio, limpar, voltar ao fim, foco em mensagem, idioma). Uso a partir de desktop/: bash e2e/conversa-painel-rodar.sh
# Portas: Vite 1620, CDP 9620. Resultado: e2e/RESULTADO-conversa-painel.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=conversa-painel E2E_SCRIPT=conversa-painel.cdp.mjs IDENTIFIER=com.vokia.desktop.e2econversapainel
export VITE_PORT=1620 CDP_PORT=9620
exec bash e2e/frontend-visual-rodar-comum.sh
