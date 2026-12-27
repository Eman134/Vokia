// Falhas cobertas: marca interna do editor ou imagem embutida indo no trecho (o patch não acharia a âncora), trecho
// longo mandado inteiro, trecho repetido apresentado como único, trecho inventado quando o navegador reescreve o HTML,
// iguais em outras telas esquecidos, área sem elemento chegando ao agente sem lugar, posição ignorando a rolagem da tela, e
// elemento só encostado na área apresentado como alvo inteiro.
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { areaWithSources, elementSource, MAX_FIND_CHARS } = jiti('../src/features/prototype/prototypeElementSource.ts')
const { prototypeBarRoute, prototypeCallNotes } = jiti('../src/features/prototype/prototypeAgentRequest.ts')

const LOGO = 'data:image/png;base64,AAAA'
const BUTTON = '<button class="btn primary">Entrar</button>'
const LONG_CARD = `<section class="card"><h2>Resumo</h2>${'<p>linha</p>'.repeat(200)}</section>`
const LOGIN = `<main><img src="asset:logo.png" class="logo">${BUTTON}<p>Um</p><p>Um</p>${LONG_CARD}<section class="card"><h2>Outro</h2></section></main>`
const HOME = '<main><button class="btn primary">Sair</button><button type="button" class="btn primary">Voltar</button></main>'

const frame = (id, title, html) => ({ id, title, html, revision: 3, width: 400, height: 300, x: 0, y: 0 })
const proto = {
  frames: [frame('frame-login', 'Login', LOGIN), frame('frame-home', 'Início', HOME)],
  assets: { 'logo.png': LOGO },
  components: { TabBar: '<nav class="tabs"><a>{{active}}</a></nav>' },
}
const element = (tag, outerHtml, path = `main > ${tag}`) => ({ frameId: 'frame-login', selector: tag, path, tag, text: '', outerHtml })
const occurrences = (find) => LOGIN.split(find).length - 1

test('o trecho sai do código-fonte, sem a marca do editor nem a imagem embutida', () => {
  const button = elementSource(proto, element('button', '<button class="btn primary __vokia_selected__">Entrar</button>'))
  assert.equal(button.find, BUTTON)
  assert.equal(button.occurrences, 1)
  const image = elementSource(proto, element('img', `<img src="${LOGO}" class="logo __vokia_selected__ __vokia_hover__">`))
  assert.equal(image.find, '<img src="asset:logo.png" class="logo">')
  const plain = elementSource(proto, element('p', '<p class="__vokia_selected__">Um</p>'))
  assert.equal(plain.find, '<p>Um</p>')
  assert.equal(plain.occurrences, 2)
})

test('elemento longo vira o menor começo que é único no frame', () => {
  const { find, occurrences: count } = elementSource(proto, element('section', LONG_CARD.replace('"card"', '"card __vokia_selected__"')))
  assert.ok(find.length <= MAX_FIND_CHARS, `${find.length}`)
  assert.ok(find.startsWith('<section class="card"><h2>R'), find)
  assert.equal(count, 1)
  assert.equal(occurrences(find), 1)
})

test('HTML reescrito pelo navegador cai na tag de abertura ou não promete trecho', () => {
  const nested = elementSource(proto, element('button', '<button class="btn primary __vokia_selected__">Entrar<br></button>'))
  assert.equal(nested.find, '<button class="btn primary">')
  assert.equal(elementSource(proto, element('div', '<div data-x="1">novo</div>')).find, null)
})

test('aponta as telas com o mesmo componente e o componente reutilizado', () => {
  const button = elementSource(proto, element('button', '<button class="btn primary __vokia_selected__">Entrar</button>'))
  assert.deepEqual(button.similar, [{ frameId: 'frame-home', count: 2 }])
  const nav = elementSource(proto, element('nav', '<nav class="tabs"><a>home</a></nav>'))
  assert.equal(nav.component, 'TabBar')
})

const TARGET = { documentId: 'proto-1', title: 'App', assignee: 'lumen' }

test('o pedido leva trecho pronto para o patch, tela, revisão e iguais', () => {
  const picked = { ...element('button', '<button class="btn primary __vokia_selected__">Entrar</button>'), text: 'Entrar' }
  const { body } = prototypeBarRoute(TARGET, null, 'deixa verde', [{ ...picked, source: elementSource(proto, picked) }])
  for (const part of ['deixa verde', 'artifact://proto-1', 'frame-login', 'Login', 'main > button', BUTTON, 'frame-home']) {
    assert.ok(body.includes(part), `falta ${part} em ${body}`)
  }
  assert.ok(!body.includes('__vokia_'))
})

test('área sem elemento chega com frame, medida, bloco em volta e vizinhos', () => {
  const area = {
    stage: { x: 0, y: 0, width: 100, height: 40 },
    more: 0,
    frames: [{
      frameId: 'frame-login',
      rect: { left: 12, top: 34, width: 100, height: 40 },
      scroll: { x: 0, y: 500 },
      covered: [],
      container: { ...element('main', '<main></main>', 'main'), rect: { left: 2, top: 4, width: 390, height: 280 } },
      near: [{ ...element('button', BUTTON), rect: { left: 12, top: 0, width: 80, height: 20 } }],
    }],
  }
  const { body } = prototypeBarRoute(TARGET, null, 'põe um banner', [], area)
  for (const part of ['frame-login', 'x 12, y 534', '100×40', '`main`, a 10 px da esquerda e 30 px do topo', '`main > button` (acima da área)']) assert.ok(body.includes(part), `falta ${part} em ${body}`)
  const notes = prototypeCallNotes({ documentId: 'proto-1', title: 'App', elements: [], area }, 'direct')
  assert.ok(notes.some((note) => note.value.includes('100×40')))
})

test('área com elementos é o alvo, e o que há nela vai como referência com o trecho e a parte alcançada', () => {
  const inside = { ...element('button', BUTTON), rect: { left: 12, top: 40, width: 80, height: 20 }, share: 1 }
  const cut = { ...element('section', LONG_CARD), rect: { left: 0, top: 60, width: 400, height: 200 }, share: 0.3 }
  const area = areaWithSources(proto, {
    stage: { x: 0, y: 0, width: 100, height: 40 },
    more: 0,
    frames: [{ frameId: 'frame-login', rect: { left: 12, top: 34, width: 100, height: 40 }, scroll: { x: 0, y: 0 }, covered: [inside, cut], container: null, near: [] }],
  })
  const { body } = prototypeBarRoute(TARGET, null, 'troca isso', [], area)
  for (const part of ['só para o que está nessa área', BUTTON, '- [30% na área] `frame-login`', 'não é para mudar tudo']) assert.ok(body.includes(part), `falta ${part} em ${body}`)
  assert.ok(!body.includes('[100%'), body)
})

test('área no fundo do canvas informa a posição livre', () => {
  const area = { stage: { x: 900, y: 10, width: 300, height: 200 }, more: 0, frames: [] }
  const { body } = prototypeBarRoute(TARGET, null, 'cria uma tela aqui', [], area)
  // Em coordenadas de frame: o palco tem 48 px de margem que o agente não conhece.
  assert.ok(body.includes('x 852, y -38') && body.includes('300×200'), body)
})
