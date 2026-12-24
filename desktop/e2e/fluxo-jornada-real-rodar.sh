#!/bin/bash
# Jornada completa REAL, só com o que um usuário faz: conversa, pedidos, decisões, plano, revisão e protótipo, com o Claude de verdade
# (gasta a franquia). Uso a partir de desktop/: bash e2e/fluxo-jornada-real-rodar.sh. Portas: Vite 1630, CDP 9630.
# E2E_MODEL troca o modelo dos agentes (padrão: haiku).
cd "$(dirname "$0")/.." || exit 9
REAL="$(which claude)" || { echo "claude não encontrado"; exit 2; }
export FAKE_CLAUDE_REAL="$(cygpath -w "$REAL")"
export E2E_NAME=fluxo-jornada-real E2E_SCRIPT=fluxo-jornada-real.cdp.mjs IDENTIFIER=com.vokia.desktop.e2efluxojornada
export VITE_PORT=1630 CDP_PORT=9630 PHASES="real"
# Sem isto, editar o Rust durante a jornada recompila e fecha o app no meio dela.
export E2E_TAURI_FLAGS="--no-watch"
LOG="e2e/evidencias-$E2E_NAME/rodar.log"
# Com E2E_KEEP_ARTIFACTS o log do wrapper sobrevive à rodada e contaria chamadas antigas no teto de segurança.
rm -f "e2e/evidencias-${E2E_NAME:?}/fake/fake-log.jsonl"
bash e2e/fases-rodar.sh || exit $?
# fases-rodar.sh termina com 0 mesmo quando um check falha: o veredito é o código do relatório, gravado no log.
grep -q "^CHAIN_EXIT 0 " "$LOG" || { echo "FALHOU: veja e2e/RESULTADO-$E2E_NAME.md e $LOG"; exit 1; }
echo "PASSOU: e2e/RESULTADO-$E2E_NAME.md"
