// Re-teste pontual das correções dos anexos (ciclo 2). Uso via anexos-correcoes-rodar.sh: node e2e/anexos-correcoes.cdp.mjs <pre|run|post|report|restore> <fase>
// Fases: "cli-ausente" (a: falha do send_request antes da mensagem solta o anexo), "limpar" (b: limpar conversa),
// "composer" (c: falha do dispatch devolve anexo e texto sem apagar o digitado depois; d: acima de 20 MB recusado antes de ler).
import { existsSync, mkdirSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createCdp, createInvoke, selectBaseProject, sleep } from './cdp-comum.mjs'
import { createKit } from './apoio-fases.mjs'
import { createComposer, INPUT_EL } from './composer-comum.mjs'
import { ATTACHMENT_LIMIT_BYTES, chipsInfo, createProject, pasteFiles, switchProject, waitChips, waitFeed, waitNewRequest } from './anexos-comum.mjs'

const [MODE, PHASE] = process.argv.slice(2)
const FIRST_PHASE = 'cli-ausente'
const OUT_DIR = process.env.PERSIST_OUT_DIR ?? 'e2e/evidencias-anexos-correcoes'
const DATA_DIR = process.env.PERSIST_DATA_DIR ?? ''
const ATTACHMENTS_ROOT = join(DATA_DIR, 'attachments')
const SETTLE_MS = 400
const FALHA_BYTES = 12
const DRAFT = 'Texto digitado antes do envio'
const TYPED_LATER = ' NOVO'
const TOO_BIG_NAME = 'gigante.bin'
const ERROR_TOO_LARGE = `O arquivo "${TOO_BIG_NAME}" tem 20,0 MB e passa do limite de 20 MB por anexo.`

const kit = createKit({
  identifier: process.env.IDENTIFIER ?? 'com.vokia.desktop.e2eanexoscorr',
  dataDir: DATA_DIR,
  outDir: OUT_DIR,
  phase: PHASE,
  resultPath: 'e2e/RESULTADO-anexos-correcoes.md',
  title: 'Re-teste das correções dos anexos (ciclo 2)',
  scriptName: 'anexos-correcoes.cdp.mjs',
  runCommand: 'cd desktop && bash e2e/anexos-correcoes-rodar.sh',
})
const { check } = kit

const folderOf = (projectId, id) => join(ATTACHMENTS_ROOT, String(projectId), id)
const rowOf = (id) => kit.readDb(`SELECT id, sent_at FROM attachments WHERE id = '${id}'`)[0] ?? null

const SEM_CLI_PROJECT = { name: 'Projeto sem CLI E2E', folder: join(tmpdir(), 'vokia-e2e-projeto-sem-cli') }

// Sem a barra (a UI esconde o campo sem o claude), o envio vai direto ao backend pelo invoke: take_for_send marca sent_at e handle_request falha.
async function runCliAusente(cdp) {
  const { evaluate } = cdp
  const invoke = createInvoke(evaluate)
  const project = await createProject(evaluate, SEM_CLI_PROJECT)
  await switchProject(evaluate, project)
  const saved = await evaluate(`window.__TAURI_INTERNALS__.invoke('save_attachment_bytes', new Uint8Array(${FALHA_BYTES}), { headers: { 'x-vokia-project': '${project.id}', 'x-vokia-name': 'falha-envio.txt' } }).then((ok) => ({ ok }), (err) => ({ err: String(err) }))`)
  check('A0 anexo guardado antes do envio', saved.err === undefined, saved.err)
  const id = saved.ok.id
  check('A0 antes do envio o anexo está em rascunho (sent_at nulo)', rowOf(id)?.sent_at === null, rowOf(id))

  const sent = await invoke('send_request', { text: 'Descreva o anexo', to: 'ember', projectId: project.id, attachments: [id] })
  check('A1 send_request falhou sem entregar a mensagem', sent.err !== undefined || sent.ok === 'failed', sent)
  const after = rowOf(id)
  check('A1 falha antes da mensagem: sent_at volta a nulo', after !== null && after.sent_at === null, after)
  check('A1 falha antes da mensagem: a pasta do anexo continua no disco', existsSync(folderOf(project.id, id)), folderOf(project.id, id))
}

