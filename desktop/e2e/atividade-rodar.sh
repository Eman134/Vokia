#!/bin/bash
# E2E AT-5 (atividade e pensando na conversa). Uso a partir de desktop/: bash e2e/atividade-rodar.sh [sufixo-do-controle-negativo]
# Com sufixo, a saída vai para evidencias-atividade-<sufixo> e o relatório não sobrescreve RESULTADO-atividade.md. Portas: Vite 1484, CDP 9284.
cd "$(dirname "$0")/.." || exit 9
SUFFIX="${1:-}"
export E2E_NAME="atividade${SUFFIX:+-$SUFFIX}" E2E_SCRIPT=atividade.cdp.mjs IDENTIFIER=com.vokia.desktop.e2eatividade
export E2E_RESULT="${SUFFIX:+e2e/evidencias-$E2E_NAME/RESULTADO.md}"
export VITE_PORT=1484 CDP_PORT=9284 PHASES="fake"
exec bash e2e/fases-rodar.sh
