// Teste E2E no Aplicativo Vokia Real via CDP
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCdp, selectBaseProject, waitUntil, sleep } from './cdp-comum.mjs'

const OUT_DIR = 'desktop/e2e/evidencias-limite-real'
mkdirSync(OUT_DIR, { recursive: true })

console.log('=== Iniciando Teste no Aplicativo Vokia Real ===\n')

async function main() {
  const cdp = createCdp({ port: 9222, appUrlPrefix: 'http://localhost:1420' })
  console.log('Conectando ao aplicativo Vokia via CDP...')
  await cdp.connect()
  console.log('Conectado! Aguardando montagem do app Vue...')

  await cdp.waitForAppMount()
  console.log('App Vue montado com sucesso!')

  console.log('Selecionando projeto de base...')
  const project = await selectBaseProject(cdp.evaluate)
  console.log(`Projeto selecionado: ${project.name} (ID: ${project.id})`)

  // Garante que Axiom começa configurado com claude e modelo haiku
  await cdp.invoke('update_agent', {
    id: 'axiom',
    draft: {
      name: 'Axiom',
      role: 'Tech Lead',
      avatar: 'quarzo',
      cli: 'claude',
      model: 'haiku',
      modelTier: 'basic',
      command: 'claude'
    }
  })
  await cdp.evaluate(`document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('roster').load()`)
  await sleep(1000)

  // Inspeciona perfis do elenco
  const rosterState = await cdp.evaluate(`(() => {
    const s = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('roster');
    return {
      keys: Object.keys(s),
      agents: s.agents,
      profiles: s.profiles
    };
  })()`)
  console.log('Roster state:', JSON.stringify(rosterState))

  // Tira screenshot inicial
  const shot1 = await cdp.send('Page.captureScreenshot', { format: 'png' })
  writeFileSync(join(OUT_DIR, '01-inicio.png'), Buffer.from(shot1.data, 'base64'))
  console.log('Screenshot 01-inicio.png salvo.')

  // Limpa balões anteriores, reseta notice e recarrega roster
  await cdp.evaluate(`(() => {
    const b = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('balloons');
    if (b) b.dismiss();
    const u = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('usageLimit');
    if (u) u.notice = null;
    const r = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('roster');
    if (r) r.load();
  })()`)
  await sleep(1000)

  // Envia pedido para Axiom (não-builtin, usa claude)
  console.log(`Enviando pedido "Responda OK" para Axiom (builtin: false, cli: claude) no projeto ${project.id}...`)
  const sendRes = await cdp.invoke('send_request', {
    text: 'Responda OK',
    to: 'axiom',
    projectId: project.id
  })
  console.log('Resultado do send_request:', JSON.stringify(sendRes))

  // Aguarda evento de Limite de Uso e balão de migração
  console.log('Aguardando a CLI real responder e o Vokia reconhecer o Limite de Uso...')
  const limitState = await waitUntil(async () => {
    return cdp.evaluate(`(() => {
      const store = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('usageLimit');
      const balloons = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('balloons');
      const notice = store ? store.notice : null;
      const current = balloons ? balloons.current : null;
      if (current && current.id === 'limit-exhausted:axiom') {
        return {
          notice,
          visible: store.visible,
          resumable: store.resumable,
          balloon: {
            id: current.id,
            title: current.title,
            text: current.text,
            actions: current.actions
          }
        };
      }
      return null;
    })()`)
  }, 30000)

  if (!limitState) {
    throw new Error('O aplicativo não recebeu o evento de limite de uso dentro do tempo limite.')
  }

  console.log('\n[SUCESSO] Limite de Uso recebido no aplicativo Vokia:')
  console.log('  notice:', JSON.stringify(limitState.notice))
  console.log('  visible:', limitState.visible)
  console.log('  balloon:', JSON.stringify(limitState.balloon))

  // Verifica elementos na DOM
  const domInfo = await cdp.evaluate(`(() => {
    const noticeEl = document.querySelector('[data-testid="usage-limit-notice"]') || document.querySelector('.text-warn-text');
    const balloonEl = document.querySelector('div[role="status"]');
    const buttons = [...document.querySelectorAll('button')].map(b => b.textContent.trim());
    return {
      noticeText: noticeEl ? noticeEl.textContent.trim() : null,
      balloonText: balloonEl ? balloonEl.textContent.trim() : null,
      migrationButton: buttons.find(b => b.includes('Migrar para Codex')),
      waitButton: buttons.find(b => b.includes('Esperar'))
    };
  })()`)

  console.log('  Texto do aviso na barra:', domInfo.noticeText)
  console.log('  Texto do balão na tela:', domInfo.balloonText)
  console.log('  Botão de migração presente:', domInfo.migrationButton)
  console.log('  Botão de esperar presente:', domInfo.waitButton)

  // Captura screenshot da tela inteira do aplicativo Vokia com o balão e aviso
  await sleep(1000)
  const shot = await cdp.send('Page.captureScreenshot', { format: 'png' })
  const shotPath = join(OUT_DIR, '03-vokia-app-limite-real.png')
  writeFileSync(shotPath, Buffer.from(shot.data, 'base64'))
  console.log(`Screenshot capturado e salvo em: ${shotPath}`)

  // Validações
  if (!domInfo.noticeText || !domInfo.noticeText.includes('Limite esgotado')) {
    throw new Error(`Texto do aviso inesperado: ${domInfo.noticeText}`)
  }
  if (!domInfo.migrationButton) {
    throw new Error('Botão "Migrar para Codex e continuar" não foi encontrado na UI.')
  }
  if (!domInfo.waitButton) {
    throw new Error('Botão "Esperar" não foi encontrado na UI.')
  }

  // Clica no botão de migrar para Codex
  console.log('\nTestando clique no botão "Migrar para Codex e continuar"...')
  await cdp.evaluate(`(() => {
    const btn = [...document.querySelectorAll('button')].find(b => b.textContent.includes('Migrar para Codex'));
    if (btn) btn.click();
  })()`)

  await sleep(1500)

  const axiomMigrated = await cdp.evaluate(`(() => {
    const s = document.querySelector('#app').__vue_app__.config.globalProperties.$pinia._s.get('roster');
    const a = s.agents.find(item => item.id === 'axiom');
    return JSON.parse(JSON.stringify(a));
  })()`)

  console.log('Axiom após migração no aplicativo:', JSON.stringify(axiomMigrated))
  if (axiomMigrated.cli !== 'codex') {
    throw new Error(`Axiom não migrou para codex. CLI atual: ${axiomMigrated.cli}`)
  }

  // Screenshot pós-migração
  const shotMigrated = await cdp.send('Page.captureScreenshot', { format: 'png' })
  const shotMigratedPath = join(OUT_DIR, '04-vokia-app-pos-migracao.png')
  writeFileSync(shotMigratedPath, Buffer.from(shotMigrated.data, 'base64'))
  console.log(`Screenshot pós-migração salvo em: ${shotMigratedPath}`)

  console.log('\n=== Todas as verificações no aplicativo Vokia real PASSARAM! ===')
  cdp.close()
}

main().catch(err => {
  console.error('\n[ERRO]', err)
  process.exit(1)
})
