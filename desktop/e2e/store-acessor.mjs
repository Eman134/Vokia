// Acessor duplo do store do time: a Etapa 15 (48B-2) divide `team` em `connection`, `feed` e `requests`.
// `STORE('team')` devolve uma visão única: cada campo vem do store novo que o possui; sem eles, do `team` antigo.
const PINIA_STORES_JS = `document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s`
const SPLIT_STORE_IDS = ['connection', 'feed', 'requests']

const TEAM_VIEW_JS = `((stores) => {
  const split = () => ${JSON.stringify(SPLIT_STORE_IDS)}.map((id) => stores.get(id)).filter(Boolean)
  const owner = (prop) => split().find((store) => prop in store) ?? stores.get('team')
  return new Proxy({}, {
    get: (_, prop) => {
      if (prop === '$subscribe') {
        return (callback, options) => {
          const owners = split()
          const unsubscribers = (owners.length ? owners : [stores.get('team')]).map((store) => store.$subscribe(callback, options))
          return () => unsubscribers.forEach((unsubscribe) => unsubscribe())
        }
      }
      return owner(prop)?.[prop]
    },
    set: (_, prop, value) => {
      owner(prop)[prop] = value
      return true
    },
    has: (_, prop) => prop in (owner(prop) ?? {}),
  })
})(${PINIA_STORES_JS})`

const TEAM_READY_JS = `(() => { const stores = ${PINIA_STORES_JS}; return stores.has('team') || stores.has('feed') })()`

export const STORE = (name) => (name === 'team' ? TEAM_VIEW_JS : `${PINIA_STORES_JS}.get('${name}')`)
export const TEAM_STORE_JS = STORE('team')
export const APP_MOUNTED_JS = `Boolean(document.querySelector('#app')?.__vue_app__?.config.globalProperties.$pinia && ${TEAM_READY_JS})`
