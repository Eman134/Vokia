#!/bin/bash
# E2E da mensagem mandada com o turno em andamento. Uso a partir de desktop/: bash e2e/mensagem-no-turno-rodar.sh
# Portas: Vite 1686, CDP 9686. Resultado: e2e/RESULTADO-mensagem-no-turno.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=mensagem-no-turno E2E_SCRIPT=mensagem-no-turno.cdp.mjs IDENTIFIER=com.vokia.desktop.e2emensagemnoturno
export VITE_PORT=1686 CDP_PORT=9686 E2E_EMIT_EVENTS=1
exec bash e2e/frontend-visual-rodar-comum.sh
