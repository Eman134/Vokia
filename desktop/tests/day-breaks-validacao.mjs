// Falhas cobertas: divisor repetido no mesmo dia, mensagem sem hora ou fora de ordem abrindo um dia errado, hora em
// segundos lida como 1970, "ontem" errado na virada do mês, ano escondido em data antiga, e troca entre agentes que
// atravessa a meia-noite ficando inteira no dia anterior.
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { dayBreaks, dayLabel, startOfDay, toMs } = jiti('../src/features/team/message/dayBreaks.ts')
const { buildTimeline } = jiti('../src/features/team/timeline.ts')

const at = (...parts) => new Date(...parts).getTime()
const breaksOf = (times) => [...dayBreaks(times.map((time, id) => ({ id, time })), (item) => item.id, (item) => item.time)]

test('um divisor por dia, sem voltar atrás', () => {
  const yesterday = at(2026, 11, 26, 23, 59)
  const today = at(2026, 11, 27, 0, 1)
  assert.deepEqual(breaksOf([undefined, yesterday, yesterday + 1000, today, yesterday, undefined, today + 5]), [
    [1, startOfDay(yesterday)],
    [3, startOfDay(today)],
  ])
})

test('hora em segundos cai no mesmo dia', () => {
  const ms = at(2026, 11, 27, 10)
  assert.equal(toMs(ms / 1000), ms)
  assert.equal(toMs(ms), ms)
})

test('hoje, ontem, data do ano e data com ano', () => {
  const now = at(2026, 2, 1, 0, 5)
  const label = (day) => dayLabel(day, now, 'pt-BR', (key) => key)
  assert.equal(label(at(2026, 2, 1)), 'team.day.today')
  assert.equal(label(at(2026, 1, 28)), 'team.day.yesterday')
  assert.equal(label(at(2026, 0, 5)), '5 de janeiro')
  assert.equal(label(at(2025, 11, 31)), '31 de dezembro de 2025')
})

test('troca entre agentes se divide na meia-noite', () => {
  const message = (time) => ({ type: 'message', from: 'ember', to: 'vexa', text: 'x', time, projectId: 1 })
  const items = buildTimeline([message(at(2026, 11, 26, 23, 58)), message(at(2026, 11, 26, 23, 59)), message(at(2026, 11, 27, 0, 1))])
  assert.deepEqual(items.map((item) => item.messages.length), [2, 1])
})
