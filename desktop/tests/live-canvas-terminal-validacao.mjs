import test from 'node:test'
import assert from 'node:assert/strict'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { buildCanvasTerminalRows } = jiti('../src/features/terminal-canvas/canvasTerminalRows.ts')

test('buildCanvasTerminalRows exibe histórico de usuário, delegação, ferramentas e resposta do agente por taskId', () => {
  const rows = buildCanvasTerminalRows({
    taskId: 'item-165',
    agent: 'axiom',
    consoleEntries: [],
    agentMessages: [
      {
        id: 1,
        type: 'message',
        from: 'user',
        to: 'axiom',
        text: 'Verifique onde parou',
        time: 1000,
        projectId: 1,
        itemId: 'item-165',
      },
      {
        id: 2,
        type: 'message',
        from: 'ember',
        to: 'axiom',
        text: 'Assuma o merge local',
        time: 1500,
        projectId: 1,
        itemId: 'item-165',
      },
      {
        id: 3,
        type: 'message',
        from: 'axiom',
        to: 'user',
        text: 'Concluí a verificação e fiz o merge.',
        time: 2000,
        projectId: 1,
        itemId: 'item-165',
        activity: {
          tools: [
            {
              callId: 'c1',
              name: 'Bash',
              category: 'command',
              target: 'git status',
              status: 'ok',
            },
          ],
        },
      },
      {
        id: 4,
        type: 'message',
        from: 'user',
        to: 'axiom',
        text: 'Mensagem de outra task',
        time: 2500,
        projectId: 1,
        itemId: 'T27',
      },
    ],
  })

  assert.deepEqual(
    rows.map((r) => r.type),
    ['prompt', 'delegation', 'tool', 'agent'],
  )
  assert.equal(rows[0].text, 'Verifique onde parou')
  assert.equal(rows[1].fromAgent, 'ember')
  assert.equal(rows[2].name, 'Bash')
  assert.equal(rows[2].argument, 'git status')
  assert.equal(rows[3].text, 'Concluí a verificação e fiz o merge.')
})

test('buildCanvasTerminalRows não duplica resposta do agente quando console ao vivo já emitiu texto do turno', () => {
  const rows = buildCanvasTerminalRows({
    taskId: 'item-165',
    agent: 'axiom',
    activeItemId: 'item-165',
    consoleEntries: [
      { seq: 1, kind: 'start', text: 'início do turno', time: 10000 },
      { seq: 2, kind: 'tool', text: 'Read src/App.vue', time: 10200 },
      { seq: 3, kind: 'output', text: 'linha 1\nlinha 2', time: 10300 },
      { seq: 4, kind: 'text', text: 'Arquivo lido com sucesso.', time: 10500 },
      { seq: 5, kind: 'done', text: 'concluído', time: 10600 },
    ],
    agentMessages: [
      {
        id: 10,
        type: 'message',
        from: 'user',
        to: 'axiom',
        text: 'Leia o App.vue',
        time: 9900,
        projectId: 1,
        itemId: 'item-165',
      },
      {
        id: 11,
        type: 'message',
        from: 'axiom',
        to: 'user',
        text: 'Arquivo lido com sucesso.',
        time: 10550,
        projectId: 1,
        itemId: 'item-165',
      },
    ],
  })

  assert.deepEqual(
    rows.map((r) => r.type),
    ['prompt', 'tool', 'result', 'agent', 'note'],
  )
  assert.equal(rows.filter((r) => r.type === 'agent').length, 1)
  assert.equal(rows[0].text, 'Leia o App.vue')
  assert.equal(rows[3].text, 'Arquivo lido com sucesso.')
})

test('buildCanvasTerminalRows isola console ao vivo quando o agente está executando outra task', () => {
  const rows = buildCanvasTerminalRows({
    taskId: 'T27',
    agent: 'axiom',
    activeItemId: 'item-165',
    consoleEntries: [
      { seq: 1, kind: 'start', text: 'início do turno', time: 10000 },
      { seq: 2, kind: 'text', text: 'Trabalhando na item-165', time: 10500 },
    ],
    agentMessages: [
      {
        id: 1,
        type: 'message',
        from: 'user',
        to: 'axiom',
        text: 'Revise a T27',
        time: 2000,
        projectId: 1,
        itemId: 'T27',
      },
      {
        id: 2,
        type: 'message',
        from: 'axiom',
        to: 'user',
        text: 'T27 revisada.',
        time: 3000,
        projectId: 1,
        itemId: 'T27',
      },
      {
        id: 3,
        type: 'message',
        from: 'user',
        to: 'axiom',
        text: 'Faça o merge da item-165',
        time: 9950,
        projectId: 1,
        itemId: 'item-165',
      },
    ],
  })

  assert.deepEqual(
    rows.map((r) => r.type),
    ['prompt', 'agent'],
  )
  assert.equal(rows[0].text, 'Revise a T27')
  assert.equal(rows[1].text, 'T27 revisada.')
})
