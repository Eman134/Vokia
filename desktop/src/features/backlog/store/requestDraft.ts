import { ref } from 'vue'
import { useNavigation } from '../../../shell/useNavigation'
import { useProjects } from '../../projects/useProjects'
import type { VokiaMessage } from '../../team/events'
import { useFeed } from '../../team/useFeed'
import { createBacklogItem, createRequestFromProposal } from '../backlogApi'
import { ORIGIN_USER, type NewRequestDraft } from '../backlogTypes'
import type { CardWorkspaceInput } from '../cardWorkspaceApi'
import { TASKS_COPY } from '../tasksPageCopy'
import type { BacklogState } from './backlogState'
import type { BacklogSync } from './backlogSync'

export interface SubmitRequestOptions {
  openThread?: boolean
  workspace?: CardWorkspaceInput
}

// Pedido novo: o rascunho do diálogo e a criação a partir de propostas dos agentes no chat.
export function createRequestDraft(state: BacklogState, sync: BacklogSync, open: (id: string) => void) {
  const feed = useFeed()
  const navigation = useNavigation()
  const projects = useProjects()
  const draft = ref<NewRequestDraft | null>(null)
  const openInTasksAfterCreate = ref(false)
  const creating = ref(false)
  const createdProposals = ref<string[]>([])

  function start(prefill?: Partial<NewRequestDraft>, options?: { openInTasks?: boolean }): void {
    if (!projects.selected) {
      feed.notify(TASKS_COPY.noProjectNotice)
      return
    }
    openInTasksAfterCreate.value = Boolean(options?.openInTasks)
    draft.value = { title: '', description: '', origin: ORIGIN_USER, links: [], ...prefill }
  }

  function discard(): void {
    draft.value = null
    openInTasksAfterCreate.value = false
  }

  function cancel(): void {
    if (!creating.value) discard()
  }

  function showCreated(id: string, openInTasks: boolean, openThread: boolean): void {
    if (openInTasks) {
      navigation.goTo('backlog')
      open(id)
    } else if (openThread) {
      feed.showScreen({ kind: 'thread', itemId: id })
    }
  }

  async function submit(options?: SubmitRequestOptions): Promise<boolean> {
    const current = draft.value
    const projectId = projects.selected?.id
    const title = current?.title.trim()
    if (!current || projectId === undefined || !title || creating.value) return false
    creating.value = true
    try {
      const openInTasks = openInTasksAfterCreate.value
      const fields = { title, description: current.description.trim() || undefined, origin: current.origin, links: current.links }
      const created = await createBacklogItem(projectId, fields, options?.workspace)
      if (draft.value === current) discard()
      if (state.loadedProjectId.value === projectId) state.items.value = [...state.items.value, created]
      showCreated(created.id, openInTasks, Boolean(options?.openThread))
      return true
    } catch (error) {
      state.reportError(error)
      return false
    } finally {
      creating.value = false
    }
  }

  function proposalKey(message: VokiaMessage): string {
    return `${message.time}:${message.from}`
  }

  function proposalCreated(message: VokiaMessage): boolean {
    return createdProposals.value.includes(proposalKey(message))
  }

  // A marca só vale nesta sessão; depois de reabrir o app, a recusa de título repetido do banco segura o duplicado.
  async function createFromProposal(message: VokiaMessage): Promise<void> {
    const proposal = message.requestProposal
    const projectId = message.projectId
    if (!proposal || projectId === null || message.from === 'user' || proposalCreated(message)) return
    try {
      await createRequestFromProposal(projectId, message.from, proposal)
    } catch (error) {
      feed.notify(String(error))
      return
    }
    createdProposals.value = [...createdProposals.value, proposalKey(message)]
    await sync.reloadAfterAgentChange(projectId)
  }

  return { draft, creating, start, discard, cancel, submit, proposalCreated, createFromProposal }
}
