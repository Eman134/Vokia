#!/bin/bash
# Etapa PB-10 (id do item na pergunta do agente). Uso a partir de desktop/: bash e2e/pergunta-item-rodar.sh
# App Tauri real com identificador isolado e CLI falso. Portas: Vite 1482, CDP 9282. Resultado: e2e/RESULTADO-pergunta-item.md.
cd "$(dirname "$0")/.." || exit 9
OUT_BASE="e2e/evidencias-pergunta-item"
mkdir -p "$OUT_BASE"
hash_sources() { find src src-tauri/src -type f -print0 | sort -z | xargs -0 sha256sum; }
hash_sources > "$OUT_BASE/fontes-antes.sha256"

export E2E_NAME=pergunta-item E2E_SCRIPT=pergunta-item.cdp.mjs IDENTIFIER=com.vokia.desktop.e2e-pergunta
export VITE_PORT=1482 CDP_PORT=9282 PHASES="PB-10"
bash e2e/fases-rodar.sh
status=$?

hash_sources > "$OUT_BASE/fontes-depois.sha256"
if diff -q "$OUT_BASE/fontes-antes.sha256" "$OUT_BASE/fontes-depois.sha256" > /dev/null; then
  echo "FONTES_INALTERADAS" >> "$OUT_BASE/rodar.log"
else
  echo "FONTES_ALTERADAS_DURANTE_A_EXECUCAO" >> "$OUT_BASE/rodar.log"
fi
exit $status
