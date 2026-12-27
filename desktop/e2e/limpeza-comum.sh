#!/bin/bash
# Incluído (source) pelos drivers que sobem o app: `e2e_isolar <identificador>` antes do build e `e2e_limpar` no trap EXIT.
# Todos os E2Es compartilham um único CARGO_TARGET_DIR persistente (fora de src-tauri/target) para não recompilar
# todas as crates do zero (~3 GB) a cada roteiro; o cargo serializa via .cargo-lock e os dados/shims seguem isolados por identificador.
# E2E_KEEP_ARTIFACTS=1 pula a limpeza de dados/shims; E2E_CLEAN_TARGET=1 limpa também o target compartilhado dos E2Es.
E2E_IDENTIFIER_PREFIX="com.vokia.desktop.e2e"
E2E_TARGET_ROOT="$LOCALAPPDATA/Temp/vokia-e2e-target"
E2E_SHARED_TARGET="$E2E_TARGET_ROOT/shared"
E2E_SHIM_ROOT="$LOCALAPPDATA/Temp/vokia-e2e-shim"
# Na suíte, identificador e porta do Vite são os mesmos em todos os roteiros: os dois vão compilados no app, e trocá-los recompilaria a cada um.
if [ -n "${E2E_SUITE_IDENTIFIER:-}" ]; then
  IDENTIFIER="$E2E_SUITE_IDENTIFIER"
  VITE_PORT="$E2E_SUITE_VITE_PORT"
  export IDENTIFIER VITE_PORT
fi

e2e_isolar() {
  E2E_LIMPEZA_ID="${1:?e2e_isolar exige o identificador do app de teste}"
  export CARGO_TARGET_DIR="${E2E_CARGO_TARGET_DIR:-$E2E_SHARED_TARGET}"
}

# Um shim por identificador: com um só para todos, o roteiro que terminasse apagaria o dos outros, e o app deles chamaria a CLI real.
# Uso: e2e_shim claude|gh. Compila o shim e o põe na frente do PATH.
e2e_shim() {
  local root dir
  root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
  dir="$(cygpath -u "$E2E_SHIM_ROOT")/${IDENTIFIER:?e2e_shim exige IDENTIFIER}/$1"
  mkdir -p "$dir" || return 1
  E2E_SHIM_SCRIPT="$(cygpath -m "$root/e2e/fake-$1/$1.mjs")" \
    rustc -O "$(cygpath -m "$root/e2e/fake-$1/$1-shim.rs")" -o "$(cygpath -m "$dir/$1.exe")" || return 1
  export PATH="$dir:$PATH"
}

e2e_limpar() {
  [ "${E2E_KEEP_ARTIFACTS:-}" = "1" ] && return 0
  local root id dir
  root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
  if [ "${E2E_CLEAN_TARGET:-}" = "1" ] && [ -n "${CARGO_TARGET_DIR:-}" ] && [ -d "$CARGO_TARGET_DIR" ]; then
    cargo clean --quiet --manifest-path "$root/src-tauri/Cargo.toml" --target-dir "$CARGO_TARGET_DIR" \
      || echo "LIMPEZA_CARGO_FALHOU $CARGO_TARGET_DIR" >&2
    rmdir "$E2E_TARGET_ROOT" 2>/dev/null
  fi
  id="${E2E_LIMPEZA_ID:-}"
  # Só apaga dados de identificador de teste: um identificador vazio ou de produção nunca chega ao rm.
  case "$id" in
    "$E2E_IDENTIFIER_PREFIX"?*)
      for dir in "$APPDATA/$id" "$LOCALAPPDATA/$id" "$E2E_SHIM_ROOT/$id"; do
        [ -d "$dir" ] && { rm -rf "$dir" || echo "LIMPEZA_DADOS_FALHOU $dir" >&2; }
      done
      rmdir "$E2E_SHIM_ROOT" 2>/dev/null ;;
  esac
}
