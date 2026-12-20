import { computed, ref } from 'vue'
import {
  getProjectCardSettings,
  importTrackerIssues,
  listTrackerIssues,
  type ImportReport,
  type IssueProvider,
  type ProjectCardSettingsView,
  type TrackerIssueEntry,
} from './issueSyncApi'

function messageOf(failure: unknown): string {
  return failure instanceof Error ? failure.message : String(failure)
}

export function issueSelectionKey(issue: Pick<TrackerIssueEntry, 'provider' | 'key'>): string {
  return `${issue.provider}:${issue.key}`
}

export function useIssueImport(projectId: () => number | undefined, onImported: (projectId: number) => Promise<void>) {
  const provider = ref<IssueProvider>('github')
  const search = ref('')
  const entries = ref<TrackerIssueEntry[]>([])
  const selected = ref<Set<string>>(new Set())
  const status = ref<ProjectCardSettingsView | null>(null)
  const loading = ref(false)
  const importing = ref(false)
  const error = ref<string | null>(null)
  const report = ref<ImportReport | null>(null)
  let requestSeq = 0

  const importable = computed(() => entries.value.filter((entry) => entry.cardId === null))
  const selectedIssues = computed(() => importable.value.filter((entry) => selected.value.has(issueSelectionKey(entry))))
  const unavailable = computed<'needsGithub' | 'needsGh' | 'needsLinearKey' | null>(() => {
    if (!status.value) return null
    if (provider.value === 'linear') return status.value.linearKeyConfigured ? null : 'needsLinearKey'
    if (!status.value.githubRepo) return 'needsGithub'
    return status.value.ghInstalled ? null : 'needsGh'
  })

  async function refresh(): Promise<void> {
    const id = projectId()
    if (id === undefined) return
    const seq = (requestSeq += 1)
    loading.value = true
    error.value = null
    try {
      const found = unavailable.value ? [] : await listTrackerIssues(id, provider.value, search.value)
      if (seq !== requestSeq) return
      entries.value = found
      selected.value = new Set()
    } catch (failure) {
      if (seq === requestSeq) error.value = messageOf(failure)
    } finally {
      if (seq === requestSeq) loading.value = false
    }
  }

  async function open(): Promise<void> {
    const id = projectId()
    if (id === undefined) return
    report.value = null
    search.value = ''
    entries.value = []
    try {
      status.value = await getProjectCardSettings(id)
    } catch (failure) {
      error.value = messageOf(failure)
      return
    }
    await refresh()
  }

  async function chooseProvider(next: IssueProvider): Promise<void> {
    provider.value = next
    await refresh()
  }

  function toggle(issue: TrackerIssueEntry): void {
    const key = issueSelectionKey(issue)
    const next = new Set(selected.value)
    if (!next.delete(key)) next.add(key)
    selected.value = next
  }

  function toggleAll(): void {
    const everyone = selectedIssues.value.length === importable.value.length
    selected.value = new Set(everyone ? [] : importable.value.map(issueSelectionKey))
  }

  async function importSelected(): Promise<void> {
    const id = projectId()
    if (id === undefined || selectedIssues.value.length === 0 || importing.value) return
    importing.value = true
    error.value = null
    try {
      report.value = await importTrackerIssues(id, selectedIssues.value)
      await onImported(id)
      await refresh()
    } catch (failure) {
      error.value = messageOf(failure)
    } finally {
      importing.value = false
    }
  }

  return {
    provider,
    search,
    entries,
    selected,
    status,
    loading,
    importing,
    error,
    report,
    importable,
    selectedIssues,
    unavailable,
    open,
    refresh,
    chooseProvider,
    toggle,
    toggleAll,
    importSelected,
  }
}
