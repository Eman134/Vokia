<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiChip from '../../ui/UiChip.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiConfirm from '../../ui/UiConfirm.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiField from '../../ui/UiField.vue'
import UiNotice from '../../ui/UiNotice.vue'
import UiSwitch from '../../ui/UiSwitch.vue'
import { useNavigation } from '../../shell/useNavigation'
import { useConsole } from '../console/useConsole'
import ContextGraphModal from '../memory/ContextGraphModal.vue'
import { useGraphScan } from '../memory/useGraphScan'
import {
  EXECUTION_MODE_INFO,
  type ExecutionMode,
} from '../permissions/executionModes'
import { useExecutionMode } from '../permissions/useExecutionMode'
import ProjectAvatarPicker from '../projects/ProjectAvatarPicker.vue'
import ProjectCardSettingsForm from '../projects/ProjectCardSettingsForm.vue'
import ProjectContextPicker from '../projects/ProjectContextPicker.vue'
import ProjectPermissionRules from '../projects/ProjectPermissionRules.vue'
import { projectColorOf } from '../projects/projectColors'
import { PROJECTS_COPY } from '../projects/projetosCopy'
import {
  isProjectError,
  SETUP_COMMAND_MAX_CHARS,
  type Project,
  type ProjectEdit,
} from '../projects/projectsApi'
import { useProjects } from '../projects/useProjects'
import { useFeed } from '../team/useFeed'
import RoomExecutionModePicker from '../workHub/ephemeral/RoomExecutionModePicker.vue'

defineOptions({ name: 'ProjectsSettingsSection' })

const GROUP_CLASSES = 'divide-y divide-line rounded-md border border-line bg-surface'
const ROW_CLASSES = 'flex flex-wrap items-center justify-between gap-4 px-4 py-3.5'
const ROW_INFO_CLASSES = 'flex min-w-0 flex-1 flex-col gap-0.5'
const ROW_TITLE_CLASSES = 'text-caption font-semibold text-ink'
const ROW_DESC_CLASSES = 'text-tiny text-muted'
const SUBHEADING_CLASSES = 'px-1 pt-2 text-caption font-semibold text-ink'
const INPUT_CLASSES =
  'h-8 w-56 max-w-full rounded-md border border-line bg-paper px-2.5 text-caption text-ink outline-none focus:border-accent'

const { t } = useI18n()
const navigation = useNavigation()
const projectsStore = useProjects()
const feed = useFeed()
const consoleStore = useConsole()
const graphScan = useGraphScan()
const executionModeStore = useExecutionMode()

const failure = ref<string | null>(null)
const selectedId = ref<number | null>(projectsStore.selected?.id ?? projectsStore.projects[0]?.id ?? null)
const currentExecutionMode = ref<ExecutionMode>(executionModeStore.modeOf(selectedId.value))
const draftName = ref('')
const draftDescription = ref('')
const draftSetupCommand = ref('')
const draftTeardownCommand = ref('')
const draftWorktreeCopyPaths = ref('')
const draftWorktreeCacheNode = ref(false)
const draftWorktreeCacheRust = ref(false)
const draftVerificationCommands = ref('')
const draftVerificationMaxAttempts = ref(3)
const saving = ref(false)
const graphOpen = ref(false)
const confirmScanOpen = ref(false)

const activeProject = computed<Project | null>(() => {
  if (selectedId.value !== null) {
    const found = projectsStore.projects.find((p) => p.id === selectedId.value)
    if (found) return found
  }
  return projectsStore.selected ?? projectsStore.projects[0] ?? null
})

function syncDrafts(project: Project | null): void {
  draftName.value = project?.name ?? ''
  draftDescription.value = project?.description ?? ''
  draftSetupCommand.value = project?.setupCommand ?? ''
  draftTeardownCommand.value = project?.teardownCommand ?? ''
  draftWorktreeCopyPaths.value = project?.worktreeCopyPaths ?? ''
  draftWorktreeCacheNode.value = project?.worktreeCacheNode ?? false
  draftWorktreeCacheRust.value = project?.worktreeCacheRust ?? false
  draftVerificationCommands.value = project?.verificationCommands ?? ''
  draftVerificationMaxAttempts.value = project?.verificationMaxAttempts ?? 3
}

watch(activeProject, syncDrafts, { immediate: true })

