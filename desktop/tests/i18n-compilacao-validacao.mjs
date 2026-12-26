// Validação: toda mensagem dos dois idiomas compila no vue-i18n (um "@" solto vira sintaxe de mensagem vinculada e lança no render).
// Execução: cd desktop && node --import ./tests/setup-locale.mjs tests/i18n-compilacao-validacao.mjs
import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import { test } from 'node:test'
import { createI18n } from 'vue-i18n'

const LOCALES = ['pt-BR', 'en-US']
const ANY_PARAM = new Proxy({}, { get: () => 'x' })

function loadLocale(locale) {
  const dir = new URL(`../src/i18n/locales/${locale}/`, import.meta.url)
  const merged = {}
  for (const file of readdirSync(dir).filter((name) => name.endsWith('.json')).sort()) {
    Object.assign(merged, JSON.parse(readFileSync(new URL(file, dir), 'utf8')))
  }
  return merged
}

function failures(locale) {
  const data = loadLocale(locale)
  const i18n = createI18n({ legacy: false, locale, messages: { [locale]: data }, warnHtmlMessage: false, missingWarn: false, fallbackWarn: false })
  const broken = []
  const walk = (node, path) => {
    for (const [key, value] of Object.entries(node)) {
      const full = path ? `${path}.${key}` : key
      if (typeof value === 'string') {
        try {
          i18n.global.t(full, ANY_PARAM)
        } catch (error) {
          broken.push(`${full}: ${String(error.message).split('\n')[0]}`)
        }
      } else if (value && typeof value === 'object') walk(value, full)
    }
  }
  walk(data, '')
  return broken
}

for (const locale of LOCALES) {
  test(`mensagens de ${locale} compilam no vue-i18n`, () => {
    assert.deepEqual(failures(locale), [])
  })
}
