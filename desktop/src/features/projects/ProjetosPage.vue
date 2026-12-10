<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiChip from '../../ui/UiChip.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiNotice from '../../ui/UiNotice.vue'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiPageHeader from '../../ui/UiPageHeader.vue'
import { useNavigation } from '../../shell/useNavigation'
import { useFeed } from '../team/useFeed'
import { useConsole } from '../console/useConsole'
import ProjectCard from './ProjectCard.vue'
import ProjectEditForm from './ProjectEditForm.vue'
import ContextGraphModal from '../memory/ContextGraphModal.vue'
import { useGraphScan } from '../memory/useGraphScan'
import { useWorkspaceTree } from '../workspaceTree/useWorkspaceTree'
import { DEFAULT_JITTER, sketchCurvedArrow } from '../../ui/sketch/sketchPath'
import { PROJECTS_COPY } from './projetosCopy'
import {
  isProjectError,
  type PermissionLevel,
  type Project,
  type ProjectEdit,
} from './projectsApi'
import { useProjects } from './useProjects'

const PAGE_CLASSES = `flex min-w-0 flex-1 flex-col gap-5 overflow-y-auto ${PAGE_INSET_CLASSES}`
const GRID_CLASSES = 'grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3'
const EMPTY_PROJECT_ARROW = sketchCurvedArrow(
  { x: 10, y: 80 },
  { x: 96, y: 74 },
  { x: 120, y: 8 },
  11,
  DEFAULT_JITTER,
  12,
)

const { t } = useI18n()
const navigation = useNavigation()
const projectsStore = useProjects()
const feed = useFeed()
const consoleStore = useConsole()
const graphScan = useGraphScan()
const workspaceTree = useWorkspaceTree()

const failure = ref<string | null>(null)
const query = ref('')
const editingId = ref<number | null>(null)
const graphProjectId = ref<number | null>(null)
const confirmScanProject = ref<Project | null>(null)

const editing = computed(() => projectsStore.projects.find((project) => project.id === editingId.value) ?? null)
const graphProject = computed(() => projectsStore.projects.find((project) => project.id === graphProjectId.value) ?? null)

const filteredProjects = computed(() => {
  const term = query.value.trim().toLowerCase()
  const sorted = [...projectsStore.projects].sort((a, b) => {
    if (a.pinned !== b.pinned) return a.pinned ? -1 : 1
    if (a.selected !== b.selected) return a.selected ? -1 : 1
    return 0
  })
  if (!term) return sorted
  return sorted.filter(
    (p) =>
      p.name.toLowerCase().includes(term) ||
      p.path.toLowerCase().includes(term) ||
      (p.originRepo?.toLowerCase().includes(term) ?? false),
  )
})

function describe(cause: unknown): string {
  if (isProjectError(cause)) return cause.message
  return cause instanceof Error ? cause.message : String(cause)
}

async function open(project: Project) {
  try {
    await navigation.enterProject(project)
  } catch (cause) {
    failure.value = describe(cause)
  }
}

async function save(project: Project, input: ProjectEdit, level: PermissionLevel) {
  try {
    await projectsStore.update(project.id, input)
    if (level !== project.permissionLevel) await projectsStore.setPermission(project.id, level)
    editingId.value = null
  } catch (cause) {
    failure.value = describe(cause)
  }
}

async function remove(project: Project) {
  try {
    await projectsStore.remove(project.id)
    editingId.value = null
    consoleStore.forgetProject(project.id)
    if (project.selected) await feed.restoreHistory()
  } catch (cause) {
    failure.value = describe(cause)
  }
}

async function togglePin(project: Project) {
  try {
    await projectsStore.pin(project.pinned ? null : project.id)
  } catch (cause) {
    failure.value = describe(cause)
  }
}

function requestScan(project: Project) {
  if (graphScan.scanningProjectId !== null) return
  confirmScanProject.value = project
}

async function confirmAndStartScan() {
  const project = confirmScanProject.value
  if (!project) return
  confirmScanProject.value = null
  await graphScan.startScan(project)
}

async function openProjectFiles(project: Project): Promise<void> {
  if (projectsStore.selected?.id !== project.id) {
    await projectsStore.select(project.id)
  }
  if (!workspaceTree.visible) {
    workspaceTree.toggleOpen()
  }
}

onMounted(async () => {
  try {
    await projectsStore.load()
  } catch (cause) {
    failure.value = describe(cause)
  }
})
</script>

