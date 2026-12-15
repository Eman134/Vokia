<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { ArrowDown, ArrowUp, FileDiff, GitBranch, GitCommitHorizontal, History, MessageSquarePlus, RefreshCw, RotateCcw } from 'lucide-vue-next'
import CommitTreePanel from './CommitTreePanel.vue'
import { useProjects } from '../projects/useProjects'
import { useRequests } from '../team/useRequests'
import { useNavigation } from '../../shell/useNavigation'
import { PAGE_LABELS } from '../../shell/railNav'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiButton from '../../ui/UiButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiIcon from '../../ui/UiIcon.vue'
import UiPageHeader from '../../ui/UiPageHeader.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import {
  checkoutGitBranch,
  commitGitFiles,
  fetchGitCommitFilesDiff,
  fetchGitCommitHistory,
  fetchGitRepoSummary,
  fetchWorkspaceGitStatus,
  readWorkspaceFile,
  syncGitAction,
  undoLastGitCommit,
  type GitCommitNode,
  type GitRepoSummary,
  type WorkspaceDiffLine,
  type WorkspaceGitEntry,
  type WorkspaceGitFileStatus,
} from '../workspaceTree/workspaceTreeApi'
import {
  fetchCardWorkspaceOptions,
  type CardWorkspaceOptions,
} from '../backlog/cardWorkspaceApi'

const { t } = useI18n()
const projects = useProjects()
const requests = useRequests()
const navigation = useNavigation()

const loading = ref(false)
const fileLoading = ref(false)
const error = ref<string | null>(null)
const fileError = ref<string | null>(null)
const isGitRepo = ref(true)
const branch = ref<string | null>(null)
const workspaceOptions = ref<CardWorkspaceOptions | null>(null)
const selectedRootPath = ref<string | null>(null)
const selectedBaseRef = ref<string>('')
const selectedTargetRef = ref<string>('')
const entries = ref<WorkspaceGitEntry[]>([])
const selectedPath = ref<string | null>(null)
const diffLines = ref<WorkspaceDiffLine[]>([])
const commentLine = ref<WorkspaceDiffLine | null>(null)
const commentText = ref('')

type DiffSidebarTab = 'changes' | 'history'
const sidebarTab = ref<DiffSidebarTab>('changes')
const repoSummary = ref<GitRepoSummary | null>(null)
const selectedForCommit = ref<Set<string>>(new Set())
const commitSummary = ref('')
const commitDescription = ref('')
const committing = ref(false)
const syncing = ref(false)
const syncNotice = ref<string | null>(null)
const historyCommits = ref<GitCommitNode[]>([])
const historyLoading = ref(false)
const selectedCommitSha = ref<string | null>(null)
const commitFiles = ref<WorkspaceGitEntry[]>([])
const selectedCommitFile = ref<string | null>(null)

const allSelectedForCommit = computed(
  () => entries.value.length > 0 && entries.value.every((entry) => selectedForCommit.value.has(entry.path)),
)

function toggleSelectAllCommit(): void {
  if (allSelectedForCommit.value) {
    selectedForCommit.value = new Set()
  } else {
    selectedForCommit.value = new Set(entries.value.map((entry) => entry.path))
  }
}

function toggleFileCommit(path: string): void {
  const next = new Set(selectedForCommit.value)
  if (next.has(path)) next.delete(path)
  else next.add(path)
  selectedForCommit.value = next
}

const STATUS_BADGE: Record<WorkspaceGitFileStatus, { code: string; cls: string }> = {
  modified: { code: 'M', cls: 'bg-warn-soft text-warn-text' },
  added: { code: 'A', cls: 'bg-ok-soft text-ok' },
  deleted: { code: 'D', cls: 'bg-danger/15 text-danger' },
  renamed: { code: 'R', cls: 'bg-accent-soft text-accent' },
  untracked: { code: 'U', cls: 'bg-surface-2 text-muted' },
}

const LINE_CLASSES: Record<WorkspaceDiffLine['kind'], string> = {
  add: 'bg-ok-soft/75 text-ink',
  del: 'bg-danger/12 text-ink',
  hunk: 'bg-accent-soft/60 text-accent font-medium',
  ctx: 'text-muted',
}

