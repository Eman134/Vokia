<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { Copy, HelpCircle, Upload } from 'lucide-vue-next'
import { useI18n } from 'vue-i18n'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiButton from '../../ui/UiButton.vue'
import UiCreateButton from '../../ui/UiCreateButton.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import UiTooltip from '../../ui/UiTooltip.vue'
import { usePopoverMenu } from '../../ui/usePopoverMenu'
import { useErrorBalloon } from '../balloon/useErrorBalloon'
import { VIEW_COPY } from '../orchestration/orchestrationLabels'
import { peekFlowDraft } from '../orchestration/useFlowDraft'
import { useOrchestration } from '../orchestration/useOrchestration'
import CopyFromProjectDialog from '../portability/CopyFromProjectDialog.vue'
import ImportBundleDialog from '../portability/ImportBundleDialog.vue'
import type { PortabilityKind } from '../portability/portabilityApi'
import { useProjects } from '../projects/useProjects'
import { useNavigation } from '../../shell/useNavigation'
import { useProjectScopedLoad } from '../projects/useProjectScopedLoad'
import { useRoster } from '../team/useRoster'
import MapaPage from '../teammap/MapaPage.vue'
import AgentesPanel from './AgentesPanel.vue'
import PapeisPanel from './PapeisPanel.vue'
import { AGENTS_COPY } from './agentesCopy'
import { useRoles } from './useRoles'

type AgentesTab = 'flows' | 'agentes' | 'papeis'

const PAGE_CLASSES = `flex h-full min-h-0 min-w-0 flex-1 flex-col gap-3 overflow-hidden ${PAGE_INSET_CLASSES}`
const GUIDE_POPOVER_CLASSES =
  'absolute right-0 top-full z-30 mt-1.5 flex w-80 max-w-[85vw] flex-col gap-2.5 rounded-md border border-line bg-surface p-3.5 text-caption text-ink shadow-paper'

const { t } = useI18n()
const navigation = useNavigation()
const projects = useProjects()
const roster = useRoster()
const roles = useRoles()
const orchestration = useOrchestration()
const tab = ref<AgentesTab>('flows')
const importOpen = ref(false)
const copyOpen = ref(false)
const mapaRef = ref<InstanceType<typeof MapaPage>>()
const focusAgentId = ref<string | null>(null)
const focusRoleName = ref<string | null>(null)
const helpRoot = ref<HTMLElement>()
const helpTrigger = ref<HTMLElement>()
const helpMenu = usePopoverMenu(helpRoot, helpTrigger)
const { reportError } = useErrorBalloon()

const flowCount = computed(() => orchestration.snapshot?.teams.length ?? 0)
const hasUnsavedFlow = computed(() =>
  (orchestration.snapshot?.teams ?? []).some((team) => peekFlowDraft(team.id)?.dirty.value === true),
)

const TABS = computed((): readonly { label: string; value: AgentesTab }[] => [
  {
    label: `${t('agents.tabFlows')} (${flowCount.value})${hasUnsavedFlow.value ? ' •' : ''}`,
    value: 'flows',
  },
  { label: `${AGENTS_COPY.tabAgents} (${roster.agents.length})`, value: 'agentes' },
  { label: `${AGENTS_COPY.tabRoles} (${roles.roles.length})`, value: 'papeis' },
])

const currentProjectId = computed(() => projects.selected?.id ?? null)
const portabilityKind = computed<PortabilityKind>(() => {
  if (tab.value === 'papeis') return 'role'
  if (tab.value === 'agentes') return 'agent'
  return 'flow'
})

function bindHelpTrigger(component: unknown): void {
  helpTrigger.value = (component as { $el?: HTMLElement } | null)?.$el
}

function openFlow(teamId: string): void {
  tab.value = 'flows'
  mapaRef.value?.openTeam(teamId)
}

function openAgent(agentId: string): void {
  focusAgentId.value = agentId
  tab.value = 'agentes'
}

function openRole(roleName: string): void {
  focusRoleName.value = roleName
  tab.value = 'papeis'
}

function jumpFromGuide(target: AgentesTab): void {
  tab.value = target
  helpMenu.close()
}

// A orquestração recarrega no próprio store.
const loadAll = useProjectScopedLoad(
  async (_projectId, isCurrent) => {
    try {
      await Promise.all([roster.load(), roles.load()])
    } catch (error) {
      if (isCurrent()) reportError(error)
    }
  },
  { immediate: true },
)

watch(currentProjectId, () => {
  focusAgentId.value = null
  focusRoleName.value = null
})

