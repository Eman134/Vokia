<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { FileDiff, GitBranch, MessageSquarePlus, RefreshCw } from 'lucide-vue-next'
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
  fetchWorkspaceGitStatus,
  readWorkspaceFile,
  type WorkspaceDiffLine,
  type WorkspaceGitEntry,
  type WorkspaceGitFileStatus,
} from '../workspaceTree/workspaceTreeApi'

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
const entries = ref<WorkspaceGitEntry[]>([])
const selectedPath = ref<string | null>(null)
const diffLines = ref<WorkspaceDiffLine[]>([])
const commentLine = ref<WorkspaceDiffLine | null>(null)
const commentText = ref('')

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

async function loadStatus(): Promise<void> {
  const project = projects.selected
  if (!project) return
  loading.value = true
  error.value = null
  try {
    const status = await fetchWorkspaceGitStatus({ projectId: project.id })
    isGitRepo.value = status.isGitRepo
    branch.value = status.branch
    entries.value = status.entries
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

async function selectFile(path: string): Promise<void> {
  const project = projects.selected
  if (!project) return
  selectedPath.value = path
  commentLine.value = null
  commentText.value = ''
  fileError.value = null
  fileLoading.value = true
  try {
    const file = await readWorkspaceFile({ projectId: project.id, relativePath: path })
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
  const payload = `[${t('diffPage.reviewPrefix')} · ${loc}]\n${note}`
  commentLine.value = null
  commentText.value = ''
  navigation.goTo('conversas')
  await requests.send(payload, null, { projectId: project.id })
}

onMounted(() => {
  void loadStatus()
})

watch(
  () => projects.selected?.id,
  () => {
    void loadStatus()
  },
)
</script>

<template>
  <div :class="`flex min-w-0 flex-1 flex-col overflow-hidden ${PAGE_INSET_CLASSES}`">
    <UiPageHeader :title="PAGE_LABELS.diff">
      <template #actions>
        <span
          v-if="isGitRepo && branch"
          class="inline-flex items-center gap-1.5 rounded-sm border border-line bg-surface px-2.5 py-1 font-mono text-small text-muted"
        >
          <UiIcon :icon="GitBranch" :size="14" />
          {{ branch }}
        </span>
        <UiButton variant="quiet" size="sm" :disabled="loading" @click="loadStatus">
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

    <div v-else-if="!loading && entries.length === 0" class="flex flex-1 items-center justify-center">
      <UiEmpty :title="t('diffPage.cleanTree')" />
    </div>

    <div v-else class="grid min-h-0 flex-1 grid-cols-1 gap-4 lg:grid-cols-[260px_minmax(0,1fr)]">
      <aside class="flex min-h-0 flex-col overflow-hidden rounded-md border border-line bg-surface">
        <div class="flex items-center justify-between border-b border-line px-3 py-2">
          <span class="text-caption font-medium text-muted">
            {{ t('diffPage.changedFiles', { count: entries.length }) }}
          </span>
        </div>
        <div class="flex-1 overflow-y-auto p-1.5">
          <button
            v-for="entry in entries"
            :key="entry.path"
            type="button"
            :class="[
              'flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 text-left text-small transition-colors',
              INK_FOCUS_CLASSES,
              entry.path === selectedPath ? 'bg-accent-soft text-ink font-medium' : 'text-muted hover:bg-hover hover:text-ink',
            ]"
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
