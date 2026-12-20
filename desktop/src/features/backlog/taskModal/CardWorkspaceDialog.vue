<script setup lang="ts">
import { computed, nextTick, onMounted, onBeforeUnmount, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../../ui/UiButton.vue'
import UiCloseButton from '../../../ui/UiCloseButton.vue'
import { useProjects } from '../../projects/useProjects'
import { fetchCardWorkspaceOptions, prepareItemWorkspace, type CardWorkspaceOptions } from '../cardWorkspaceApi'
import { emptyWorkspaceForm, toWorkspaceInput, workspaceFormError, type WorkspaceForm } from '../cardWorkspaceForm'
import { getProjectCardSettings } from '../issueSyncApi'
import RequestWorkspaceFields from '../RequestWorkspaceFields.vue'
import { useBacklog } from '../useBacklog'

const props = defineProps<{ itemId: string }>()
const emit = defineEmits<{ close: [] }>()

const { t } = useI18n()
const projects = useProjects()
const backlog = useBacklog()
const dialogRef = ref<HTMLElement | null>(null)
const options = ref<CardWorkspaceOptions | null>(null)
const form = ref<WorkspaceForm>(emptyWorkspaceForm(null))
const loading = ref(true)
const submitting = ref(false)
const error = ref<string | null>(null)
let previousFocus: HTMLElement | null = null

const formError = computed(() => workspaceFormError(form.value, null))
const canSubmit = computed(
  () => !submitting.value && options.value?.isGitRepo === true && options.value.canBranch && formError.value === null,
)

function messageOf(failure: unknown): string {
  return failure instanceof Error ? failure.message : String(failure)
}

async function load(): Promise<void> {
  const projectId = projects.selected?.id
  if (projectId === undefined) return
  try {
    const [loaded, settings] = await Promise.all([
      fetchCardWorkspaceOptions(projectId),
      getProjectCardSettings(projectId).catch(() => null),
    ])
    options.value = loaded
    form.value = { ...emptyWorkspaceForm(loaded, settings), mode: 'worktree' }
  } catch (failure) {
    error.value = messageOf(failure)
  } finally {
    loading.value = false
  }
}

async function submit(): Promise<void> {
  const projectId = projects.selected?.id
  if (projectId === undefined || !canSubmit.value) return
  submitting.value = true
  error.value = null
  try {
    await prepareItemWorkspace(projectId, props.itemId, toWorkspaceInput(form.value, options.value, null))
    await backlog.load(projectId)
    emit('close')
  } catch (failure) {
    error.value = messageOf(failure)
  } finally {
    submitting.value = false
  }
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key !== 'Escape') return
  event.stopPropagation()
  emit('close')
}

onMounted(async () => {
  previousFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null
  window.addEventListener('keydown', onKeydown)
  await nextTick()
  dialogRef.value?.focus()
  await load()
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  previousFocus?.focus()
})
</script>

<template>
  <Teleport to="body">
    <div class="fixed inset-0 z-60 flex items-center justify-center bg-overlay p-4" @mousedown.self="emit('close')">
      <div
        ref="dialogRef"
        role="dialog"
        aria-modal="true"
        :aria-label="t('backlog.workspace.prepareTitle')"
        tabindex="-1"
        class="flex max-h-[85vh] w-full max-w-lg flex-col gap-3 overflow-y-auto rounded-md border border-line bg-surface p-5 shadow-paper outline-none"
        data-testid="card-workspace-dialog"
      >
        <header class="flex items-center justify-between gap-3">
          <h2 class="text-card-title font-semibold text-ink">{{ t('backlog.workspace.prepareTitle') }}</h2>
          <UiCloseButton @press="emit('close')" />
        </header>
        <p v-if="loading" class="text-tiny text-muted">{{ t('backlog.workspace.loading') }}</p>
        <RequestWorkspaceFields v-else-if="options && options.isGitRepo" v-model="form" :options="options" :pull-request="null" :error="formError" />
        <p v-else-if="options" class="text-tiny text-muted">{{ t('backlog.workspace.notGit') }}</p>
        <p v-if="error" class="text-tiny text-danger" role="alert">{{ error }}</p>
        <footer class="flex justify-end">
          <UiButton variant="primary" size="lg" :disabled="!canSubmit" data-testid="card-workspace-submit" @press="submit">
            {{ submitting ? t('backlog.workspace.preparing') : t('backlog.workspace.prepareConfirm') }}
          </UiButton>
        </footer>
      </div>
    </div>
  </Teleport>
</template>
