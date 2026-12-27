// Panel lateral: abas, rascunhos, persistência por projeto e falta de espaço.
// Formas de falha cobertas: perder edição ao fechar, prévia engolir arquivo editado, mesmo caminho em dois worktrees,
// dado salvo inválido, terminal preso ao conjunto de um projeto e página esmagada em janela estreita.
import assert from 'node:assert/strict'
import test from 'node:test'
import { createJiti } from 'jiti'
import { ref } from 'vue'

const jiti = createJiti(import.meta.url)
const { useOpenFiles } = jiti('../src/features/workspaceTree/store/useOpenFiles.ts')
const { parsePanel, serializePanel, EMPTY_PANEL_SNAPSHOT } = jiti('../src/features/sidePanel/panelPersistence.ts')
const { panelSpace } = jiti('../src/features/sidePanel/panelWidths.ts')
const { artifactTabKey, parseArtifactTab, parseArtifactTabId, panelTabKind, TERMINAL_TAB_KEY, DIFF_TAB_KEY } = jiti('../src/features/workspaceTree/store/panelTabs.ts')

function panel(rootPath = '/repo') {
  const root = { value: rootPath }
  const active = { activeFilePath: ref(null), reload: async () => {}, clear: () => (active.activeFilePath.value = null) }
  const editorLayout = ref('hidden')
  const layout = { editorLayout, reveal: () => (editorLayout.value = 'split') }
  return { root, active, editorLayout, tabs: useOpenFiles(active, layout, () => root.value) }
}

const edit = (tabs, path, text) => tabs.setDraft(path, { text, base: 'original' })

test('fechar aba com edição não salva pede confirmação e só o descarte a remove', async () => {
  const { tabs } = panel()
  await tabs.openFile('a.ts')
  edit(tabs, 'a.ts', 'mudado')

  await tabs.closeOpenFile('a.ts')
  assert.deepEqual(tabs.openFiles.value, ['a.ts'])
  assert.equal(tabs.pendingClose.value, 'a.ts')

  await tabs.discardFile('a.ts')
  assert.deepEqual(tabs.openFiles.value, [])
  await tabs.openFile('a.ts')
  assert.equal(tabs.draftOf('a.ts'), undefined, 'o rascunho descartado não volta')
})

test('rascunho sem mudança não marca a aba nem impede o fechamento', async () => {
  const { tabs } = panel()
  await tabs.openFile('a.ts')
  tabs.setDraft('a.ts', { text: 'original', base: 'original' })
  assert.equal(tabs.dirtyFiles.value.size, 0)

  await tabs.closeOpenFile('a.ts')
  assert.deepEqual(tabs.openFiles.value, [])
})

test('aba editada não é trocada pela prévia seguinte nem levada por "fechar tudo"', async () => {
  const { tabs } = panel()
  await tabs.openFile('a.ts')
  edit(tabs, 'a.ts', 'mudado')
  await tabs.openFile('b.ts')
  await tabs.openFile('c.ts')
  assert.deepEqual(tabs.openFiles.value, ['a.ts', 'c.ts'])

  await tabs.closeFiles('all')
  assert.deepEqual(tabs.openFiles.value, ['a.ts'])
})

test('o rascunho fica preso ao worktree em que foi escrito', async () => {
  const { root, tabs } = panel('/repo')
  await tabs.openFile('a.ts')
  edit(tabs, 'a.ts', 'mudado')

  root.value = '/worktree'
  await tabs.selectOpenFile('a.ts')
  assert.equal(tabs.rootOf('a.ts'), '/repo', 'com edição pendente a aba não muda de raiz')
  assert.equal(tabs.draftOf('a.ts').text, 'mudado')

  await tabs.openFile('b.ts')
  assert.equal(tabs.rootOf('b.ts'), '/worktree')
  await tabs.discardFile('a.ts')
  await tabs.selectOpenFile('a.ts')
  assert.equal(tabs.rootOf('a.ts'), '/worktree', 'sem edição, abrir de novo segue a raiz em foco')
})

test('abas salvas voltam por projeto e a aba de terminal nunca vai junto', () => {
  const saved = serializePanel({
    tabs: ['a.ts', DIFF_TAB_KEY, TERMINAL_TAB_KEY],
    pinned: ['a.ts'],
    active: TERMINAL_TAB_KEY,
    roots: { 'a.ts': '/repo' },
    shown: true,
  })
  assert.deepEqual(parsePanel(saved), { tabs: ['a.ts', DIFF_TAB_KEY], pinned: ['a.ts'], active: null, roots: { 'a.ts': '/repo' }, shown: true })
})

test('dado salvo inválido vira panel vazio ou é filtrado', () => {
  for (const raw of [null, '', '{', 'null', '42']) assert.deepEqual(parsePanel(raw), EMPTY_PANEL_SNAPSHOT, String(raw))
  const dirty = JSON.stringify({ tabs: ['a', 'a', 7], pinned: ['x'], active: 'x', roots: { a: 3, x: '/y' }, shown: 'sim' })
  assert.deepEqual(parsePanel(dirty), { tabs: ['a'], pinned: [], active: null, roots: {}, shown: false })
})

test('cada chave de aba é classificada pelo seu conteúdo', () => {
  assert.deepEqual(['a.ts', 'artifact:x', 'artifact:2:documento-1', DIFF_TAB_KEY, TERMINAL_TAB_KEY].map(panelTabKind), ['file', 'artifact', 'artifact', 'diff', 'terminal'])
})

test('chave de aba de artefato preserva projectId e aceita formato legado sem projeto', () => {
  const scoped = artifactTabKey('documento-1', 2)
  assert.equal(scoped, 'artifact:2:documento-1')
  assert.deepEqual(parseArtifactTab(scoped), { projectId: 2, artifactId: 'documento-1' })
  assert.equal(parseArtifactTabId(scoped), 'documento-1')

  const legacy = artifactTabKey('documento-1')
  assert.equal(legacy, 'artifact:documento-1')
  assert.deepEqual(parseArtifactTab(legacy), { projectId: null, artifactId: 'documento-1' })
  assert.equal(parseArtifactTabId(legacy), 'documento-1')
})

test('em janela estreita a coluna Files flutua e depois o panel toma a área', () => {
  assert.deepEqual(panelSpace(1400, 260, true), { hidePage: false, floatFiles: false })
  assert.deepEqual(panelSpace(900, 260, true), { hidePage: true, floatFiles: false })
  assert.deepEqual(panelSpace(560, 260, true), { hidePage: true, floatFiles: true })
  assert.deepEqual(panelSpace(560, 260, false), { hidePage: false, floatFiles: false }, 'sem panel nada se esconde')
})
