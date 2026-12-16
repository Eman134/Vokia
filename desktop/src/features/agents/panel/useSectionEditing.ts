import { nextTick, ref } from 'vue'
import { useAgentSections } from '../useAgentSections'

// Criar e renomear seções do painel: só uma edição de nome por vez, e o foco volta ao botão que abriu a criação.
export function useSectionEditing() {
  const sections = useAgentSections()
  const creating = ref(false)
  const newName = ref('')
  const newInput = ref<HTMLInputElement | null>(null)
  const newButtonWrap = ref<HTMLElement | null>(null)
  const renamingId = ref<string | null>(null)
  const renameValue = ref('')

  function openCreate(): void {
    creating.value = true
    newName.value = ''
    void nextTick(() => newInput.value?.focus())
  }

  function cancelCreate(): void {
    creating.value = false
    newName.value = ''
    void nextTick(() => newButtonWrap.value?.querySelector('button')?.focus())
  }

  function submitCreate(): void {
    if (!sections.createSection(newName.value)) return
    creating.value = false
    newName.value = ''
  }

  function startRename(id: string, currentName: string): void {
    renamingId.value = id
    renameValue.value = currentName
  }

  function cancelRename(): void {
    renamingId.value = null
    renameValue.value = ''
  }

  function commitRename(id: string): void {
    if (renamingId.value !== id) return
    sections.renameSection(id, renameValue.value)
    cancelRename()
  }

  return { creating, newName, newInput, newButtonWrap, renamingId, renameValue, openCreate, cancelCreate, submitCreate, startRename, cancelRename, commitRename }
}

export type SectionEditing = ReturnType<typeof useSectionEditing>