watch(
  () => navigation.pendingAgentId,
  (id) => {
    if (!id) return
    const target = navigation.takePendingAgentId()
    if (target) openAgent(target)
  },
  { immediate: true },
)

watch(
  () => navigation.pendingRoleName,
  (name) => {
    if (!name) return
    const target = navigation.takePendingRoleName()
    if (target) openRole(target)
  },
  { immediate: true },
)
</script>

<template>
  <section :class="PAGE_CLASSES">
    <div class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-line/70 pb-2.5">
      <div class="flex min-w-0 flex-wrap items-center gap-2">
        <UiSegmented v-model="tab" :options="TABS" :label="AGENTS_COPY.pageTitle" wrap />
      </div>
      <div class="flex items-center gap-1.5">
        <div ref="helpRoot" class="relative">
          <UiTooltip :text="t('agents.howItWorks')">
            <UiButton
              :ref="bindHelpTrigger"
              variant="quiet"
              size="sm"
              class="px-2"
              :aria-label="t('agents.howItWorks')"
              :aria-expanded="helpMenu.open.value"
              @press="helpMenu.toggle"
            >
              <HelpCircle class="size-3.5" />
            </UiButton>
          </UiTooltip>
          <div v-if="helpMenu.open.value" role="dialog" :aria-label="t('agents.howItWorks')" :class="GUIDE_POPOVER_CLASSES">
            <p class="text-label font-semibold text-ink">{{ t('agents.howItWorks') }}</p>
            <ol class="m-0 flex list-none flex-col gap-2 p-0">
              <li>
                <button
                  type="button"
                  class="flex w-full cursor-pointer flex-col gap-0.5 rounded-sm px-2 py-1.5 text-left transition-colors hover:bg-hover"
                  @click="jumpFromGuide('papeis')"
                >
                  <span class="text-small font-semibold text-ink">1. {{ AGENTS_COPY.tabRoles }}</span>
                  <span class="text-tiny leading-snug text-muted">{{ t('agents.guideRoles') }}</span>
                </button>
              </li>
              <li>
                <button
                  type="button"
                  class="flex w-full cursor-pointer flex-col gap-0.5 rounded-sm px-2 py-1.5 text-left transition-colors hover:bg-hover"
                  @click="jumpFromGuide('agentes')"
                >
                  <span class="text-small font-semibold text-ink">2. {{ AGENTS_COPY.tabAgents }}</span>
                  <span class="text-tiny leading-snug text-muted">{{ t('agents.guideAgents') }}</span>
                </button>
              </li>
              <li>
                <button
                  type="button"
                  class="flex w-full cursor-pointer flex-col gap-0.5 rounded-sm px-2 py-1.5 text-left transition-colors hover:bg-hover"
                  @click="jumpFromGuide('flows')"
                >
                  <span class="text-small font-semibold text-ink">3. {{ t('agents.tabFlows') }}</span>
                  <span class="text-tiny leading-snug text-muted">{{ t('agents.guideFlows') }}</span>
                </button>
              </li>
            </ol>
          </div>
        </div>
        <template v-if="currentProjectId !== null">
          <UiTooltip :text="t('agents.copyFromProject')">
            <UiButton variant="quiet" size="sm" :aria-label="t('agents.copyFromProject')" class="px-2" @press="copyOpen = true">
              <Copy class="size-3.5" />
            </UiButton>
          </UiTooltip>
          <UiTooltip :text="t('agents.importJson')">
            <UiButton variant="quiet" size="sm" :aria-label="t('agents.importJson')" class="px-2" @press="importOpen = true">
              <Upload class="size-3.5" />
            </UiButton>
          </UiTooltip>
        </template>
        <UiCreateButton v-if="tab === 'flows' && !mapaRef?.hasSelectedTeam" @press="mapaRef?.openCreateFlow()">
          {{ VIEW_COPY.newTeam }}
        </UiCreateButton>
      </div>
    </div>

    <MapaPage v-show="tab === 'flows'" ref="mapaRef" embedded class="min-h-0 flex-1" />
    <AgentesPanel
      v-if="tab === 'agentes'"
      class="min-h-0 flex-1"
      :focus-agent-id="focusAgentId"
      @open-flow="openFlow"
      @open-role="openRole"
    />
    <PapeisPanel
      v-else-if="tab === 'papeis'"
      class="min-h-0 flex-1"
      :focus-role-name="focusRoleName"
      @open-agent="openAgent"
    />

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
