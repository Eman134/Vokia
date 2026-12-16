import assert from 'node:assert/strict'
import test from 'node:test'
import { createJiti } from 'jiti'

const jiti = createJiti(import.meta.url)

const { splitChangedFilePath } = jiti('../src/features/workspaceTree/filePresentation.ts')

test('splitChangedFilePath returns empty dir for root-level files', () => {
  assert.deepEqual(splitChangedFilePath('README.md'), {
    stem: 'README',
    ext: '.md',
    dir: '',
  })
  assert.deepEqual(splitChangedFilePath('.gitignore'), {
    stem: '.gitignore',
    ext: '',
    dir: '',
  })
})

test('splitChangedFilePath keeps short directory paths intact', () => {
  assert.deepEqual(splitChangedFilePath('desktop/package.json'), {
    stem: 'package',
    ext: '.json',
    dir: 'desktop',
  })
  assert.deepEqual(splitChangedFilePath('desktop/src/App.vue'), {
    stem: 'App',
    ext: '.vue',
    dir: 'desktop/src',
  })
})

test('splitChangedFilePath compacts deep paths to trailing segments', () => {
  assert.deepEqual(
    splitChangedFilePath('desktop/src/features/providers/modelPicker/ProviderActionableState.vue'),
    {
      stem: 'ProviderActionableState',
      ext: '.vue',
      dir: '…/providers/modelPicker',
    },
  )
})

test('splitChangedFilePath normalizes Windows backslashes', () => {
  assert.deepEqual(
    splitChangedFilePath('desktop\\src\\features\\search\\useGitStatus.ts'),
    {
      stem: 'useGitStatus',
      ext: '.ts',
      dir: '…/features/search',
    },
  )
})
