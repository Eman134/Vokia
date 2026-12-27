// CLI falsa dos três protocolos com comandos: Claude (stream-json), ACP e codex app-server. Registra em `log` o que recebe.
const fs = require('fs')
const path = require('path')
const args = process.argv.slice(2)
const has = (name) => fs.existsSync(path.join(__dirname, name))
const log = (entry) => fs.appendFileSync(path.join(__dirname, 'log'), JSON.stringify(entry) + '\n')
const send = (message) => process.stdout.write(JSON.stringify(message) + '\n')
const commands = [
  { name: 'compact', description: 'Resume', argumentHint: '<foco>', input: { hint: '<foco>' } },
  { name: 'compact', description: 'repetido' },
  { name: '__interno', description: 'reservado' },
  { name: 'plugin:usage', description: `cwd ${path.basename(process.cwd())}` },
]
const answer = (text) => (text.startsWith('/compact') ? '' : `eco ${text}`)

function claude(message) {
  if (message.type === 'control_request') {
    return send({ type: 'control_response', response: { request_id: message.request_id, response: { commands } } })
  }
  const text = message.message.content
  const at = args.indexOf('--resume')
  log({ text, resume: at < 0 ? null : args[at + 1] })
  send({ type: 'result', subtype: 'success', is_error: false, result: answer(text), session_id: 'sessao-1' })
}

function acp({ id, method, params }) {
  const reply = (result) => send({ jsonrpc: '2.0', id, result })
  const update = (sessionId, body) => send({ jsonrpc: '2.0', method: 'session/update', params: { sessionId, update: body } })
  if (method === 'session/new') {
    reply({ sessionId: 'sessao-1' })
    return update('sessao-1', { sessionUpdate: 'available_commands_update', availableCommands: commands })
  }
  if (method === 'session/load') {
    if (has('perdida')) return send({ jsonrpc: '2.0', id, error: { code: -32603, message: 'falha interna' } })
    process.resumed = params.sessionId
    return reply({})
  }
  if (method === 'session/prompt') {
    const text = params.prompt[0].text
    log({ text, resume: process.resumed ?? null })
    if (answer(text)) update(params.sessionId, { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: answer(text) } })
    return reply({ stopReason: 'end_turn' })
  }
  if (id !== undefined) reply({})
}

let resumed = null
function codex({ id, method, params }) {
  const reply = (result) => send({ id, result })
  const finish = (text) => {
    const threadId = params.threadId
    if (text) send({ method: 'item/completed', params: { threadId, item: { id: 'm1', type: 'agentMessage', text } } })
    send({ method: 'thread/tokenUsage/updated', params: { threadId, tokenUsage: { total: { inputTokens: 100, outputTokens: 10 } } } })
    send({ method: 'turn/completed', params: { threadId, turn: { id: 't1', status: 'completed' } } })
  }
  if (method === 'thread/start') { resumed = null; return reply({ thread: { id: 'sessao-1' } }) }
  if (method === 'thread/resume') { resumed = params.threadId; return reply({ thread: { id: params.threadId } }) }
  if (method === 'skills/list') {
    const skill = (name, enabled) => ({ name, enabled, description: `cwd ${path.basename(params.cwds[0])}`, path: `/skills/${name}` })
    return reply({ data: [{ skills: [skill('pdf', true), skill('desligada', false), skill('review', true)] }] })
  }
  if (method === 'thread/archive') log({ archived: params.threadId })
  if (['turn/start', 'review/start', 'thread/compact/start'].includes(method)) {
    log({ method, input: params.input, target: params.target, resume: resumed })
    reply({ turn: { id: 't1' } })
    return finish(method === 'thread/compact/start' ? '' : 'feito')
  }
  if (id !== undefined) reply({})
}

const handle = args.includes('app-server') ? codex : args.includes('acp') ? acp : claude
require('readline').createInterface({ input: process.stdin }).on('line', (line) => handle(JSON.parse(line)))
