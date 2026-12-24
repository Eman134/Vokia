// Falhas cobertas: ruído/alucinações do Whisper passando como pedido, palavras duplicadas entre chunks de fala
// e chamadas de voz sem contexto dos elementos selecionados no protótipo.
// Execução: cd desktop && node --import ./tests/setup-locale.mjs --test tests/voice-call-validacao.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)
const { cleanSegment, mergeVoiceSegments } = jiti('../src/features/team/bar/voiceCall/callIntent.ts')
const { prototypeBarRoute, prototypeCallRequest } = jiti('../src/features/prototype/prototypeAgentRequest.ts')

test('cleanSegment filtra alucinações PT/EN e mantém respostas curtas válidas', () => {
  assert.equal(cleanSegment('Obrigado por assistir!'), null)
  assert.equal(cleanSegment('Se inscreva no canal'), null)
  assert.equal(cleanSegment('Amém.'), null)
  assert.equal(cleanSegment('sim sim sim'), null)
  assert.equal(cleanSegment('1/2'), null)
  assert.equal(cleanSegment('[BLANK_AUDIO]'), null)

  assert.equal(cleanSegment('ok'), 'ok')
  assert.equal(cleanSegment('sim'), 'sim')
  assert.equal(cleanSegment('não'), 'não')
  assert.equal(cleanSegment('muda esse botão para azul'), 'muda esse botão para azul')
})

test('mergeVoiceSegments remove sobreposição entre chunks consecutivos e ajusta pontuação', () => {
  assert.equal(
    mergeVoiceSegments(['muda o botão', 'botão para azul', 'para azul , por favor']),
    'muda o botão para azul, por favor',
  )
  assert.equal(
    mergeVoiceSegments(['  ', 'aumenta o título', '']),
    'aumenta o título',
  )
})

test('prototypeCallRequest inclui elementos selecionados quando presentes', () => {
  const withoutSelection = prototypeCallRequest(
    { documentId: 'proto-1', title: 'Login' },
    'direct',
    'aumenta o título',
  )
  assert.ok(withoutSelection.includes('[Login](artifact://proto-1)'))
  assert.ok(withoutSelection.includes('aumenta o título'))
  assert.ok(!withoutSelection.includes('frame-main'))

  const withSelection = prototypeCallRequest(
    {
      documentId: 'proto-1',
      title: 'Login',
      elements: [
        {
          frameId: 'frame-main',
          selector: '#cta',
          path: 'main > button#cta',
          tag: 'button',
          text: 'Entrar',
        },
      ],
    },
    'balanced',
    'deixa isso azul',
  )
  assert.ok(withSelection.includes('frame-main'))
  assert.ok(withSelection.includes('button#cta'))
  assert.ok(withSelection.includes('Entrar'))
  assert.ok(withSelection.includes('deixa isso azul'))
})

test('prototypeBarRoute inclui componente, arquivo, classes e snippet HTML da seleção', () => {
  const route = prototypeBarRoute(
    { documentId: 'proto-1', title: 'Login', assignee: 'lumen' },
    null,
    'muda a cor',
    [
      {
        frameId: 'frame-main',
        selector: '#cta',
        path: 'main > button#cta',
        tag: 'button',
        text: 'Entrar',
        outerHtml:
          '<button id="cta" class="btn btn-primary __vokia_selected__" data-component="LoginButton" data-file="src/Login.vue">Entrar</button>',
      },
    ],
  )
  assert.equal(route.to, 'lumen')
  assert.ok(route.body.includes('componente=LoginButton'))
  assert.ok(route.body.includes('arquivo=src/Login.vue'))
  assert.ok(route.body.includes('.btn.btn-primary'))
  assert.ok(!route.body.includes('__vokia_selected__'))
  assert.ok(route.body.includes('muda a cor'))
})
