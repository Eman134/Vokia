#!/bin/bash
# Roteiro da Etapa 51A (persistência SQLite). Uso a partir de desktop/: bash e2e/persistencia-rodar.sh
# Portas: Vite 1431, CDP 9233.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=persistencia E2E_SCRIPT=persistencia.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e51a
export VITE_PORT="${PERSIST_VITE_PORT:-1431}" CDP_PORT="${PERSIST_CDP_PORT:-9233}"
export PHASES="${PERSIST_PHASES:-fresh reabrir1 reabrir2 limite vazio corrompido arquivo-somente-leitura pasta-sem-permissao}"
exec bash e2e/fases-rodar.sh
