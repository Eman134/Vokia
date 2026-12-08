// Garante locale determinístico pt-BR nos testes de frontend (Node 24 expõe navigator.language = 'en-US' no CI).
const current = typeof globalThis.navigator !== 'undefined' ? globalThis.navigator.language : ''
if (!current || !current.toLowerCase().startsWith('pt')) {
  Object.defineProperty(globalThis, 'navigator', {
    value: { ...(globalThis.navigator ?? {}), language: 'pt-BR', languages: ['pt-BR', 'pt'] },
    configurable: true,
    writable: true,
  })
}
