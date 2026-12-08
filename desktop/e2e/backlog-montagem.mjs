// Funções de página (serializadas e executadas no WebView) que montam o modal do backlog dentro do app já aberto,
// com o pinia e a instância de Vue do próprio app. Não podem usar constantes do Node.

export async function pageMountModal() {
  const vueUrl = performance.getEntriesByType('resource').map((entry) => entry.name).find((name) => name.includes('/node_modules/.vite/deps/vue.js'))
  const vue = await import(vueUrl)
  const { default: BacklogItemModal } = await import('/src/features/backlog/BacklogItemModal.vue')
  const { useBacklog } = await import('/src/features/backlog/useBacklog.ts')
  const { useItemPlan } = await import('/src/features/backlog/useItemPlan.ts')
  const pinia = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia
  const events = []
  const host = document.createElement('div')
  document.body.append(host)
  const app = vue.createApp({ render: () => vue.h(BacklogItemModal, { onMainAction: () => events.push('main-action') }) })
  app.use(pinia)
  app.mount(host)
  // useTeam.ts foi dividido (48B-2): a visão `team` junta connection, feed e requests, na ordem em que o campo existe.
  const stores = pinia._s
  const split = ['connection', 'feed', 'requests'].map((id) => stores.get(id)).filter(Boolean)
  const team = new Proxy({}, { get: (_, prop) => split.find((store) => prop in store)?.[prop] })
  window.__bk = { app, host, events, backlog: useBacklog(pinia), plan: useItemPlan(pinia), team }
}

export function pageUnmountModal() {
  if (window.__bk === undefined) return
  window.__bk.app.unmount()
  window.__bk.host.remove()
  delete window.__bk
}

// O modal só reage a mudança de openId entre ticks: fechar e reabrir no mesmo tick esconderia o estado de abertura.
export async function pageSeed(items, openId) {
  const { backlog } = window.__bk
  backlog.close()
  await new Promise((resolve) => setTimeout(resolve, 50))
  backlog.items.splice(0, backlog.items.length, ...items)
  if (openId) backlog.open(openId)
}
