<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiField from '../../ui/UiField.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import type { WorkspaceMode } from '../backlog/backlogTypes'
import LinearKeyField from '../backlog/LinearKeyField.vue'
import {
  getProjectCardSettings,
  setProjectCardSettings,
  type ProjectCardSettingsView,
} from '../backlog/issueSyncApi'

const props = defineProps<{ projectId: number }>()

const HINT_CLASSES = 'text-small text-muted'

const { t } = useI18n()
const view = ref<ProjectCardSettingsView | null>(null)
const mode = ref<WorkspaceMode>('auto')
const baseRef = ref('')
const closeIssues = ref(false)
const linearTeam = ref('')
const saving = ref(false)
const saved = ref(false)
const error = ref<string | null>(null)

const modeOptions = computed(() => [
  { value: 'auto' as WorkspaceMode, label: t('projects.cardSettings.modeAuto') },
  { value: 'worktree' as WorkspaceMode, label: t('projects.cardSettings.modeWorktree') },
  { value: 'local' as WorkspaceMode, label: t('projects.cardSettings.modeLocal') },
])

function fill(source: ProjectCardSettingsView): void {
  view.value = source
  mode.value = source.defaultWorkspaceMode ?? 'auto'
  baseRef.value = source.defaultBaseRef ?? ''
  closeIssues.value = source.closeIssuesOnDone
  linearTeam.value = source.linearTeamKey ?? ''
}

function messageOf(failure: unknown): string {
  return failure instanceof Error ? failure.message : String(failure)
}

async function save(): Promise<void> {
  saving.value = true
  saved.value = false
  error.value = null
  try {
    const stored = await setProjectCardSettings(props.projectId, {
      defaultWorkspaceMode: mode.value === 'auto' ? null : mode.value,
      defaultBaseRef: baseRef.value.trim() || null,
      closeIssuesOnDone: closeIssues.value,
      linearTeamKey: linearTeam.value.trim() || null,
    })
    if (view.value) fill({ ...view.value, ...stored })
    saved.value = true
  } catch (failure) {
    error.value = messageOf(failure)
  } finally {
    saving.value = false
  }
}

async function reloadView(): Promise<void> {
  try {
    const fresh = await getProjectCardSettings(props.projectId)
    if (view.value) view.value = { ...view.value, linearKeyConfigured: fresh.linearKeyConfigured }
    else fill(fresh)
  } catch (failure) {
    error.value = messageOf(failure)
  }
}

onMounted(async () => {
  try {
    fill(await getProjectCardSettings(props.projectId))
  } catch (failure) {
    error.value = messageOf(failure)
  }
})
</script>

<template>
  <div class="flex flex-col gap-4" data-testid="project-card-settings">
    <p class="text-pretty text-caption text-muted">{{ t('projects.cardSettings.hint') }}</p>

    <div class="flex flex-col gap-1.5">
      <span class="text-label font-medium text-muted">{{ t('projects.cardSettings.modeLabel') }}</span>
      <UiSegmented v-model="mode" :options="modeOptions" :label="t('projects.cardSettings.modeLabel')" wrap />
    </div>

    <UiField
      v-model="baseRef"
      mono
      :label="t('projects.cardSettings.baseLabel')"
      :description="t('projects.cardSettings.baseHint')"
      :placeholder="t('projects.cardSettings.basePlaceholder')"
      data-testid="card-settings-base-ref"
    />

    <label class="flex cursor-pointer items-start gap-2 text-body text-ink">
      <input
        v-model="closeIssues"
        type="checkbox"
        class="mt-1 size-4 cursor-pointer accent-accent"
        data-testid="card-settings-close-issues"
      />
      <span class="flex flex-col">
        <span>{{ t('projects.cardSettings.closeLabel') }}</span>
        <span :class="HINT_CLASSES">{{ t('projects.cardSettings.closeHint') }}</span>
      </span>
    </label>

    <UiField
      v-model="linearTeam"
      mono
      :label="t('projects.cardSettings.linearTeamLabel')"
      :description="t('projects.cardSettings.linearTeamHint')"
      data-testid="card-settings-linear-team"
    />
    <LinearKeyField
      v-if="view"
      :configured="view.linearKeyConfigured"
      :env="view.linearKeyEnv"
      @changed="reloadView"
    />
    <p v-if="view && !view.githubRepo" :class="HINT_CLASSES">{{ t('projects.cardSettings.githubMissing') }}</p>

    <p v-if="error" class="text-tiny text-danger" role="alert">{{ error }}</p>
    <div class="flex items-center gap-3">
      <UiButton variant="primary" size="sm" :disabled="saving || !view" data-testid="card-settings-save" @press="save">
        {{ saving ? t('projects.cardSettings.saving') : t('projects.cardSettings.save') }}
      </UiButton>
      <span v-if="saved" class="text-small text-ok" role="status">{{ t('projects.cardSettings.saved') }}</span>
    </div>
  </div>
</template>
