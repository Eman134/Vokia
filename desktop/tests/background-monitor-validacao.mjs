import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { test } from 'node:test'

const require = createRequire(import.meta.url)
const jiti = require('jiti')(import.meta.url)
const { buildBackgroundJobs, backgroundJobCount } = jiti('../src/features/team/backgroundJobs.ts')

const tool = (callId, overrides = {}) => ({
  callId,
  name: 'Bash',
  category: 'command',
  target: '',
  status: 'running',
  ...overrides,
})
const proc = (pid, label, parentPid) => ({ id: `proc:${pid}`, kind: 'process', label, state: 'thinking', pid, parentPid })

function jobsFor(activities, children = {}) {
  return buildBackgroundJobs(
    Object.keys({ ...activities, ...children }),
    (agent) => activities[agent],
    (agent) => children[agent] ?? [],
  )
}

test('só comandos em execução entram no monitor', () => {
  const jobs = jobsFor({
    vexa: {
      tools: [
        tool('1', { detail: { kind: 'command', command: 'npm test' } }),
        tool('2', { category: 'read', name: 'Read', target: 'src/a.ts' }),
        tool('3', { status: 'ok', detail: { kind: 'command', command: 'git status' } }),
        tool('4', { status: 'failed', target: 'cargo build' }),
      ],
    },
  })
  assert.equal(jobs.length, 1)
  assert.deepEqual(jobs[0].commands.map((command) => command.text), ['npm test'])
})

test('texto do comando cai no alvo e depois no nome da ferramenta', () => {
  const [job] = jobsFor({ vexa: { tools: [tool('1', { target: 'cargo test' }), tool('2')] } })
  assert.deepEqual(job.commands.map((command) => command.text), ['cargo test', 'Bash'])
})

test('processo vivo aparece mesmo sem comando em execução', () => {
  const jobs = jobsFor({ kairo: { tools: [tool('1', { status: 'ok' })] } }, { kairo: [proc(10, 'node.exe', 1), proc(11, 'vitest', 10)] })
  assert.equal(jobs.length, 1)
  assert.equal(jobs[0].commands.length, 0)
  assert.deepEqual(jobs[0].processes.map((row) => [row.node.label, row.depth]), [['node.exe', 0], ['vitest', 1]])
})

test('agente sem comando nem processo fica de fora e a contagem soma tudo', () => {
  const jobs = jobsFor(
    { axiom: { tools: [] }, vexa: { tools: [tool('1', { target: 'npm run build' })] } },
    { vexa: [proc(20, 'node.exe')] },
  )
  assert.deepEqual(jobs.map((job) => job.agent), ['vexa'])
  assert.equal(backgroundJobCount(jobs), 2)
  assert.equal(backgroundJobCount([]), 0)
})
