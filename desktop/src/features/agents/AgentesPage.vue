<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { Copy, Upload } from 'lucide-vue-next'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiButton from '../../ui/UiButton.vue'
import UiPageHeader from '../../ui/UiPageHeader.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import { useErrorBalloon } from '../balloon/useErrorBalloon'
import CopyFromProjectDialog from '../portability/CopyFromProjectDialog.vue'
import ImportBundleDialog from '../portability/ImportBundleDialog.vue'
import type { PortabilityKind } from '../portability/portabilityApi'
import { useProjects } from '../projects/useProjects'
import { useRoster } from '../team/useRoster'
import MapaPage from '../teammap/MapaPage.vue'
import AgentesPanel from './AgentesPanel.vue'
import PapeisPanel from './PapeisPanel.vue'
import { AGENTS_COPY } from './agentesCopy'
import { useRoles } from './useRoles'

type AgentesTab = 'flows' | 'agentes' | 'papeis'

const PAGE_CLASSES = `flex h-full min-h-0 min-w-0 flex-1 flex-col gap-4 overflow-hidden ${PAGE_INSET_CLASSES}`
const TABS = computed((): readonly { label: string; value: AgentesTab }[] => [
  { label: 'Flows', value: 'flows' },
  { label: AGENTS_COPY.tabAgents, value: 'agentes' },
  { label: AGENTS_COPY.tabRoles, value: 'papeis' },
])

const projects = useProjects()
const roster = useRoster()
const roles = useRoles()
const tab = ref<AgentesTab>('flows')
const importOpen = ref(false)
const copyOpen = ref(false)
const { reportError } = useErrorBalloon()

const currentProjectId = computed(() => projects.selected?.id ?? null)
const portabilityKind = computed<PortabilityKind>(() => {
  if (tab.value === 'papeis') return 'role'
  if (tab.value === 'agentes') return 'agent'
  return 'flow'
})

async function loadAll(): Promise<void> {
  try {
    await Promise.all([roster.load(), roles.load()])
  } catch (error) {
    reportError(error)
  }
}

onMounted(loadAll)
</script>

<template>
  <section :class="PAGE_CLASSES">
    <UiPageHeader
      :title="projects.selected ? `${AGENTS_COPY.pageTitle} · ${projects.selected.name}` : AGENTS_COPY.pageTitle"
      :subtitle="AGENTS_COPY.pageSubtitle"
    />
    <div class="flex shrink-0 flex-wrap items-center justify-between gap-2">
      <UiSegmented v-model="tab" :options="TABS" :label="AGENTS_COPY.pageTitle" wrap />
      <div v-if="currentProjectId !== null" class="flex items-center gap-2">
        <UiButton variant="quiet" size="sm" @press="copyOpen = true">
          <Copy class="size-3.5" />
          <span>Copiar de outro projeto</span>
        </UiButton>
        <UiButton variant="quiet" size="sm" @press="importOpen = true">
          <Upload class="size-3.5" />
          <span>Importar JSON</span>
        </UiButton>
      </div>
    </div>

    <MapaPage v-if="tab === 'flows'" embedded class="min-h-0 flex-1" />
    <AgentesPanel v-else-if="tab === 'agentes'" class="min-h-0 flex-1" />
    <PapeisPanel v-else class="min-h-0 flex-1" />

    <ImportBundleDialog
      v-if="currentProjectId !== null"
      :open="importOpen"
      :project-id="currentProjectId"
      @close="importOpen = false"
      @imported="loadAll"
    />
    <CopyFromProjectDialog
      v-if="currentProjectId !== null"
      :open="copyOpen"
      :target-project-id="currentProjectId"
      :kind="portabilityKind"
      @close="copyOpen = false"
      @copied="loadAll"
    />
  </section>
</template>
