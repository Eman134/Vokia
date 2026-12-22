import { ref, watch, type Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../../shell/useNavigation'
import { useProjects } from '../../projects/useProjects'
import { useRequests } from '../../team/useRequests'
import type { WorkspaceDiffLine } from '../../workspaceTree/workspaceTreeApi'
import type { DiffScope } from './useDiffScope'

const SCOPE_SEPARATOR = ' · '

interface ReviewCommentArgs {
  scope: DiffScope
  filePath: Ref<string | null>
  branch: Ref<string | null>
}

// Comentário numa linha do diff, enviado à conversa como pedido de revisão para o agente.
export function useReviewComment({ scope, filePath, branch }: ReviewCommentArgs) {
  const { t } = useI18n()
  const projects = useProjects()
  const requests = useRequests()
  const navigation = useNavigation()
  const line = ref<WorkspaceDiffLine | null>(null)
  const text = ref('')

  function start(target: WorkspaceDiffLine): void {
    if (target.kind === 'hunk') return
    line.value = target
    text.value = ''
  }

  function cancel(): void {
    line.value = null
    text.value = ''
  }

  watch(filePath, cancel)

  function scopeSuffix(): string {
    const parts = [
      scope.worktree.value?.branch ?? branch.value,
      scope.activeBaseRef.value ? `base:${scope.activeBaseRef.value}` : null,
      scope.activeTargetRef.value ? `target:${scope.activeTargetRef.value}` : null,
    ].filter(Boolean)
    return parts.length > 0 ? ` (${parts.join(SCOPE_SEPARATOR)})` : ''
  }

  async function send(): Promise<void> {
    const project = projects.selected
    const file = filePath.value
    const note = text.value.trim()
    if (!project || !file || !note) return
    const lineNumber = line.value?.newLine ?? line.value?.oldLine
    const location = lineNumber ? `${file}:${lineNumber}` : file
    const payload = `[${t('diffPage.reviewPrefix')}${SCOPE_SEPARATOR}${location}${scopeSuffix()}]\n${note}`
    const itemId = scope.worktree.value?.itemId ?? undefined
    cancel()
    navigation.openConversation()
    await requests.send(payload, null, { projectId: project.id, itemId })
  }

  return { line, text, start, cancel, send }
}

export type ReviewComment = ReturnType<typeof useReviewComment>
