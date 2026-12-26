<script setup lang="ts">
import { computed, nextTick, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import { useProjects } from '../projects/useProjects'
import { TASKS_COPY } from './tasksPageCopy'
import { trapFocus } from './dialogFocus'
import { useBacklog } from './useBacklog'
import RequestSourcePicker from './RequestSourcePicker.vue'
import RequestWorkspaceFields from './RequestWorkspaceFields.vue'
import { getProjectCardSettings } from './issueSyncApi'
import {
  fetchCardWorkspaceOptions,
  getCachedCardWorkspaceOptions,
  type CardWorkspaceOptions,
  type GithubItem,
  type GithubItemKind,
} from './cardWorkspaceApi'
import {
  emptyWorkspaceForm,
  githubItemLink,
  toWorkspaceInput,
  workspaceFormError,
  type WorkspaceForm,
} from './cardWorkspaceForm'

import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
const OVERLAY_CLASSES = 'fixed inset-0 z-50 flex items-center justify-center bg-overlay p-4'
const FRAME_CLASSES = 'relative border border-line w-140 max-w-full rounded-md bg-surface shadow-paper'
// O backdrop tem p-4 (2rem no total): o diálogo rola por dentro em vez de passar da janela.
const DIALOG_CLASSES = 'flex max-h-[calc(100dvh-2rem)] flex-col gap-3 overflow-y-auto p-5'
const TITLE_FIELD_SELECTOR = 'input'
const DESCRIPTION_ROWS = 4
const LABEL_CLASSES = 'text-label font-medium text-muted'
const PICKED_CLASSES = 'flex items-center gap-2 rounded-md border border-line bg-surface-2/60 px-2.5 py-1.5 text-caption text-ink'
type SourceKind = 'blank' | GithubItemKind
const CONTROL_CLASSES =
  `w-full min-w-0 rounded-md border border-line bg-surface px-3 text-control text-ink placeholder:text-faint ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const navigation = useNavigation()
const backlog = useBacklog()
const projects = useProjects()
const openThreadAfter = ref(false)
const titleId = useId()
const fieldTitleId = useId()
const descriptionId = useId()
const dialog = ref<HTMLElement>()
let previousFocus: HTMLElement | null = null

const workspaceOptions = ref<CardWorkspaceOptions | null>(null)
const loadingOptions = ref(false)
const optionsError = ref<string | null>(null)
const sourceKind = ref<SourceKind>('blank')
const picked = ref<GithubItem | null>(null)
const workspace = ref<WorkspaceForm>(emptyWorkspaceForm(null))
let optionsSeq = 0

const draft = computed(() => backlog.requestDraft)
const isOpen = computed(() => draft.value !== null)
const isGit = computed(() => workspaceOptions.value?.isGitRepo ?? false)
const githubReady = computed(() => Boolean(workspaceOptions.value?.githubRepo) && (workspaceOptions.value?.ghInstalled ?? false))
const pullRequest = computed(() => (picked.value?.kind === 'pr' ? picked.value : null))
const workspaceError = computed(() => (isGit.value ? workspaceFormError(workspace.value, pullRequest.value) : null))
const canSubmit = computed(
  () => !backlog.creating && (draft.value?.title.trim() ?? '') !== '' && workspaceError.value === null,
)
const creatingWorktree = computed(() => backlog.creating && workspace.value.mode === 'worktree')
const sourceOptions = computed(() => [
  { value: 'blank' as SourceKind, label: t('backlog.source.blank') },
  { value: 'issue' as SourceKind, label: t('backlog.source.issue') },
  { value: 'pr' as SourceKind, label: t('backlog.source.pr') },
])
const githubHint = computed(() => {
  if (!workspaceOptions.value?.githubRepo) return t('backlog.source.needsGithub')
  return workspaceOptions.value.ghInstalled ? null : t('backlog.source.needsGh')
})

async function loadWorkspaceOptions(projectId: number): Promise<void> {
  const seq = (optionsSeq += 1)
  const cached = getCachedCardWorkspaceOptions(projectId)
  if (cached) {
    workspaceOptions.value = cached
    workspace.value = emptyWorkspaceForm(cached)
    loadingOptions.value = false
  } else {
    loadingOptions.value = true
  }
  optionsError.value = null
  try {
    const [options, settings] = await Promise.all([
      fetchCardWorkspaceOptions(projectId),
      getProjectCardSettings(projectId).catch(() => null),
    ])
    if (seq !== optionsSeq) return
    workspaceOptions.value = options
    if (!cached || settings) {
      workspace.value = { ...emptyWorkspaceForm(options, settings), branch: workspace.value.branch }
    }
  } catch (error) {
    if (seq !== optionsSeq || cached) return
    workspaceOptions.value = null
    optionsError.value = error instanceof Error ? error.message : String(error)
  } finally {
    if (seq === optionsSeq) loadingOptions.value = false
  }
}

function resetSource(): void {
  sourceKind.value = 'blank'
  picked.value = null
}

// Título e descrição só são trocados se ainda forem os da escolha anterior: o que o usuário digitou fica.
function pickItem(item: GithubItem): void {
  const current = draft.value
  if (!current) return
  const previous = picked.value
  if (current.title.trim() === '' || current.title === previous?.title) current.title = item.title
  if (current.description.trim() === '' || current.description === (previous?.body ?? '')) {
    current.description = item.body ?? ''
  }
  const previousLink = previous ? githubItemLink(previous).id : null
  current.links = [...current.links.filter((link) => link.id !== previousLink), githubItemLink(item)]
  const previousBranch = previous?.suggestedBranch ?? ''
  if (workspace.value.branch === '' || workspace.value.branch === previousBranch) {
    workspace.value.branch = item.suggestedBranch
  }
  if (item.kind === 'pr' && workspaceOptions.value?.canBranch) workspace.value.mode = 'worktree'
  picked.value = item
}

function unpick(): void {
  const current = draft.value
  if (current && picked.value) {
    const linkId = githubItemLink(picked.value).id
    current.links = current.links.filter((link) => link.id !== linkId)
  }
  picked.value = null
}

watch(isOpen, async (open) => {
  if (!open) {
    previousFocus?.focus()
    previousFocus = null
    return
  }
  previousFocus ??= document.activeElement instanceof HTMLElement ? document.activeElement : null
  openThreadAfter.value = navigation.conversationOpen
  resetSource()
  workspaceOptions.value = null
  workspace.value = emptyWorkspaceForm(null)
  const projectId = projects.selected?.id
  if (projectId !== undefined) void loadWorkspaceOptions(projectId)
  await nextTick()
  dialog.value?.querySelector<HTMLElement>(TITLE_FIELD_SELECTOR)?.focus()
})

watch(
  () => projects.selected?.id,
  () => backlog.discardRequest(),
)

async function submit(): Promise<void> {
  if (!canSubmit.value) return
  const shouldOpenThread = openThreadAfter.value
  const input = isGit.value ? toWorkspaceInput(workspace.value, workspaceOptions.value, pullRequest.value) : null
  const created = await backlog.submitRequest({
    openThread: shouldOpenThread,
    workspace: input && input.mode !== 'auto' ? input : undefined,
  })
  if (created && shouldOpenThread) {
    navigation.openConversation()
  }
}
</script>

<template>
  <Teleport to="body">
  <div v-if="draft" :class="OVERLAY_CLASSES" @click.self="backlog.cancelRequest()">
    <div :class="FRAME_CLASSES">
      <UiCloseButton class="absolute right-3 top-3 z-10" @press="backlog.cancelRequest()" />
    <section
      ref="dialog"
      data-testid="new-request-dialog"
      role="dialog"
      aria-modal="true"
      :aria-labelledby="titleId"
      tabindex="-1"
      :class="DIALOG_CLASSES"
      @keydown.esc.stop="backlog.cancelRequest()"
      @keydown.tab="trapFocus($event, dialog)"
    >
      <b :id="titleId" class="text-control text-ink">{{ TASKS_COPY.newRequestDialogTitle }}</b>
      <p class="rounded-sm border border-line bg-surface-2/60 px-2.5 py-1.5 text-tiny text-muted">
        {{ t('backlog.newRequestFlowHint') }}
      </p>
      <div v-if="isGit" class="flex flex-col gap-1.5">
        <span :class="LABEL_CLASSES">{{ t('backlog.source.label') }}</span>
        <UiSegmented
          v-model="sourceKind"
          :options="sourceOptions"
          :label="t('backlog.source.label')"
          :disabled="!githubReady"
          wrap
          @update:model-value="unpick"
        />
        <p v-if="githubHint" class="text-tiny text-muted">{{ githubHint }}</p>
        <div v-else-if="picked" :class="PICKED_CLASSES" data-testid="request-source-picked">
          <span class="shrink-0 font-mono text-tiny text-muted">#{{ picked.number }}</span>
          <span class="min-w-0 flex-1 truncate">{{ picked.title }}</span>
          <UiButton variant="quiet" size="sm" @press="unpick">{{ t('backlog.source.change') }}</UiButton>
        </div>
        <RequestSourcePicker
          v-else-if="sourceKind !== 'blank' && projects.selected"
          :project-id="projects.selected.id"
          :kind="sourceKind"
          @pick="pickItem"
        />
      </div>
      <label class="flex flex-col gap-1.5" :for="fieldTitleId">
        <span :class="LABEL_CLASSES">{{ TASKS_COPY.newRequestTitleLabel }}</span>
        <input
          :id="fieldTitleId"
          v-model="draft.title"
          data-testid="new-request-title"
          :placeholder="TASKS_COPY.newRequestTitlePlaceholder"
          :class="[CONTROL_CLASSES, 'h-9']"
          @keydown.enter="submit"
        />
      </label>
      <label class="flex flex-col gap-1.5" :for="descriptionId">
        <span :class="LABEL_CLASSES">{{ TASKS_COPY.newRequestDescriptionLabel }}</span>
        <textarea
          :id="descriptionId"
          v-model="draft.description"
          data-testid="new-request-description"
          :placeholder="TASKS_COPY.newRequestDescriptionPlaceholder"
          :rows="DESCRIPTION_ROWS"
          class="py-2"
          :class="CONTROL_CLASSES"
        />
      </label>
      <p v-if="loadingOptions" class="text-tiny text-muted">{{ t('backlog.workspace.loading') }}</p>
      <RequestWorkspaceFields
        v-else-if="workspaceOptions && isGit"
        v-model="workspace"
        :options="workspaceOptions"
        :pull-request="pullRequest"
        :error="workspaceError"
      />
      <p v-else-if="workspaceOptions" class="text-tiny text-muted">{{ t('backlog.workspace.notGit') }}</p>
      <p v-else-if="optionsError" class="text-tiny text-danger" role="alert">{{ optionsError }}</p>
      <label class="flex cursor-pointer items-center gap-2 text-small text-ink">
        <input
          v-model="openThreadAfter"
          type="checkbox"
          data-testid="new-request-open-thread"
          class="size-3.5 cursor-pointer accent-accent"
        />
        <span>{{ t('backlog.openThreadAfterCreate') }}</span>
      </label>
      <div class="flex justify-end gap-2">
        <UiButton
          data-testid="new-request-cancel"
          variant="quiet"
          size="lg"
          :disabled="backlog.creating"
          @press="backlog.cancelRequest()"
        >
          {{ TASKS_COPY.newRequestCancel }}
        </UiButton>
        <UiButton data-testid="new-request-submit" variant="primary" size="lg" :disabled="!canSubmit" @press="submit">
          {{
            creatingWorktree
              ? t('backlog.workspace.creating')
              : backlog.creating
                ? TASKS_COPY.newRequestCreating
                : TASKS_COPY.newRequestSubmit
          }}
        </UiButton>
      </div>
    </section>
    </div>
  </div>
  </Teleport>
</template>