const commandTooLong = computed(() => t('projects.edit.commandTooLong', { max: SETUP_COMMAND_MAX_CHARS }))
const setupCommandError = computed(() =>
  [...draftSetupCommand.value].length > SETUP_COMMAND_MAX_CHARS ? commandTooLong.value : undefined,
)
const teardownCommandError = computed(() =>
  [...draftTeardownCommand.value].length > SETUP_COMMAND_MAX_CHARS ? commandTooLong.value : undefined,
)
const automationInvalid = computed(() => Boolean(setupCommandError.value || teardownCommandError.value))

const automationDirty = computed(() => {
  const p = activeProject.value
  if (!p) return false
  return (
    draftSetupCommand.value !== (p.setupCommand ?? '') ||
    draftTeardownCommand.value !== (p.teardownCommand ?? '') ||
    draftWorktreeCopyPaths.value !== (p.worktreeCopyPaths ?? '') ||
    draftWorktreeCacheNode.value !== p.worktreeCacheNode ||
    draftWorktreeCacheRust.value !== p.worktreeCacheRust ||
    draftVerificationCommands.value !== (p.verificationCommands ?? '') ||
    draftVerificationMaxAttempts.value !== (p.verificationMaxAttempts ?? 3)
  )
})

const isScanning = computed(
  () => activeProject.value !== null && graphScan.scanningProjectId === activeProject.value.id,
)

const shortPath = computed(() => {
  const raw = activeProject.value?.path.trim() ?? ''
  if (!raw) return PROJECTS_COPY.emptyPath
  const parts = raw.split(/[\\/]/).filter(Boolean)
  if (parts.length <= 3) return raw
  return `…/${parts.slice(-3).join('/')}`
})

function describe(cause: unknown): string {
  if (isProjectError(cause)) return cause.message
  return cause instanceof Error ? cause.message : String(cause)
}

function buildEditPayload(project: Project, overrides: Partial<ProjectEdit> = {}): ProjectEdit {
  return {
    name: project.name,
    symbol: project.symbol,
    description: project.description,
    color: projectColorOf(project),
    setupCommand: project.setupCommand ?? '',
    teardownCommand: project.teardownCommand ?? '',
    worktreeCopyPaths: project.worktreeCopyPaths ?? undefined,
    worktreeCacheNode: project.worktreeCacheNode,
    worktreeCacheRust: project.worktreeCacheRust,
    verificationCommands: project.verificationCommands ?? undefined,
    verificationMaxAttempts: project.verificationMaxAttempts,
    ...overrides,
  }
}

async function patchProject(overrides: Partial<ProjectEdit>): Promise<void> {
  const project = activeProject.value
  if (!project) return
  saving.value = true
  failure.value = null
  try {
    await projectsStore.update(project.id, buildEditPayload(project, overrides))
  } catch (cause) {
    failure.value = describe(cause)
    syncDrafts(project)
  } finally {
    saving.value = false
  }
}

function selectProject(id: number | null): void {
  if (id === null) return
  selectedId.value = id
}

async function saveName(): Promise<void> {
  const project = activeProject.value
  const trimmed = draftName.value.trim()
  if (!project || !trimmed || trimmed === project.name) {
    draftName.value = project?.name ?? ''
    return
  }
  await patchProject({ name: trimmed })
}

async function saveDescription(): Promise<void> {
  const project = activeProject.value
  const trimmed = draftDescription.value.trim()
  if (!project || trimmed === project.description) {
    draftDescription.value = project?.description ?? ''
    return
  }
  await patchProject({ description: trimmed })
}

async function saveSymbol(symbol: string): Promise<void> {
  const project = activeProject.value
  if (!project || symbol === project.symbol) return
  await patchProject({ symbol })
}

async function saveColor(color: string): Promise<void> {
  const project = activeProject.value
  if (!project || color === projectColorOf(project)) return
  await patchProject({ color })
}

async function saveAutomation(): Promise<void> {
  if (automationInvalid.value) return
  await patchProject({
    setupCommand: draftSetupCommand.value.trim(),
    teardownCommand: draftTeardownCommand.value.trim(),
    worktreeCopyPaths: draftWorktreeCopyPaths.value.trim() || undefined,
    worktreeCacheNode: draftWorktreeCacheNode.value,
    worktreeCacheRust: draftWorktreeCacheRust.value,
    verificationCommands: draftVerificationCommands.value.trim() || undefined,
    verificationMaxAttempts: draftVerificationMaxAttempts.value,
  })
}

const activeExecutionMode = computed(() =>
  activeProject.value ? executionModeStore.modeOf(activeProject.value.id) : currentExecutionMode.value,
)

async function togglePin(next: boolean): Promise<void> {
  const project = activeProject.value
  if (!project) return
  try {
    await projectsStore.pin(next ? project.id : null)
  } catch (cause) {
    failure.value = describe(cause)
  }
}

