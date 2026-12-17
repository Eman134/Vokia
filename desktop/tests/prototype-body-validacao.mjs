// Validação: corpo de protótipo com HTML cru vira o frame principal em vez de cair na tela padrão
// Execução: cd desktop && node --import ./tests/setup-locale.mjs tests/prototype-body-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { parsePrototypeBody } = jiti('../src/features/prototype/prototypeTypes.ts')

const RAW_HTML = '<!doctype html><html><body><h1>Antes e depois</h1></body></html>'

test('HTML cru no corpo vira o html do frame principal com o título do artefato', () => {
  const doc = parsePrototypeBody(RAW_HTML, 'T18 — Delegações')
  assert.equal(doc.frames.length, 1)
  assert.equal(doc.frames[0].html, RAW_HTML)
  assert.equal(doc.frames[0].title, 'T18 — Delegações')
})

test('documento JSON de frames continua valendo e texto que não é HTML cai no padrão', () => {
  const json = JSON.stringify({ schemaVersion: 2, frames: [{ id: 'a', title: 'A', width: 10, height: 10, html: '<p>x</p>' }] })
  assert.equal(parsePrototypeBody(json).frames[0].html, '<p>x</p>')
  assert.equal(parsePrototypeBody('texto solto').frames[0].title, 'Main Screen')
  assert.equal(parsePrototypeBody('').frames[0].id, 'frame-main')
})
