#!/bin/bash
# E2E dos pedidos de card do agente (BP-6). Uso a partir de desktop/: bash e2e/backlog-pedidos-rodar.sh fake
# Portas: Vite 1493, CDP 9293.
cd "$(dirname "$0")/.." || exit 9
[ "${1:-fake}" = fake ] || { echo "só o modo fake é suportado"; exit 2; }
export E2E_NAME=backlog-pedidos E2E_SCRIPT=backlog-pedidos.cdp.mjs IDENTIFIER=com.vokia.desktop.e2ebp6
export VITE_PORT=1493 CDP_PORT=9293 PHASES="fake"
exec bash e2e/fases-rodar.sh
