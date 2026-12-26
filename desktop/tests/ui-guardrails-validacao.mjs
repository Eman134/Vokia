import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'

const SRC_ROOT = path.resolve(import.meta.dirname, '../src')
const LOCALES_ROOT = path.join(SRC_ROOT, 'i18n/locales')

function walkFiles(dir, extensions, result = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name)
    if (entry.isDirectory()) {
      walkFiles(full, extensions, result)
    } else if (extensions.some((ext) => entry.name.endsWith(ext))) {
      result.push(full)
    }
  }
  return result
}

function flattenKeys(obj, prefix = '') {
  const keys = []
  for (const [k, v] of Object.entries(obj)) {
    const full = prefix ? `${prefix}.${k}` : k
    if (v !== null && typeof v === 'object' && !Array.isArray(v)) {
      keys.push(...flattenKeys(v, full))
    } else {
      keys.push(full)
    }
  }
  return keys
}

test('nenhum arquivo de src/ usa tokens Tailwind inválidos zerados por @theme static', () => {
  const invalidTokenRe = /\b(rounded-xs|rounded-lg|rounded-xl|rounded-2xl|text-xs|shadow-sm|shadow-md|shadow-lg|shadow-xl|bg-canvas)\b|\b(bg|text|border)-(white|black)(?:\/\d+)?\b/g
  const violations = []

  for (const file of walkFiles(SRC_ROOT, ['.vue', '.ts'])) {
    const content = fs.readFileSync(file, 'utf8')
    const lines = content.split(/\r?\n/)
    for (let i = 0; i < lines.length; i += 1) {
      const matches = lines[i].match(invalidTokenRe)
      if (matches) {
        violations.push(`${path.relative(SRC_ROOT, file)}:${i + 1} -> ${matches.join(', ')}`)
      }
    }
  }

  assert.deepEqual(violations, [], `Tokens Tailwind inválidos encontrados:\n${violations.join('\n')}`)
})

test('UiButton usa @press em vez de @click isolado para respeitar o guard de disabled', () => {
  const uiButtonTagRe = /<UiButton\b[^>]*>/g
  const violations = []

  for (const file of walkFiles(SRC_ROOT, ['.vue'])) {
    const content = fs.readFileSync(file, 'utf8')
    let match
    while ((match = uiButtonTagRe.exec(content)) !== null) {
      const tag = match[0]
      const hasClick = /\s@click(?:\.[a-z]+)*=/.test(tag)
      const hasPress = /\s@press(?:\.[a-z]+)*=/.test(tag)
      if (hasClick && !hasPress) {
        const line = content.slice(0, match.index).split(/\r?\n/).length
        violations.push(`${path.relative(SRC_ROOT, file)}:${line}`)
      }
    }
  }

  assert.deepEqual(violations, [], `UiButton com @click sem @press:\n${violations.join('\n')}`)
})

function loadLocaleCatalog(locale) {
  const dir = path.join(LOCALES_ROOT, locale)
  const merged = {}
  for (const file of fs.readdirSync(dir).filter((name) => name.endsWith('.json')).sort()) {
    Object.assign(merged, JSON.parse(fs.readFileSync(path.join(dir, file), 'utf8')))
  }
  return merged
}

test('pt-BR e en-US mantêm paridade completa de chaves i18n', () => {
  const pt = loadLocaleCatalog('pt-BR')
  const en = loadLocaleCatalog('en-US')

  const ptKeys = new Set(flattenKeys(pt))
  const enKeys = new Set(flattenKeys(en))

  const missingInEn = [...ptKeys].filter((k) => !enKeys.has(k))
  const missingInPt = [...enKeys].filter((k) => !ptKeys.has(k))

  assert.deepEqual(missingInEn, [], `Chaves presentes em pt-BR mas ausentes em en-US:\n${missingInEn.join('\n')}`)
  assert.deepEqual(missingInPt, [], `Chaves presentes em en-US mas ausentes em pt-BR:\n${missingInPt.join('\n')}`)
})
