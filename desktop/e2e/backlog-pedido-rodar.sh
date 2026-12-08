#!/bin/bash
# Etapa BP-2 (diálogo Novo pedido). Uso a partir de desktop/: bash e2e/backlog-pedido-rodar.sh
# Portas: Vite 1433, CDP 9233. Resultado: e2e/RESULTADO-backlog-pedido.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=backlog-pedido E2E_SCRIPT=backlog-pedido.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e-bp2
export VITE_PORT=1433 CDP_PORT=9233 PHASES="novo virar"
exec bash e2e/fases-rodar.sh
