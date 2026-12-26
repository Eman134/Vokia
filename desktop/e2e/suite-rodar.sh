#!/bin/bash
# Roda vários roteiros compilando o app uma vez só. Uso a partir de desktop/: bash e2e/suite-rodar.sh canais conversas ...
# Cada roteiro abre o app com dados zerados; o resumo fica em e2e/evidencias-suite/resumo.txt.
cd "$(dirname "$0")/.." || exit 9
[ "$#" -gt 0 ] || { echo "uso: bash e2e/suite-rodar.sh <roteiro>..."; exit 2; }
export E2E_SUITE_IDENTIFIER=com.vokia.desktop.e2esuite E2E_SUITE_VITE_PORT=1699
OUT=e2e/evidencias-suite
mkdir -p "$OUT"
: > "$OUT/resumo.txt"
. e2e/limpeza-comum.sh
KEEP="${E2E_KEEP_ARTIFACTS:-}"
e2e_isolar "$E2E_SUITE_IDENTIFIER"
finish() { E2E_KEEP_ARTIFACTS="$KEEP" e2e_limpar; }
trap finish EXIT

failed=0
for name in "$@"; do
  driver="e2e/$name-rodar.sh"
  # Só os drivers comuns obedecem ao identificador da suíte: os outros rodariam fora do isolamento dela.
  if ! grep -qsE "fases-rodar|frontend-visual-rodar-comum" "$driver"; then
    echo "$name IGNORADO (driver próprio ou inexistente)" | tee -a "$OUT/resumo.txt"
    continue
  fi
  rm -rf "$APPDATA/$E2E_SUITE_IDENTIFIER" "$LOCALAPPDATA/$E2E_SUITE_IDENTIFIER"
  started=$SECONDS
  E2E_KEEP_ARTIFACTS=1 timeout 900 bash "$driver" > "$OUT/$name.log" 2>&1
  code=$?
  total="$(grep -aoE '(PASSOU|FALHOU): [0-9]+/[0-9]+' "$OUT/$name.log" "e2e/evidencias-$name/rodar.log" 2>/dev/null | tail -1 | sed 's/^[^:]*:\(PASSOU\|FALHOU\)/\1/')"
  echo "$name exit=$code ${total:-sem resultado} $((SECONDS - started))s" | tee -a "$OUT/resumo.txt"
  if [ "$code" -ne 0 ] || [[ "$total" != PASSOU* ]]; then failed=1; fi
done
exit "$failed"
