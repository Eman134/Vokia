// Falhas cobertas: bloco técnico de protótipo vazando na bolha do usuário (ou disparando toggle Raw/Preview),
// contexto técnico perdido ao enviar ao agente ou ao editar item da fila, mensagens legadas em pt-BR/en-US não sendo
// resumidas, e mensagens comuns que citam protótipo sem seleção sendo truncadas.
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { prototypeBarRoute } = jiti('../src/features/prototype/prototypeAgentRequest.ts')
const { splitPrototypeRequest, withoutPrototypeTargets } = jiti(
  '../src/features/team/message/prototypeRequestBlock.ts',
)

const TARGET = {
  documentId: 'proto-vokia',
  title: 'Site do Vokia — Protótipo Interativo',
  assignee: 'ember',
}

test('prototypeBarRoute envolve a seleção no marcador oculto mantendo todo o contexto para o agente', () => {
  const area = {
    stage: { x: 496, y: 115, width: 448, height: 93 },
    more: 0,
    frames: [
      {
        frameId: 'frame-main',
        rect: { left: 496, top: 115, width: 448, height: 93 },
        scroll: { x: 0, y: 0 },
        covered: [
          {
            frameId: 'frame-main',
            selector: 'a.hero-badge',
            path: '#topo > section:nth-of-type(1) > a',
            tag: 'a',
            text: 'v0.50.4',
            outerHtml: '<a class="hero-badge"><span>v0.50.4</span></a>',
            rect: { left: 496, top: 115, width: 200, height: 24 },
            share: 1,
          },
        ],
        container: null,
        near: [],
      },
    ],
  }

  const { body } = prototypeBarRoute(TARGET, null, 'quero algo clean\nsem travessões', [], area)
  assert.ok(body.includes('<!-- vokia:prototype-request:'))
  assert.ok(body.includes('frame-main'))
  assert.ok(body.includes('448×93'))
  assert.ok(body.includes('<a class="hero-badge">'))

  const parsed = splitPrototypeRequest(body)
  assert.deepEqual(parsed.prototype, {
    documentId: 'proto-vokia',
    title: 'Site do Vokia — Protótipo Interativo',
    hasTargets: true,
  })
  assert.equal(parsed.text, 'quero algo clean\nsem travessões')
  assert.ok(!parsed.text.includes('frame-main'))
  assert.ok(!parsed.text.includes('hero-badge'))
  assert.ok(!parsed.text.includes('vokia:prototype-request'))
  assert.equal(`${parsed.prefix}${parsed.text}${parsed.block}`, body)
})

test('mensagem legada em pt-BR (área marcada) é resumida para tag e prompt', () => {
  const legacy = `@Ember no protótipo [Site do Vokia — Protótipo Interativo](artifact://doc-123): Isso é muito slop. quero algo clean.

Área marcada em \`frame-main\`: x 496, y 115, 448×93 px, a partir do topo da página. A alteração vale só para o que está nessa área.
Fica dentro de \`#topo > section:nth-of-type(1)\`, a 496 px da esquerda e 55 px do topo dele. Trecho exato: \`<section class="hero">\`
O que há nela, só para achar o ponto no código (não é para mudar tudo):

- [2% na área] \`frame-main\` (Home · Site Oficial Vokia, rev. 7) › \`#topo > h1\` <h1> "Equipes de agentes de IA."
Trecho exato:
\`\`\`html
<h1 class="hero-h1">Equipes de agentes de IA.</h1>
\`\`\``

  const parsed = splitPrototypeRequest(legacy)
  assert.deepEqual(parsed.prototype, {
    documentId: 'doc-123',
    title: 'Site do Vokia — Protótipo Interativo',
    hasTargets: true,
  })
  assert.equal(parsed.text, 'Isso é muito slop. quero algo clean.')
  assert.equal(withoutPrototypeTargets(legacy), 'Isso é muito slop. quero algo clean.')
  assert.equal(`${parsed.prefix}${parsed.text}${parsed.block}`, legacy)
})

test('mensagem legada em en-US (área marcada) é resumida', () => {
  const legacy = `@Ember in prototype [Landing Page](artifact://doc-en): Make it cleaner.

Area marked in \`frame-main\`: x 10, y 20, 200×80 px, from the top of the page. The change applies only to what is in this area.`

  const parsed = splitPrototypeRequest(legacy)
  assert.deepEqual(parsed.prototype, {
    documentId: 'doc-en',
    title: 'Landing Page',
    hasTargets: true,
  })
  assert.equal(parsed.text, 'Make it cleaner.')
})

test('mensagem legada de seleção de elemento é resumida', () => {
  const legacy = `@Ember no protótipo [App](artifact://proto-2): deixa verde

\`frame-login\` (Login, rev. 3) › \`main > button\` <button> "Entrar"
Trecho exato: \`<button class="btn primary">Entrar</button>\``

  const parsed = splitPrototypeRequest(legacy)
  assert.deepEqual(parsed.prototype, {
    documentId: 'proto-2',
    title: 'App',
    hasTargets: true,
  })
  assert.equal(parsed.text, 'deixa verde')
})

test('mensagem citando protótipo sem seleção técnica permanece intacta', () => {
  const plain = '@Ember no protótipo [App](artifact://proto-3): troca a cor de fundo para claro\n\ne mantém o rodapé'
  const parsed = splitPrototypeRequest(plain)
  assert.equal(parsed.prototype, null)
  assert.equal(parsed.text, plain)
  assert.equal(parsed.prefix, '')
  assert.equal(parsed.block, '')
})
