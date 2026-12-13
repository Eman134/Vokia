// Execução: cd desktop && node --test tests/updater-schedule-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const {
  DEFAULT_UPDATE_INTERVAL_HOURS,
  isVersionDismissed,
  normalizeUpdateIntervalHours,
  shouldRunAutoCheck,
} = jiti('../src/features/updater/updaterSchedule.ts')

test('normalizeUpdateIntervalHours aceita opções válidas e cai no padrão 4h', () => {
  assert.equal(normalizeUpdateIntervalHours(1), 1)
  assert.equal(normalizeUpdateIntervalHours('12'), 12)
  assert.equal(normalizeUpdateIntervalHours(0), 0)
  assert.equal(normalizeUpdateIntervalHours(999), DEFAULT_UPDATE_INTERVAL_HOURS)
  assert.equal(normalizeUpdateIntervalHours(null), DEFAULT_UPDATE_INTERVAL_HOURS)
})

test('shouldRunAutoCheck respeita intervalo, visibilidade e modo desativado', () => {
  const hourMs = 60 * 60 * 1000
  const now = 10_000_000_000

  assert.equal(shouldRunAutoCheck({ now, lastCheckedAt: null, intervalHours: 0, isVisible: true }), false)
  assert.equal(shouldRunAutoCheck({ now, lastCheckedAt: null, intervalHours: 4, isVisible: false }), false)
  assert.equal(shouldRunAutoCheck({ now, lastCheckedAt: null, intervalHours: 4, isVisible: true }), true)
  assert.equal(
    shouldRunAutoCheck({ now, lastCheckedAt: now - 3 * hourMs, intervalHours: 4, isVisible: true }),
    false,
  )
  assert.equal(
    shouldRunAutoCheck({ now, lastCheckedAt: now - 4 * hourMs, intervalHours: 4, isVisible: true }),
    true,
  )
})

test('isVersionDismissed suprime apenas a versão dispensada em checks silenciosos', () => {
  assert.equal(isVersionDismissed({ version: '0.31.0', dismissedVersion: '0.31.0', silent: true }), true)
  assert.equal(isVersionDismissed({ version: '0.32.0', dismissedVersion: '0.31.0', silent: true }), false)
  assert.equal(isVersionDismissed({ version: '0.31.0', dismissedVersion: '0.31.0', silent: false }), false)
})
