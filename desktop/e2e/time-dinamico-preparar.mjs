// Etapa 50B. Deixa o app isolado com um projeto selecionado e a página de Conversas aberta, como as suítes esperam.
import { createCdp, selectBaseProject } from './cdp-comum.mjs'

const cdp = createCdp({ port: 9222, appUrlPrefix: 'http://localhost:1420' })
await cdp.connect()
await cdp.waitForAppMount()
const project = await selectBaseProject(cdp.evaluate)
await cdp.evaluate(`location.reload()`).catch(() => {})
cdp.close()
console.log(`projeto selecionado: ${project.name}`)
