// Protótipo do jeito do usuário: pede na conversa, abre o canvas, pede uma mudança pela barra e desfaz pelo histórico.
import { CHANNEL_NAME } from './conversa.mjs'
import { label, testId } from './tela.mjs'

const PROTOTYPE_KIND = 'prototipo'
const DESIGN_FRAME = 'frame-design'
const MIN_SCREENS = 2
const OLD_TEXT = 'Entrar'
const NEW_TEXT = 'Acessar minha conta'
const CANVAS_TIMEOUT_MS = 30000
const EDIT_TIMEOUT_MS = 15 * 60 * 1000
const UNDO_TIMEOUT_MS = 60000

async function screensOf(reader, id) {
  return (await reader.screens(id)).filter((frame) => frame.id !== DESIGN_FRAME)
}

const htmlOf = async (reader, id) => (await screensOf(reader, id)).map((frame) => frame.html ?? '').join('\n')

async function checkCreate({ check, screen, reader, user, state }) {
  await screen.openChannel(CHANNEL_NAME)
  await user.say(`Quero ver um protótipo do login da loja no celular: uma tela com e-mail, senha e o botão "${OLD_TEXT}", e uma tela de boas-vindas que abre quando clico nesse botão. Capriche no visual.`)
  const prototype = (await reader.artifacts()).find((artifact) => artifact.kind === PROTOTYPE_KIND)
  check('o pedido virou um protótipo', prototype !== undefined)
  if (!prototype) return
  state.prototype = prototype
  const screens = await screensOf(reader, prototype.id)
  const html = screens.map((frame) => frame.html ?? '').join('\n')
  check('o protótipo tem as telas pedidas, com senha e botão', screens.length >= MIN_SCREENS && /type=["']?password/i.test(html) && html.includes(OLD_TEXT), screens.map((frame) => frame.title))
  check('o botão leva a uma tela que existe', screens.some((frame) => new RegExp(`data-go-to=["']${frame.id}["']`).test(html)), screens.map((frame) => frame.id))
}

async function checkEditAndUndo({ check, screen, reader, user, state }) {
  if (!state.prototype) throw new Error('não há protótipo para editar')
  const { id, title } = state.prototype
  await screen.openPage('canvas')
  await screen.click(`button[aria-label="${label('artifacts.openArtifactAria', { title })}"]`)
  check('o usuário abre o protótipo no canvas, com as telas desenhadas', (await screen.sees(testId('prototype-canvas-view'), CANVAS_TIMEOUT_MS)) && (await screen.sees(testId('prototype-html-frame'), CANVAS_TIMEOUT_MS)))

  const original = await htmlOf(reader, id)
  await screen.sendFromBar(`Troque o texto do botão "${OLD_TEXT}" por "${NEW_TEXT}" e não mude mais nada.`)
  await user.waitFor('a mudança no protótipo', EDIT_TIMEOUT_MS, async () => (await htmlOf(reader, id)).includes(NEW_TEXT))
  await user.waitIdle('mudança no protótipo')
  check('o pedido feito no canvas mudou o protótipo', !original.includes(NEW_TEXT) && (await htmlOf(reader, id)).includes(NEW_TEXT))

  await screen.click(testId('prototype-panel-history'))
  await screen.click(testId('prototype-undo-turn'))
  const undone = await user.waitFor('o protótipo voltar', UNDO_TIMEOUT_MS, async () => !(await htmlOf(reader, id)).includes(NEW_TEXT))
  check('desfazer no histórico devolve o protótipo ao que era', undone && (await htmlOf(reader, id)).includes(OLD_TEXT))
}

export const PROTOTYPE_SCENARIOS = [
  ['pedir um protótipo', checkCreate],
  ['mudar e desfazer no canvas', checkEditAndUndo],
]
