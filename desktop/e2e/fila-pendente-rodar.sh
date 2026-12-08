#!/bin/bash
# Mensagem pendente na conversa: prévia com Enviar agora, saída automática ao liberar. Uso a partir de desktop/: bash e2e/fila-pendente-rodar.sh
# Portas: Vite 1612, CDP 9412. Resultado: e2e/RESULTADO-fila-pendente.md.
cd "$(dirname "$0")/.." || exit 9
export E2E_NAME=fila-pendente E2E_SCRIPT=fila-pendente.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e-fila-pendente
export VITE_PORT=1612 CDP_PORT=9412 PHASES="fake"
exec bash e2e/fases-rodar.sh
