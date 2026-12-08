#!/bin/bash
# Etapa 50B, critério 5. Uso a partir de desktop/: bash e2e/time-dinamico-falha-rodar.sh
cd "$(dirname "$0")/.." || exit 9
node e2e/time-dinamico-falha.cdp.mjs pre || exit 1
bash e2e/time-dinamico-app.sh start || { node e2e/time-dinamico-falha.cdp.mjs post; exit 1; }
node e2e/time-dinamico-falha.cdp.mjs run
CODE=$?
bash e2e/time-dinamico-app.sh stop > /dev/null 2>&1
sleep 3
node e2e/time-dinamico-falha.cdp.mjs post
exit $CODE