async function removeProject(): Promise<void> {
  const project = activeProject.value
  if (!project) return
  try {
    await projectsStore.remove(project.id)
    consoleStore.forgetProject(project.id)
    if (project.selected) await feed.restoreHistory()
    selectedId.value = projectsStore.selected?.id ?? projectsStore.projects[0]?.id ?? null
  } catch (cause) {
    failure.value = describe(cause)
  }
}

async function openProject(): Promise<void> {
  const project = activeProject.value
  if (!project) return
  try {
    await navigation.enterProject(project)
  } catch (cause) {
    failure.value = describe(cause)
  }
}

async function confirmAndStartScan(): Promise<void> {
  const project = activeProject.value
  confirmScanOpen.value = false
  if (!project || graphScan.scanningProjectId !== null) return
  await graphScan.startScan(project)
}

onMounted(async () => {
  try {
    await projectsStore.load()
    if (selectedId.value === null) {
      selectedId.value = projectsStore.selected?.id ?? projectsStore.projects[0]?.id ?? null
    }
  } catch (cause) {
    failure.value = describe(cause)
  }
})
</script>

<template>
  <section class="flex max-w-[860px] flex-col gap-4 pb-6" data-testid="settings-projects-panel">
    <!-- Top project switcher bar -->
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div v-if="projectsStore.projects.length > 0" class="flex items-center gap-2 text-caption text-muted">
        <span>{{ t('projects.edit.tabs.general') }}:</span>
        <div class="inline-flex items-center rounded-md border border-line bg-surface px-1 py-0.5">
          <ProjectContextPicker
            :model-value="activeProject?.id ?? null"
            :allow-none="false"
            placement="down"
            @update:model-value="selectProject"
          />
        </div>
      </div>

      <UiChip
        kind="add"
        data-testid="new-project"
        :label="`+ ${PROJECTS_COPY.newProject}`"
        class="ml-auto"
        @press="navigation.goTo('novo-projeto')"
      />
    </div>

    <UiNotice v-if="failure" :text="failure" @close="failure = null" />

    <UiEmpty
      v-if="projectsStore.loaded && !activeProject"
      :title="t('projects.noProjectsText')"
    />

    <template v-else-if="activeProject">
      <!-- Primary settings column -->
      <div :class="GROUP_CLASSES">
        <!-- Name & Icon Picker side-by-side -->
        <div :class="ROW_CLASSES">
          <div :class="ROW_INFO_CLASSES">
            <span :class="ROW_TITLE_CLASSES">{{ t('projects.edit.nameLabel') }}</span>
            <span :class="ROW_DESC_CLASSES">{{ activeProject.originRepo || shortPath }}</span>
          </div>
          <div class="flex items-center gap-2">
            <ProjectAvatarPicker
              :symbol="activeProject.symbol"
              :color="projectColorOf(activeProject)"
              size="sm"
              align="right"
              @update:symbol="void saveSymbol($event)"
              @update:color="void saveColor($event)"
            />
            <input
              v-model="draftName"
              type="text"
              :disabled="saving"
              :class="INPUT_CLASSES"
              data-testid="edit-name"
              @blur="void saveName()"
              @keydown.enter.prevent="void saveName()"
            />
          </div>
        </div>

        <!-- Description -->
        <div :class="ROW_CLASSES">
          <div :class="ROW_INFO_CLASSES">
            <span :class="ROW_TITLE_CLASSES">{{ t('projects.edit.descriptionLabel') }}</span>
            <span :class="ROW_DESC_CLASSES">{{ t('projects.edit.descriptionPlaceholder') }}</span>
          </div>
          <input
            v-model="draftDescription"
            type="text"
            :disabled="saving"
            :placeholder="t('projects.edit.descriptionPlaceholder')"
            :class="INPUT_CLASSES"
            data-testid="edit-description"
            @blur="void saveDescription()"
            @keydown.enter.prevent="void saveDescription()"
          />
        </div>

        <!-- Pin -->
        <div :class="ROW_CLASSES">
          <div :class="ROW_INFO_CLASSES">
            <span :class="ROW_TITLE_CLASSES">{{ t('projects.pin') }}</span>
            <span :class="ROW_DESC_CLASSES">{{ activeProject.pinned ? t('projects.unpin') : t('projects.pin') }}</span>
          </div>
          <UiSwitch
            :model-value="activeProject.pinned"
            :label="t('projects.pin')"
            :disabled="!activeProject.pinned && activeProject.path.trim() === ''"
            @update:model-value="void togglePin($event)"
          />
        </div>

        <!-- Default execution mode -->
        <div :class="ROW_CLASSES">
          <div :class="ROW_INFO_CLASSES">
            <span :class="ROW_TITLE_CLASSES">{{ t('settings.executionModeLabel') }}</span>
            <span :class="ROW_DESC_CLASSES">{{ EXECUTION_MODE_INFO[activeExecutionMode].description }}</span>
          </div>
          <RoomExecutionModePicker
            v-model="currentExecutionMode"
            :project-id="activeProject.id"
            placement="down"
          />
        </div>

        <!-- Folder -->
        <div :class="ROW_CLASSES">
          <div :class="ROW_INFO_CLASSES">
            <span :class="ROW_TITLE_CLASSES">{{ t('projects.edit.pathLabel') }}</span>
            <span class="truncate font-mono text-tiny text-muted" :title="activeProject.path">
              {{ shortPath }}
            </span>
          </div>
          <UiButton variant="quiet" size="sm" @press="void openProject()">
            {{ PROJECTS_COPY.open }} →
          </UiButton>
        </div>
      </div>

      <!-- Context Graph -->
      <h3 :class="SUBHEADING_CLASSES">{{ t('projects.graph') }}</h3>
      <div :class="GROUP_CLASSES">
        <div :class="ROW_CLASSES">
          <div :class="ROW_INFO_CLASSES">
            <span :class="ROW_TITLE_CLASSES">{{ t('projects.graph') }}</span>
            <span :class="ROW_DESC_CLASSES">{{ activeProject.originRepo || shortPath }}</span>
          </div>
          <div class="flex items-center gap-2">
            <UiButton variant="quiet" size="sm" @press="graphOpen = true">
              {{ t('projects.graph') }}
            </UiButton>
            <UiButton
              variant="quiet"
              size="sm"
              :disabled="isScanning || activeProject.path.trim() === ''"
              @press="confirmScanOpen = true"
            >
              {{ isScanning ? t('projects.scanningGraph') : t('projects.scanGraph') }}
            </UiButton>
          </div>
        </div>
      </div>

      <!-- Automation & Worktree -->
      <h3 :class="SUBHEADING_CLASSES">{{ t('projects.edit.tabs.automation') }}</h3>
      <div class="flex flex-col gap-4 rounded-md border border-line bg-surface p-4">
        <p class="text-tiny text-muted">{{ t('projects.edit.automationIntro') }}</p>
        <UiField
          v-model="draftSetupCommand"
          mono
          :label="t('projects.edit.setupCommandLabel')"
          :description="t('projects.edit.setupCommandHint', { max: SETUP_COMMAND_MAX_CHARS })"
          :placeholder="t('projects.edit.setupCommandPlaceholder')"
          :error="setupCommandError"
          data-testid="edit-setup-command"
        />
        <UiField
          v-model="draftTeardownCommand"
          mono
          :label="t('projects.edit.teardownCommandLabel')"
          :description="t('projects.edit.teardownCommandHint', { max: SETUP_COMMAND_MAX_CHARS })"
          :placeholder="t('projects.edit.teardownCommandPlaceholder')"
          :error="teardownCommandError"
          data-testid="edit-teardown-command"
        />
        <UiField
          v-model="draftWorktreeCopyPaths"
          mono
          :label="t('projects.edit.worktreeCopyPathsLabel')"
          :description="t('projects.edit.worktreeCopyPathsHint')"
          :placeholder="t('projects.edit.worktreeCopyPathsPlaceholder')"
          data-testid="edit-worktree-copy-paths"
        />
        <div class="flex flex-col gap-2">
          <label class="flex cursor-pointer items-center gap-2 text-caption text-ink">
            <input
              v-model="draftWorktreeCacheNode"
              type="checkbox"
              class="h-4 w-4 cursor-pointer accent-accent"
              data-testid="edit-worktree-cache-node"
            />
            <span>{{ t('projects.edit.worktreeCacheNodeLabel') }}</span>
          </label>
          <label class="flex cursor-pointer items-center gap-2 text-caption text-ink">
            <input
              v-model="draftWorktreeCacheRust"
              type="checkbox"
              class="h-4 w-4 cursor-pointer accent-accent"
              data-testid="edit-worktree-cache-rust"
            />
            <span>{{ t('projects.edit.worktreeCacheRustLabel') }}</span>
          </label>
        </div>
        <div class="flex flex-col gap-1.5">
          <label for="settings-verification-commands" class="text-caption font-medium text-ink">
            {{ t('projects.edit.verificationCommandsLabel') }}
          </label>
          <textarea
            id="settings-verification-commands"
            v-model="draftVerificationCommands"
            rows="3"
            class="w-full rounded-md border border-line bg-paper px-2.5 py-1.5 font-mono text-caption text-ink focus:border-accent focus:outline-none"
            :placeholder="t('projects.edit.verificationCommandsPlaceholder')"
            data-testid="edit-verification-commands"
          />
          <p class="text-tiny text-muted">{{ t('projects.edit.verificationCommandsHint') }}</p>
        </div>
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div class="flex items-center gap-3">
            <label for="settings-verification-attempts" class="text-caption text-ink">
              {{ t('projects.edit.verificationMaxAttemptsLabel') }}
            </label>
            <input
              id="settings-verification-attempts"
              v-model.number="draftVerificationMaxAttempts"
              type="number"
              min="1"
              max="10"
              class="w-20 rounded-md border border-line bg-paper px-2 py-1 text-caption tabular-nums text-ink focus:border-accent focus:outline-none"
              data-testid="edit-verification-max-attempts"
            />
          </div>
          <UiButton
            variant="primary"
            size="sm"
            :disabled="saving || automationInvalid || !automationDirty"
            data-testid="edit-save"
            @press="void saveAutomation()"
          >
            {{ t('common.save') }}
          </UiButton>
        </div>
      </div>

      <!-- Cards settings -->
      <h3 :class="SUBHEADING_CLASSES">{{ t('projects.edit.tabs.cards') }}</h3>
      <div class="rounded-md border border-line bg-surface p-4">
        <ProjectCardSettingsForm :project-id="activeProject.id" />
      </div>

      <!-- Permission rules -->
      <h3 :class="SUBHEADING_CLASSES">{{ t('projects.edit.tabs.permissions') }}</h3>
      <div class="rounded-md border border-line bg-surface p-4">
        <ProjectPermissionRules :project-id="activeProject.id" />
      </div>

      <!-- Danger zone -->
      <div :class="[GROUP_CLASSES, 'border-danger/30']">
        <div :class="ROW_CLASSES">
          <div :class="ROW_INFO_CLASSES">
            <span :class="[ROW_TITLE_CLASSES, 'text-danger']">{{ t('projects.edit.deleteConfirm') }}</span>
            <span :class="ROW_DESC_CLASSES">{{ t('projects.edit.deleteHint') }}</span>
          </div>
          <UiConfirm
            :label="t('common.delete')"
            :confirm-label="t('projects.edit.deleteConfirm')"
            :message="t('projects.edit.deleteMessage')"
            @confirm="void removeProject()"
          />
        </div>
      </div>
    </template>

    <Teleport to="body">
      <div
        v-if="confirmScanOpen && activeProject"
        class="fixed inset-0 z-60 flex items-center justify-center bg-overlay p-4"
        data-testid="project-scan-confirm"
        @mousedown.self="confirmScanOpen = false"
        @keydown.esc.window="confirmScanOpen = false"
      >
        <div role="dialog" aria-modal="true" class="flex w-full max-w-md flex-col gap-4 rounded-md border border-line bg-surface p-5 shadow-paper">
          <div class="flex items-start justify-between gap-2">
            <h2 class="text-control font-bold text-ink">{{ t('projects.scanConfirmTitle') }}</h2>
            <UiCloseButton @press="confirmScanOpen = false" />
          </div>
          <div class="flex flex-col gap-1.5">
            <i18n-t keypath="projects.scanConfirmBody" tag="p" class="text-caption leading-relaxed text-muted">
              <template #name>
                <strong>{{ activeProject.name }}</strong>
              </template>
            </i18n-t>
            <p class="text-caption text-muted">
              {{ t('projects.scanConfirmFollow') }}
            </p>
          </div>
          <div class="flex justify-end gap-2">
            <UiButton variant="quiet" size="sm" @press="confirmScanOpen = false">
              {{ t('common.cancel') }}
            </UiButton>
            <UiButton variant="primary" size="sm" data-testid="project-scan-confirm-start" @press="confirmAndStartScan">
              {{ t('projects.scanConfirmStart') }}
            </UiButton>
          </div>
        </div>
      </div>
    </Teleport>

    <ContextGraphModal
      :open="graphOpen && activeProject !== null"
      :project-id="activeProject?.id ?? null"
      :title="activeProject ? t('projects.graphTitleNamed', { name: activeProject.name }) : t('projects.graphTitleDefault')"
      query=""
      context-text=""
      :meta-summary="activeProject?.path"
      @close="graphOpen = false"
    />
  </section>
</template>