async function runLimpar(cdp) {
  const { evaluate } = cdp
  const invoke = createInvoke(evaluate)
  const composer = createComposer(cdp)
  const project = await selectBaseProject(evaluate)
  await composer.installRequestLog()
  await composer.focus()
  await pasteFiles(evaluate, [{ name: 'enviado.txt', text: 'vai com a mensagem' }])
  await waitChips(evaluate, 1)
  const sentChip = (await chipsInfo(evaluate))[0]
  await composer.sendText('Descreva o anexo')
  await waitChips(evaluate, 0)
  check('B0 o anexo enviado tem sent_at preenchido', rowOf(sentChip.id)?.sent_at !== null && rowOf(sentChip.id) !== null, rowOf(sentChip.id))

  await pasteFiles(evaluate, [{ name: 'pendente-limpeza.txt', text: 'ainda não enviado' }])
  await waitChips(evaluate, 1)
  const pendingChip = (await chipsInfo(evaluate))[0]
  const cleared = await invoke('clear_conversation', { projectId: project.id })
  check('B1 limpar conversa responde sem erro', cleared.err === undefined, cleared.err)
  check('B1 limpar conversa apaga a linha e a pasta do anexo enviado', rowOf(sentChip.id) === null && !existsSync(folderOf(project.id, sentChip.id)))
  check('B1 limpar conversa mantém a linha do anexo sem sent_at', rowOf(pendingChip.id)?.sent_at === null, rowOf(pendingChip.id))
  check('B1 limpar conversa mantém a pasta do anexo sem sent_at', existsSync(folderOf(project.id, pendingChip.id)))
  check('B1 o chip pendente continua na barra', sameIds(await chipsInfo(evaluate), [pendingChip.id]))
}

const sameIds = (chips, ids) => chips.length === ids.length && chips.every((chip, index) => chip.id === ids[index])

async function runComposer(cdp) {
  const { evaluate } = cdp
  const invoke = createInvoke(evaluate)
  const composer = createComposer(cdp)
  const project = await selectBaseProject(evaluate)
  await composer.installRequestLog()
  await composer.focus()

  // C: o backend recusa o id (anexo apagado por fora da barra); o front devolve anexo e texto.
  await pasteFiles(evaluate, [{ name: 'rejeitado.txt', text: 'será recusado' }])
  await waitChips(evaluate, 1)
  const chip = (await chipsInfo(evaluate))[0]
  const discarded = await invoke('discard_attachment', { projectId: project.id, id: chip.id })
  check('C0 o anexo sumiu do backend antes do envio', discarded.err === undefined && rowOf(chip.id) === null, discarded.err)

  await composer.focus()
  await composer.clear()
  await composer.type(DRAFT)
  const before = (await composer.sentRequests()).length
  await composer.press('Enter')
  // Digitação logo após o envio, com a rejeição ainda por chegar: não pode ser apagada pela restauração.
  await composer.type(TYPED_LATER)
  const request = await waitNewRequest(composer, before)
  check('C1 o envio saiu com o id do anexo recusado', request?.attachments?.includes(chip.id) === true, request)
  const failed = await waitFeed(evaluate, 'não existe neste projeto')
  check('C1 a recusa aparece no feed', failed !== null)
  await sleep(SETTLE_MS * 2)
  const value = await evaluate(`${INPUT_EL}.value`)
  check('C2 o texto digitado depois do envio não foi apagado', value.includes(TYPED_LATER.trim()), value)
  check('C2 o texto do envio voltou ao composer (sem sobrescrever o digitado)', value.includes(DRAFT) || value === TYPED_LATER.trim(), value)
  check('C2 o anexo recusado voltou para a barra', (await chipsInfo(evaluate)).some((item) => item.id === chip.id))

  // D: acima de 20 MB é recusado antes de qualquer envio ao backend (sem IPC de save_attachment_bytes).
  await evaluate(`(() => {
    window.__saveCalls = 0
    const originalFetch = window.fetch.bind(window)
    window.fetch = (input, init) => {
      const url = typeof input === 'string' ? input : input.url
      if (url.includes('save_attachment_bytes')) window.__saveCalls += 1
      return originalFetch(input, init)
    }
  })()`)
  const chipsBefore = (await chipsInfo(evaluate)).length
  await pasteFiles(evaluate, [{ name: TOO_BIG_NAME, size: ATTACHMENT_LIMIT_BYTES + 1 }])
  const warned = await waitFeed(evaluate, ERROR_TOO_LARGE)
  check('D1 colar acima de 20 MB mostra o aviso exato', warned !== null)
  check('D1 nenhum byte do arquivo foi enviado ao backend', (await evaluate('window.__saveCalls')) === 0, await evaluate('window.__saveCalls'))
  check('D1 o arquivo grande não entra na barra', (await chipsInfo(evaluate)).length === chipsBefore)
}

async function main() {
  if (MODE === 'report') return kit.report()
  if (MODE === 'restore' || MODE === 'post') return
  if (MODE === 'pre') {
    if (PHASE === FIRST_PHASE) kit.resetDataDir()
    mkdirSync(OUT_DIR, { recursive: true })
    return
  }
  const cdp = createCdp({ port: process.env.PERSIST_CDP_PORT, appUrlPrefix: process.env.PERSIST_APP_URL })
  await cdp.connect()
  try {
    await cdp.waitForAppMount()
    await sleep(SETTLE_MS * 2)
    if (PHASE === 'cli-ausente') await runCliAusente(cdp)
    else if (PHASE === 'limpar') await runLimpar(cdp)
    else await runComposer(cdp)
  } finally {
    cdp.close()
  }
}

main().catch((error) => {
  check(`erro de execução na fase ${PHASE}`, false, String(error.stack ?? error))
  process.exitCode = 1
})