<template>
  <section :class="PAGE_CLASSES">
    <UiPageHeader :title="PROJECTS_COPY.title">
      <template #actions>
        <div class="relative inline-flex">
          <UiChip kind="add" data-testid="new-project" :label="`+ ${PROJECTS_COPY.newProject}`" @press="navigation.goTo('novo-projeto')" />
          <svg
            v-if="projectsStore.loaded && projectsStore.projects.length === 0"
            viewBox="0 0 140 90"
            width="140"
            height="90"
            fill="none"
            stroke="currentColor"
            aria-hidden="true"
            data-testid="empty-new-project-arrow"
            class="empty-arrow-draw pointer-events-none absolute top-full right-6 mt-1.5 select-none text-graphite"
          >
            <path
              :d="EMPTY_PROJECT_ARROW"
              stroke-width="1.6"
              stroke-linecap="round"
              stroke-linejoin="round"
            />
          </svg>
        </div>
      </template>
    </UiPageHeader>

    <div
      v-if="projectsStore.projects.length > 0"
      class="flex flex-wrap items-center justify-between gap-3"
    >
      <div class="relative min-w-56 flex-1 max-w-md">
        <input
          v-model="query"
          type="search"
          :placeholder="t('projects.searchPlaceholder')"
          :aria-label="t('projects.searchAria')"
          class="w-full rounded-md border border-line bg-surface px-3 py-1.5 text-caption text-ink placeholder:text-faint focus:border-ink/40 focus:outline-none"
        />
      </div>
      <span class="text-caption text-muted">
        {{ t('projects.projectCount', { count: filteredProjects.length }, filteredProjects.length) }}
      </span>
    </div>

    <UiNotice v-if="failure" :text="failure" @close="failure = null" />

    <UiEmpty v-if="projectsStore.loaded && projectsStore.projects.length === 0" :title="t('projects.noProjectsText')" />
    <UiEmpty v-else-if="projectsStore.loaded && filteredProjects.length === 0" :title="t('projects.noSearchResults')" />

    <div :class="GRID_CLASSES">
      <ProjectCard
        v-for="project in filteredProjects"
        :key="project.id"
        :project="project"
        :scanning="graphScan.scanningProjectId === project.id"
        @open="open(project)"
        @edit="editingId = project.id"
        @pin="togglePin(project)"
        @graph="graphProjectId = project.id"
        @scan="requestScan(project)"
        @files="openProjectFiles(project)"
      />
    </div>

    <Teleport to="body">
      <div
        v-if="confirmScanProject"
        class="fixed inset-0 z-60 flex items-center justify-center bg-overlay p-4"
        data-testid="project-scan-confirm"
        @mousedown.self="confirmScanProject = null"
        @keydown.esc.window="confirmScanProject = null"
      >
        <div role="dialog" aria-modal="true" class="flex w-full max-w-md flex-col gap-4 rounded-md border border-line bg-surface p-5 shadow-paper">
          <div class="flex items-start justify-between gap-2">
            <h2 class="text-control font-bold text-ink">{{ t('projects.scanConfirmTitle') }}</h2>
            <UiCloseButton @press="confirmScanProject = null" />
          </div>
          <div class="flex flex-col gap-1.5">
            <i18n-t keypath="projects.scanConfirmBody" tag="p" class="text-caption leading-relaxed text-muted">
              <template #name>
                <strong>{{ confirmScanProject.name }}</strong>
              </template>
            </i18n-t>
            <p class="text-caption text-muted">
              {{ t('projects.scanConfirmFollow') }}
            </p>
          </div>
          <div class="flex justify-end gap-2">
            <UiButton variant="quiet" size="sm" @press="confirmScanProject = null">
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
      :open="graphProject !== null"
      :project-id="graphProject?.id ?? null"
      :title="graphProject ? t('projects.graphTitleNamed', { name: graphProject.name }) : t('projects.graphTitleDefault')"
      query=""
      context-text=""
      :meta-summary="graphProject?.path"
      @close="graphProjectId = null"
    />
    <ProjectEditForm
      v-if="editing"
      :project="editing"
      @save="(input, level) => save(editing!, input, level)"
      @cancel="editingId = null"
      @remove="remove(editing!)"
    />
  </section>
</template>

<style scoped>
.empty-arrow-draw path {
  stroke-dasharray: 420;
  animation: empty-arrow-draw 380ms ease-out both;
}

@keyframes empty-arrow-draw {
  from {
    stroke-dashoffset: 420;
  }
  to {
    stroke-dashoffset: 0;
  }
}

@media (prefers-reduced-motion: reduce) {
  .empty-arrow-draw path {
    animation: none;
    stroke-dasharray: none;
  }
}
</style>