const selectedEntry = computed(() => entries.value.find((entry) => entry.path === selectedPath.value) ?? null)

const selectedWorktree = computed(
  () => workspaceOptions.value?.worktrees.find((wt) => wt.path === selectedRootPath.value) ?? null,
)

const activeRootPath = computed(() => selectedRootPath.value || null)
const activeBaseRef = computed(() => selectedBaseRef.value.trim() || null)
const activeTargetRef = computed(() => selectedTargetRef.value.trim() || null)

async function loadWorkspaceOptions(): Promise<void> {
  const project = projects.selected
  if (!project) {
    workspaceOptions.value = null
    return
  }
  try {
    workspaceOptions.value = await fetchCardWorkspaceOptions(project.id)
    if (
      selectedRootPath.value &&
      !workspaceOptions.value.worktrees.some((wt) => wt.path === selectedRootPath.value)
    ) {
      selectedRootPath.value = null
    }
  } catch {
    workspaceOptions.value = null
  }
}

async function loadStatus(): Promise<void> {
  const project = projects.selected
  if (!project) return
  loading.value = true
  error.value = null
  try {
    const status = await fetchWorkspaceGitStatus({
      projectId: project.id,
      rootPath: activeRootPath.value,
      baseRef: activeBaseRef.value,
      targetRef: activeTargetRef.value,
    })
    isGitRepo.value = status.isGitRepo
    branch.value = status.branch
    entries.value = status.entries
    selectedForCommit.value = new Set(status.entries.map((entry) => entry.path))
    if (status.entries.length === 0) {
      selectedPath.value = null
      diffLines.value = []
      return
    }
    const stillExists = status.entries.some((entry) => entry.path === selectedPath.value)
    const nextPath = stillExists ? selectedPath.value! : status.entries[0].path
    await selectFile(nextPath)
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause)
  } finally {
    loading.value = false
  }
}

async function loadRepoSummary(): Promise<void> {
  const project = projects.selected
  if (!project) {
    repoSummary.value = null
    return
  }
  try {
    repoSummary.value = await fetchGitRepoSummary({
      projectId: project.id,
      rootPath: activeRootPath.value,
    })
  } catch {
    repoSummary.value = null
  }
}

async function loadHistory(): Promise<void> {
  const project = projects.selected
  if (!project) {
    historyCommits.value = []
    return
  }
  historyLoading.value = true
  try {
    historyCommits.value = await fetchGitCommitHistory({
      projectId: project.id,
      rootPath: activeRootPath.value,
      limit: 60,
    })
    if (historyCommits.value.length > 0 && !selectedCommitSha.value) {
      await selectCommit(historyCommits.value[0].sha)
    }
  } catch {
    historyCommits.value = []
  } finally {
    historyLoading.value = false
  }
}

async function selectCommit(sha: string, filePath?: string): Promise<void> {
  const project = projects.selected
  if (!project) return
  selectedCommitSha.value = sha
  fileLoading.value = true
  fileError.value = null
  try {
    const result = await fetchGitCommitFilesDiff({
      projectId: project.id,
      rootPath: activeRootPath.value,
      sha,
      relativePath: filePath ?? null,
    })
    commitFiles.value = result.files
    selectedCommitFile.value = filePath ?? result.files[0]?.path ?? null
    diffLines.value = result.diffLines
  } catch (cause) {
    fileError.value = cause instanceof Error ? cause.message : String(cause)
    diffLines.value = []
  } finally {
    fileLoading.value = false
  }
}

async function submitCommit(): Promise<void> {
  const project = projects.selected
  const paths = [...selectedForCommit.value]
  if (!project || !commitSummary.value.trim() || paths.length === 0 || committing.value) return
  committing.value = true
  error.value = null
  try {
    await commitGitFiles({
      projectId: project.id,
      rootPath: activeRootPath.value,
      paths,
      summary: commitSummary.value.trim(),
      description: commitDescription.value.trim() || null,
    })
    commitSummary.value = ''
    commitDescription.value = ''
    await refreshAll()
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause)
  } finally {
    committing.value = false
  }
}

