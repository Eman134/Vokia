import { onMounted, ref, watch } from 'vue'
import { useProjects } from '../../projects/useProjects'
import type { DiffTarget } from '../../sidePanel/useSidePanel'
import { useCommitHistory } from './useCommitHistory'
import { useDiffScope } from './useDiffScope'
import { useDiffViewer } from './useDiffViewer'
import { useGitActions } from './useGitActions'
import { useReviewComment } from './useReviewComment'
import { useWorkingChanges } from './useWorkingChanges'

export type DiffSidebarTab = 'changes' | 'history'

export interface DiffPageOptions {
  embeddedTarget?: () => DiffTarget | null
  autoMount?: boolean
  shouldLoad?: () => boolean
  onMutated?: () => void | Promise<void>
}

// Monta as partes da página de diff e decide o que recarregar quando o projeto, o escopo ou a aba mudam.
// Embutida no panel, o alvo vem de quem a abriu e o alvo pendente da página fica para a página.
export function useDiffPage(options: DiffPageOptions = {}) {
  const { embeddedTarget, autoMount = true, shouldLoad = () => true, onMutated } = options
  const projects = useProjects()
  const error = ref<string | null>(null)
  const tab = ref<DiffSidebarTab>('changes')
  const scope = useDiffScope()
  const viewer = useDiffViewer()
  const changes = useWorkingChanges(scope, viewer, error)
  const history = useCommitHistory(scope, viewer)
  const git = useGitActions({ scope, error, refreshAll, onMutated })
  const review = useReviewComment({ scope, filePath: changes.selectedPath, branch: changes.branch })

  async function refreshAll(): Promise<void> {
    await scope.loadOptions()
    await Promise.all([changes.load(), git.loadSummary(), history.load(tab.value === 'history')])
  }

  const applyOpeningTarget = () => (embeddedTarget ? scope.applyTarget(embeddedTarget()) : scope.applyPendingTarget())

  if (autoMount) {
    onMounted(() => {
      applyOpeningTarget()
      void refreshAll()
    })
  }

  if (embeddedTarget) watch(embeddedTarget, (target) => scope.applyTarget(target))

  watch(
    () => projects.selected?.id,
    () => {
      scope.reset()
      applyOpeningTarget()
      if (shouldLoad()) void refreshAll()
    },
  )

  watch([scope.rootPath, scope.baseRef, scope.targetRef], () => {
    if (!shouldLoad()) return
    void changes.load()
    void git.loadSummary()
    if (tab.value === 'history') {
      history.forgetSelection()
      void history.load()
    }
  })

  watch(tab, (next) => {
    if (!shouldLoad()) return
    void (next === 'history' ? history.reopenSelection() : changes.load())
  })

  return { error, tab, scope, viewer, changes, history, git, review, refreshAll, applyOpeningTarget }
}

export type DiffPageState = ReturnType<typeof useDiffPage>
