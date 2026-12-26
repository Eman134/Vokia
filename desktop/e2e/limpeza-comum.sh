#!/bin/bash
# Incluído (source) pelos drivers que sobem o app: `e2e_isolar <identificador>` antes do build e `e2e_limpar` no trap EXIT.
# O build vai para um alvo próprio do identificador: o `cargo clean` do fim não apaga o alvo do dev nem o de outra suíte
# rodando em paralelo, e um vokia.exe de dev aberto não trava o binário.
# E2E_KEEP_ARTIFACTS=1 pula a limpeza (inspecionar dados ou reaproveitar o build); as evidências nunca são apagadas.
E2E_IDENTIFIER_PREFIX="com.vokia.desktop.e2e"
E2E_TARGET_ROOT="$LOCALAPPDATA/Temp/vokia-e2e-target"
# Na suíte, identificador e porta do Vite são os mesmos em todos os roteiros: os dois vão compilados no app, e trocá-los recompilaria a cada um.
if [ -n "${E2E_SUITE_IDENTIFIER:-}" ]; then
  IDENTIFIER="$E2E_SUITE_IDENTIFIER"
  VITE_PORT="$E2E_SUITE_VITE_PORT"
  export IDENTIFIER VITE_PORT
fi

e2e_isolar() {
  E2E_LIMPEZA_ID="${1:?e2e_isolar exige o identificador do app de teste}"
  export CARGO_TARGET_DIR="${E2E_CARGO_TARGET_DIR:-$E2E_TARGET_ROOT/$1}"
}

e2e_limpar() {
  [ "${E2E_KEEP_ARTIFACTS:-}" = "1" ] && return 0
  local root id dir
  root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
  if [ -n "${CARGO_TARGET_DIR:-}" ] && [ -d "$CARGO_TARGET_DIR" ]; then
    cargo clean --quiet --manifest-path "$root/src-tauri/Cargo.toml" --target-dir "$CARGO_TARGET_DIR" \
      || echo "LIMPEZA_CARGO_FALHOU $CARGO_TARGET_DIR" >&2
    rmdir "$E2E_TARGET_ROOT" 2>/dev/null
  fi
  rm -f "$root"/e2e/fake-claude/claude.exe "$root"/e2e/fake-claude/claude.pdb \
    "$root"/e2e/fake-gh/gh.exe "$root"/e2e/fake-gh/gh.pdb 2>/dev/null
  id="${E2E_LIMPEZA_ID:-}"
  # Só apaga dados de identificador de teste: um identificador vazio ou de produção nunca chega ao rm.
  case "$id" in
    "$E2E_IDENTIFIER_PREFIX"?*)
      for dir in "$APPDATA/$id" "$LOCALAPPDATA/$id"; do
        [ -d "$dir" ] && { rm -rf "$dir" || echo "LIMPEZA_DADOS_FALHOU $dir" >&2; }
      done ;;
  esac
}