async function undoLastCommit(): Promise<void> {
  const project = projects.selected
  if (!project || committing.value) return
  committing.value = true
  error.value = null
  try {
    await undoLastGitCommit({
      projectId: project.id,
      rootPath: activeRootPath.value,
    })
    await refreshAll()
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause)
  } finally {
    committing.value = false
  }
}

async function runSync(action: 'fetch' | 'pull' | 'push'): Promise<void> {
  const project = projects.selected
  if (!project || syncing.value) return
  syncing.value = true
  syncNotice.value = null
  error.value = null
  try {
    const out = await syncGitAction({
      projectId: project.id,
      rootPath: activeRootPath.value,
      action,
    })
    syncNotice.value = out || action.toUpperCase()
    await refreshAll()
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause)
  } finally {
    syncing.value = false
  }
}

async function switchBranch(nextBranch: string): Promise<void> {
  const project = projects.selected
  if (!project || !nextBranch) return
  error.value = null
  try {
    await checkoutGitBranch({
      projectId: project.id,
      rootPath: activeRootPath.value,
      branch: nextBranch,
    })
    await refreshAll()
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause)
  }
}

async function refreshAll(): Promise<void> {
  await loadWorkspaceOptions()
  await Promise.all([loadStatus(), loadRepoSummary(), loadHistory()])
}

async function selectFile(path: string): Promise<void> {
  const project = projects.selected
  if (!project) return
  selectedPath.value = path
  commentLine.value = null
  commentText.value = ''
  fileError.value = null
  fileLoading.value = true
  try {
    const file = await readWorkspaceFile({
      projectId: project.id,
      rootPath: activeRootPath.value,
      relativePath: path,
      baseRef: activeBaseRef.value,
      targetRef: activeTargetRef.value,
    })
    if (file.diffLines.length > 0) {
      diffLines.value = file.diffLines
    } else if (file.gitStatus === 'untracked' && file.content) {
      diffLines.value = file.content.split('\n').slice(0, 300).map((text, idx) => ({
        kind: 'add',
        text,
        oldLine: null,
        newLine: idx + 1,
      }))
    } else {
      diffLines.value = []
    }
  } catch (cause) {
    fileError.value = cause instanceof Error ? cause.message : String(cause)
    diffLines.value = []
  } finally {
    fileLoading.value = false
  }
}

function startComment(line: WorkspaceDiffLine): void {
  if (line.kind === 'hunk') return
  commentLine.value = line
  commentText.value = ''
}

async function sendReviewToChat(): Promise<void> {
  const project = projects.selected
  const file = selectedPath.value
  const note = commentText.value.trim()
  if (!project || !file || !note) return
  const lineNumber = commentLine.value?.newLine ?? commentLine.value?.oldLine
  const loc = lineNumber ? `${file}:${lineNumber}` : file
  const scopeParts = [
    selectedWorktree.value?.branch ?? branch.value,
    activeBaseRef.value ? `base:${activeBaseRef.value}` : null,
    activeTargetRef.value ? `target:${activeTargetRef.value}` : null,
  ].filter(Boolean)
  const scopeSuffix = scopeParts.length > 0 ? ` (${scopeParts.join(' · ')})` : ''
  const payload = `[${t('diffPage.reviewPrefix')} · ${loc}${scopeSuffix}]\n${note}`
  const itemId = selectedWorktree.value?.itemId ?? null
  commentLine.value = null
  commentText.value = ''
  navigation.goTo('conversas')
  await requests.send(payload, null, { projectId: project.id, itemId: itemId ?? undefined })
}

function applyPendingDiffTarget(): void {
  const pending = navigation.takePendingDiffTarget()
  if (!pending) return
  if (pending.rootPath !== undefined) selectedRootPath.value = pending.rootPath ?? null
  if (pending.baseRef !== undefined) selectedBaseRef.value = pending.baseRef ?? ''
  if (pending.targetRef !== undefined) selectedTargetRef.value = pending.targetRef ?? ''
}

