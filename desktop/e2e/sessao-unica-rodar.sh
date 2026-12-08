#!/bin/bash
# E2E da sessão única por (projeto, agente), com o CLI falso com memória por sessão (e2e/fake-claude).
# Uso a partir de desktop/: bash e2e/sessao-unica-rodar.sh sessoes|permissoes|limite|isolamento|gravacao|migracao|reabrir|real|sair   (um grupo por vez)
# Portas: Vite 1431, CDP 9233. Identificador isolado: com.vokia.desktop.e2esessao.
GROUP="${1:?uso: sessao-unica-rodar.sh sessoes|permissoes|limite|isolamento|gravacao|migracao|reabrir|real|sair}"
cd "$(dirname "$0")/.." || exit 9
case "$GROUP" in
  reabrir) PHASES="reabrir1 reabrir2" ;;
  real) PHASES="real1 real2"; export FAKE_CLAUDE_REAL="${FAKE_CLAUDE_REAL_PATH:-C:/Users/Kayke/.local/bin/claude.exe}" ;;
  gravacao) PHASES="gravacao1 gravacao2" ;;
  migracao) PHASES="migracao1 migracao2 migracao3" ;;
  sessoes|permissoes|limite|isolamento|sair) PHASES="$GROUP" ;;
  *) echo "grupo desconhecido: $GROUP"; exit 9 ;;
esac
export E2E_NAME=sessao-unica E2E_SCRIPT=sessao-unica.cdp.mjs IDENTIFIER=com.vokia.desktop.e2esessao
export VITE_PORT=1431 CDP_PORT=9233 PHASES SESSAO_GRUPO="$GROUP"
# Cada grupo tem o próprio checks-<grupo>.jsonl: começa limpo para o N de M sair só desta execução.
rm -f "e2e/evidencias-sessao-unica/checks-$GROUP.jsonl"
exec bash e2e/fases-rodar.sh
