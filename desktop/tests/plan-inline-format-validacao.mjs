// Valida o enriquecimento inline de textos de planos (caminhos, símbolos, comandos e preservação de crases/links).
// Execução: cd desktop && node --test tests/plan-inline-format-validacao.mjs

import assert from 'node:assert/strict'
import test from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { enrichPlanInlineMarkdown } = jiti('../src/features/artifacts/planInlineFormat.ts')

test('destaca caminhos de arquivo, símbolos camelCase/chamadas e módulos node', () => {
  assert.equal(
    enrichPlanInlineMarkdown('Criar ContextMenu.vue com tokens e resolveContextMenuTarget usando useI18n().'),
    'Criar `ContextMenu.vue` com tokens e `resolveContextMenuTarget` usando `useI18n()`.',
  )
  assert.equal(
    enrichPlanInlineMarkdown('Testes em desktop/tests/*-validacao.mjs com node:test e node:assert/strict.'),
    'Testes em `desktop/tests/*-validacao.mjs` com `node:test` e `node:assert/strict`.',
  )
})

test('destaca comandos shell sem engolir pontuação ou texto seguinte', () => {
  assert.equal(
    enrichPlanInlineMarkdown('cd desktop && npm run typecheck passa; botão direito abre o menu.'),
    '`cd desktop && npm run typecheck` passa; botão direito abre o menu.',
  )
})

test('preserva crases existentes, links markdown, URLs e palavras com barra comum', () => {
  assert.equal(
    enrichPlanInlineMarkdown('Já com `App.vue` e **negrito**, ver [guia](https://example.com/a/b.ts) e Rust/WebView2 ao abrir/fechar.'),
    'Já com `App.vue` e **negrito**, ver [guia](https://example.com/a/b.ts) e Rust/WebView2 ao abrir/fechar.',
  )
})