onMounted(() => {
  applyPendingDiffTarget()
  void refreshAll()
})

watch(
  () => projects.selected?.id,
  () => {
    selectedRootPath.value = null
    selectedBaseRef.value = ''
    selectedTargetRef.value = ''
    applyPendingDiffTarget()
    void refreshAll()
  },
)

watch([selectedRootPath, selectedBaseRef, selectedTargetRef], () => {
  void loadStatus()
  void loadRepoSummary()
  if (sidebarTab.value === 'history') {
    selectedCommitSha.value = null
    void loadHistory()
  }
})

watch(sidebarTab, (tab) => {
  if (tab === 'history') {
    void loadHistory()
  } else {
    void loadStatus()
  }
})
</script>

<template>
  <div :class="`flex min-w-0 flex-1 flex-col overflow-hidden ${PAGE_INSET_CLASSES}`">
    <UiPageHeader :title="PAGE_LABELS.diff">
      <template #actions>
        <div v-if="projects.selected && isGitRepo" class="flex flex-wrap items-center gap-2">
          <label
            v-if="workspaceOptions && workspaceOptions.worktrees.length > 0"
            class="inline-flex items-center gap-1.5 rounded-sm border border-line bg-surface px-2 py-1 text-small text-muted"
          >
            <span class="text-tiny text-faint">{{ t('diffPage.workspaceLabel') }}</span>
            <select
              v-model="selectedRootPath"
              data-testid="diff-worktree-select"
              class="max-w-48 bg-transparent font-mono text-small text-ink outline-none"
            >
              <option :value="null">
                {{
                  workspaceOptions.currentBranch
                    ? t('diffPage.mainWorkspace', { branch: workspaceOptions.currentBranch })
                    : t('diffPage.mainWorkspaceNoBranch')
                }}
              </option>
              <option
                v-for="wt in workspaceOptions.worktrees.filter((item) => !item.isMain)"
                :key="wt.path"
                :value="wt.path"
              >
                {{ wt.branch || wt.path }}{{ wt.itemId ? ` · #${wt.itemId}` : '' }}{{ wt.dirty ? ` (${t('diffPage.worktreeDirty')})` : '' }}
              </option>
            </select>
          </label>

          <label
            v-if="workspaceOptions && workspaceOptions.branches.length > 0"
            class="inline-flex items-center gap-1.5 rounded-sm border border-line bg-surface px-2 py-1 text-small text-muted"
          >
            <span class="text-tiny text-faint">{{ t('diffPage.baseRefLabel') }}</span>
            <select
              v-model="selectedBaseRef"
              data-testid="diff-base-select"
              class="max-w-44 bg-transparent font-mono text-small text-ink outline-none"
            >
              <option value="">{{ t('diffPage.workingTreeBase') }}</option>
              <option v-for="b in workspaceOptions.branches" :key="b.name" :value="b.name">
                {{ b.name }}
              </option>
            </select>
          </label>

          <label
            v-if="workspaceOptions && workspaceOptions.branches.length > 0"
            class="inline-flex items-center gap-1.5 rounded-sm border border-line bg-surface px-2 py-1 text-small text-muted"
          >
            <span class="text-tiny text-faint">{{ t('diffPage.targetRefLabel') }}</span>
            <select
              v-model="selectedTargetRef"
              data-testid="diff-target-select"
              class="max-w-44 bg-transparent font-mono text-small text-ink outline-none"
            >
              <option value="">{{ t('diffPage.workingTreeTarget') }}</option>
              <option v-for="b in workspaceOptions.branches" :key="b.name" :value="b.name">
                {{ b.name }}
              </option>
            </select>
          </label>
        </div>

        <span
          v-if="isGitRepo && branch"
          class="inline-flex items-center gap-1.5 rounded-sm border border-line bg-surface px-2.5 py-1 font-mono text-small text-muted"
        >
          <UiIcon :icon="GitBranch" :size="14" />
          <select
            v-if="workspaceOptions && workspaceOptions.branches.length > 0"
            :value="branch"
            data-testid="diff-checkout-branch"
            class="max-w-40 bg-transparent font-mono text-small text-ink outline-none"
            @change="switchBranch(($event.target as HTMLSelectElement).value)"
          >
            <option v-for="b in workspaceOptions.branches.filter((item) => !item.name.startsWith('origin/'))" :key="b.name" :value="b.name">
              {{ b.name }}
            </option>
          </select>
          <span v-else>{{ branch }}</span>
        </span>

        <div v-if="isGitRepo && repoSummary?.remote" class="inline-flex items-center gap-1">
          <UiButton variant="quiet" size="sm" :disabled="syncing" @click="runSync('fetch')">
            {{ t('diffPage.fetchOrigin') }}
          </UiButton>
          <UiButton
            v-if="repoSummary.behind > 0"
            variant="quiet"
            size="sm"
            :disabled="syncing"
            @click="runSync('pull')"
          >
            <UiIcon :icon="ArrowDown" :size="13" />
            {{ t('diffPage.pullOrigin') }} {{ repoSummary.behind }}
          </UiButton>
          <UiButton
            variant="quiet"
            size="sm"
            :disabled="syncing"
            @click="runSync('push')"
          >
            <UiIcon :icon="ArrowUp" :size="13" />
            {{ t('diffPage.pushOrigin') }}
            <span v-if="repoSummary.ahead > 0" class="rounded-full bg-accent-soft px-1.5 text-tiny text-accent tabular-nums">
              {{ repoSummary.ahead }}
            </span>
          </UiButton>
        </div>

        <UiButton variant="quiet" size="sm" :disabled="loading" @click="refreshAll">
          <UiIcon :icon="RefreshCw" :size="14" :class="loading && 'animate-spin'" />
          {{ t('diffPage.refresh') }}
        </UiButton>
      </template>
    </UiPageHeader>

    <div v-if="!projects.selected" class="flex flex-1 items-center justify-center">
      <UiEmpty :title="t('diffPage.noProject')" />
    </div>

    <div v-else-if="error" role="alert" class="rounded-md border border-danger/40 bg-danger/10 p-4 text-body text-danger">
      {{ error }}
    </div>

    <div v-else-if="!isGitRepo" class="flex flex-1 items-center justify-center">
      <UiEmpty :title="t('diffPage.notGitRepo')" />
    </div>

    <div v-else class="grid min-h-0 flex-1 grid-cols-1 gap-4 lg:grid-cols-[310px_minmax(0,1fr)]">
      <aside class="flex min-h-0 flex-col overflow-hidden rounded-md border border-line bg-surface">
        <div class="grid grid-cols-2 border-b border-line bg-surface-2/60 p-1">
          <button
            type="button"
            :class="[
              'flex cursor-pointer items-center justify-center gap-1.5 rounded-sm px-2 py-1 text-caption font-medium transition-colors',
              sidebarTab === 'changes' ? 'bg-surface text-ink shadow-xs' : 'text-muted hover:text-ink',
            ]"
            data-testid="diff-tab-changes"
            @click="sidebarTab = 'changes'"
          >
            <UiIcon :icon="GitCommitHorizontal" :size="13" />
            <span>{{ t('diffPage.changesTab') }}</span>
            <span v-if="entries.length > 0" class="rounded-full bg-surface-2 px-1.5 text-tiny tabular-nums">
              {{ entries.length }}
            </span>
          </button>
          <button
            type="button"
            :class="[
              'flex cursor-pointer items-center justify-center gap-1.5 rounded-sm px-2 py-1 text-caption font-medium transition-colors',
              sidebarTab === 'history' ? 'bg-surface text-ink shadow-xs' : 'text-muted hover:text-ink',
            ]"
            data-testid="diff-tab-history"
            @click="sidebarTab = 'history'"
          >
            <UiIcon :icon="History" :size="13" />
            <span>{{ t('diffPage.historyTab') }}</span>
          </button>
        </div>

        <template v-if="sidebarTab === 'changes'">
          <div class="flex items-center justify-between border-b border-line px-3 py-2">
            <label class="flex cursor-pointer items-center gap-2 text-caption font-medium text-muted">
              <input
                type="checkbox"
                :checked="allSelectedForCommit"
                class="accent-accent"
                @change="toggleSelectAllCommit"
              />
              <span>{{ t('diffPage.changedFiles', { count: entries.length }) }}</span>
            </label>
          </div>
          <div class="flex-1 overflow-y-auto p-1.5">
            <div v-if="!loading && entries.length === 0" class="p-4 text-center text-small text-muted">
              {{ t('diffPage.cleanTree') }}
            </div>
            <div
              v-for="entry in entries"
              :key="entry.path"
              :class="[
                'flex w-full items-center gap-1.5 rounded-sm px-2 py-1 text-left text-small transition-colors',
                entry.path === selectedPath ? 'bg-accent-soft text-ink font-medium' : 'text-muted hover:bg-hover hover:text-ink',
              ]"
            >
              <input
                type="checkbox"
                :checked="selectedForCommit.has(entry.path)"
                class="shrink-0 accent-accent"
                @change="toggleFileCommit(entry.path)"
              />
              <button
                type="button"
                :class="['flex min-w-0 flex-1 cursor-pointer items-center gap-2 py-0.5 text-left', INK_FOCUS_CLASSES]"
                @click="selectFile(entry.path)"
              >
                <span
                  class="grid size-5 shrink-0 place-items-center rounded-sm font-mono text-tiny font-semibold"
                  :class="STATUS_BADGE[entry.status].cls"
                >
                  {{ STATUS_BADGE[entry.status].code }}
                </span>
                <span class="min-w-0 flex-1 truncate font-mono text-small">{{ entry.path }}</span>
              </button>
            </div>
          </div>

          <div class="flex flex-col gap-2 border-t border-line bg-surface-2/50 p-2.5" data-testid="diff-commit-box">
            <input
              v-model="commitSummary"
              type="text"
              class="rounded-sm border border-line bg-surface px-2.5 py-1.5 text-small text-ink outline-none focus:border-accent"
              :placeholder="t('diffPage.commitSummaryPlaceholder')"
              @keydown.ctrl.enter.prevent="submitCommit"
            />
            <textarea
              v-model="commitDescription"
              rows="2"
              class="resize-none rounded-sm border border-line bg-surface px-2.5 py-1.5 text-small text-ink outline-none focus:border-accent"
              :placeholder="t('diffPage.commitDescriptionPlaceholder')"
            />
            <UiButton
              variant="primary"
              size="sm"
              :disabled="committing || !commitSummary.trim() || selectedForCommit.size === 0"
              @click="submitCommit"
            >
              {{
                committing
                  ? t('diffPage.committing')
                  : t('diffPage.commitToBranch', { count: selectedForCommit.size, branch: branch || 'HEAD' })
              }}
            </UiButton>
            <div
              v-if="repoSummary?.lastCommit"
              class="flex items-center justify-between gap-2 border-t border-line/60 pt-2 text-tiny text-muted"
            >
              <span class="min-w-0 truncate" :title="repoSummary.lastCommit.summary">
                {{ repoSummary.lastCommit.summary }}
              </span>
              <UiButton variant="quiet" size="sm" :disabled="committing" @click="undoLastCommit">
                <UiIcon :icon="RotateCcw" :size="12" />
                {{ t('diffPage.undoCommit') }}
              </UiButton>
            </div>
          </div>
        </template>

        <template v-else>
          <CommitTreePanel
            :commits="historyCommits"
            :selected-sha="selectedCommitSha"
            :loading="historyLoading"
            @select="(sha) => selectCommit(sha)"
          />
          <div
            v-if="commitFiles.length > 0"
            class="flex max-h-40 flex-col border-t border-line bg-surface-2/40"
          >
            <div class="border-b border-line px-3 py-1.5 text-tiny font-medium text-muted">
              {{ t('diffPage.commitFilesHeading', { count: commitFiles.length }) }}
            </div>
            <div class="overflow-y-auto p-1">
              <button
                v-for="cf in commitFiles"
                :key="cf.path"
                type="button"
                :class="[
                  'flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1 text-left text-tiny',
                  cf.path === selectedCommitFile ? 'bg-accent-soft text-ink font-medium' : 'text-muted hover:bg-hover hover:text-ink',
                ]"
                @click="selectedCommitSha && selectCommit(selectedCommitSha, cf.path)"
              >
                <span class="font-mono font-semibold">{{ STATUS_BADGE[cf.status].code }}</span>
                <span class="min-w-0 flex-1 truncate font-mono">{{ cf.path }}</span>
              </button>
            </div>
          </div>
        </template>
      </aside>

      <section class="flex min-h-0 flex-col overflow-hidden rounded-md border border-line bg-surface">
        <div class="flex items-center justify-between gap-2 border-b border-line px-3 py-2">
          <div class="flex min-w-0 items-center gap-2">
            <UiIcon :icon="FileDiff" :size="15" class="shrink-0 text-muted" />
            <span class="truncate font-mono text-caption text-ink">{{ selectedEntry?.path ?? '' }}</span>
          </div>
          <span v-if="selectedEntry" class="text-tiny text-faint">{{ t('diffPage.clickLineHint') }}</span>
        </div>

        <div v-if="fileLoading" class="p-4 text-small text-muted">
          {{ t('diffPage.loadingDiff') }}
        </div>

        <div v-else-if="fileError" role="alert" class="m-4 rounded-md border border-danger/40 bg-danger/10 p-3 text-small text-danger">
          {{ fileError }}
        </div>

        <div v-else-if="diffLines.length === 0" class="flex flex-1 items-center justify-center p-4">
          <UiEmpty :title="t('diffPage.noTextDiff')" />
        </div>

        <div v-else class="min-h-0 flex-1 overflow-auto font-mono text-small">
          <div
            v-for="(line, idx) in diffLines"
            :key="idx"
            :class="[
              'group flex items-stretch border-b border-line/30 leading-6',
              LINE_CLASSES[line.kind],
              line.kind !== 'hunk' && 'cursor-pointer hover:brightness-95',
            ]"
            @click="startComment(line)"
          >
            <span class="w-11 shrink-0 select-none border-r border-line/40 px-2 text-right text-tiny text-faint tabular-nums">
              {{ line.oldLine ?? '' }}
            </span>
            <span class="w-11 shrink-0 select-none border-r border-line/40 px-2 text-right text-tiny text-faint tabular-nums">
              {{ line.newLine ?? '' }}
            </span>
            <span class="w-5 shrink-0 select-none text-center">
              {{ line.kind === 'add' ? '+' : line.kind === 'del' ? '−' : ' ' }}
            </span>
            <span class="min-w-0 flex-1 whitespace-pre px-2">{{ line.text }}</span>
            <span
              v-if="line.kind !== 'hunk'"
              class="mr-2 hidden shrink-0 items-center text-accent group-hover:flex"
              :title="t('diffPage.commentLine')"
            >
              <UiIcon :icon="MessageSquarePlus" :size="13" />
            </span>
          </div>
        </div>

        <div v-if="commentLine" class="flex flex-col gap-2 border-t border-line bg-surface-2 p-3">
          <div class="flex items-center justify-between text-caption text-muted">
            <span>
              {{ t('diffPage.commentingAt', { line: commentLine.newLine ?? commentLine.oldLine ?? '?' }) }}
            </span>
            <button type="button" class="cursor-pointer text-tiny text-faint hover:text-ink" @click="commentLine = null">
              {{ t('diffPage.cancel') }}
            </button>
          </div>
          <div class="flex gap-2">
            <input
              v-model="commentText"
              type="text"
              class="min-w-0 flex-1 rounded-sm border border-line bg-surface px-2.5 py-1.5 text-control text-ink outline-none focus:border-accent"
              :placeholder="t('diffPage.commentPlaceholder')"
              @keydown.enter="sendReviewToChat"
            />
            <UiButton variant="primary" size="sm" :disabled="!commentText.trim()" @click="sendReviewToChat">
              {{ t('diffPage.sendToAgent') }}
            </UiButton>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>
