#!/bin/bash
# Etapas PB-1 e PB-7 (paridade do Kanban). Uso a partir de desktop/: bash e2e/paridade-kanban-rodar.sh
# App Tauri real com identificador isolado e CLI falso; a fase PB-7-offline sobe sem o `claude` no PATH.
# Portas: Vite 1481, CDP 9281. Resultado: e2e/RESULTADO-paridade-kanban.md.
cd "$(dirname "$0")/.." || exit 9
OUT_BASE="e2e/evidencias-paridade-kanban"
mkdir -p "$OUT_BASE"
hash_sources() { find src src-tauri/src -type f -print0 | sort -z | xargs -0 sha256sum; }
hash_sources > "$OUT_BASE/fontes-antes.sha256"
git status --short -- src src-tauri > "$OUT_BASE/git-status-antes.txt"

export E2E_NAME=paridade-kanban E2E_SCRIPT=paridade-kanban.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e-paridade
export VITE_PORT=1481 CDP_PORT=9281 PHASES="${PHASES:-PB-1 PB-1-reabre PB-7 PB-7-offline PB-7-semprojeto}"
export E2E_NO_PROGRAMS="PB-7-offline=claude"
bash e2e/fases-rodar.sh
status=$?

hash_sources > "$OUT_BASE/fontes-depois.sha256"
if diff -q "$OUT_BASE/fontes-antes.sha256" "$OUT_BASE/fontes-depois.sha256" > /dev/null; then
  echo "FONTES_INALTERADAS" >> "$OUT_BASE/rodar.log"
else
  echo "FONTES_ALTERADAS_DURANTE_A_EXECUCAO" >> "$OUT_BASE/rodar.log"
fi
exit $status
