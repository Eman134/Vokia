const APP_DEBUG_LIST_URL = 'http://127.0.0.1:9222/json/list'
const APP_URL_PREFIX = 'http://localhost:1420'
const MUTATION_ID = 'mutacao-7d-barra'
const MUTATION_CSS = 'form{position:fixed!important;left:0!important;top:0!important;z-index:60!important}'
const HITS_JS = `(() => {
  const column = document.querySelector('nav[aria-label="Workspace"]').parentElement.parentElement
  const hit = (el) => {
    const r = el.getBoundingClientRect()
    const top = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)
    return top !== null && column.contains(top)
  }
  return {
    logo: hit(document.querySelector('a[aria-label^="Vokia"]')),
    toggle: hit(document.querySelector('button[aria-label^="Expandir"], button[aria-label^="Recolher"]')),
  }
})()`

let send
const results = []

function check(name, expected, actual) {
  const passed = JSON.stringify(expected) === JSON.stringify(actual)
  results.push({ name, passed })
  console.log(`${passed ? 'PASSOU' : 'FALHOU'} | ${name} | esperado ${JSON.stringify(expected)} | obtido ${JSON.stringify(actual)}`)
}

async function connect(listUrl, urlMatches) {
  const targets = await (await fetch(listUrl)).json()
  const target = targets.find((item) => item.type === 'page' && urlMatches(item.url))
  if (!target) {
    throw new Error(`página não encontrada no CDP (${listUrl})`)
  }
  const socket = new WebSocket(target.webSocketDebuggerUrl)
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve, { once: true })
    socket.addEventListener('error', () => reject(new Error('falha ao conectar no CDP')), { once: true })
  })
  return socket
}

function createClient(socket) {
  let nextId = 1
  const pending = new Map()
  socket.addEventListener('message', (event) => {
    const message = JSON.parse(event.data)
    const waiter = pending.get(message.id)
    if (waiter === undefined) {
      return
    }
    pending.delete(message.id)
    if (message.error) {
      waiter.reject(new Error(message.error.message))
    } else {
      waiter.resolve(message.result)
    }
  })
  return (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = nextId
      nextId += 1
      pending.set(id, { resolve, reject })
      socket.send(JSON.stringify({ id, method, params }))
    })
}

async function evaluate(expression) {
  const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })
  if (exceptionDetails) {
    throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text)
  }
  return result.value
}

async function main() {
  const socket = await connect(APP_DEBUG_LIST_URL, (url) => url.startsWith(APP_URL_PREFIX))
  send = createClient(socket)
  try {
    const before = await evaluate(HITS_JS)
    check('antes da mutação: logo e toggle dentro do trilho', { logo: true, toggle: true }, before)
    await evaluate(`(() => {
      const style = document.createElement('style')
      style.id = ${JSON.stringify(MUTATION_ID)}
      style.textContent = ${JSON.stringify(MUTATION_CSS)}
      document.head.append(style)
    })()`)
    const mutated = await evaluate(HITS_JS)
    check('mutação (barra sobre o logo) é detectada: logo fora do trilho', { logo: false, toggle: true }, mutated)
    await evaluate(`document.getElementById(${JSON.stringify(MUTATION_ID)}).remove()`)
    const restored = await evaluate(HITS_JS)
    check('após remover a mutação: logo volta ao trilho', { logo: true, toggle: true }, restored)
  } finally {
    socket.close()
  }
  const failed = results.filter((result) => !result.passed).length
  console.log(`RESUMO | ${results.length - failed} de ${results.length} PASSOU`)
  process.exitCode = failed === 0 ? 0 : 1
}

main().catch((error) => {
  console.error(error)
  process.exitCode = 1
})
