<script setup lang="ts">
import { computed, onBeforeUnmount, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import AgentPortrait from '../team/AgentPortrait.vue'
import { useFlow } from '../team/useFlow'
import { useRoster } from '../team/useRoster'
import { useProviders } from '../providers/useProviders'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiPageHeader from '../../ui/UiPageHeader.vue'
import UiStepDots from '../../ui/UiStepDots.vue'
import PrimeiroPedidoStep from './PrimeiroPedidoStep.vue'
import ProjetoOrigemStep from './ProjetoOrigemStep.vue'
import TimeStep from './TimeStep.vue'
import ProjectIcon from './ProjectIcon.vue'
import { resolveProjectColor } from './projectColors'
import { getCreatesItems, getStepTitles } from './projetosCopy'
import { useNovoProjeto, type WizardStep } from './useNovoProjeto'

const PREVIEW_PORTRAIT_SIZE = 28
const PAGE_CLASSES = `flex min-w-0 flex-1 flex-col gap-5 overflow-y-auto ${PAGE_INSET_CLASSES}`
const COLUMNS_CLASSES = 'flex flex-wrap items-start gap-5.5'
const FORM_CLASSES = 'flex min-w-0 basis-[560px] flex-1 flex-col gap-5.5 rounded-md bg-surface p-5 sm:p-7'
const PREVIEW_CLASSES = 'flex w-full min-w-0 flex-col gap-4 rounded-md border border-line p-5 sm:p-6 lg:w-[360px] lg:flex-none'
const HEADING_CLASSES = 'text-label font-medium text-muted'

const { t } = useI18n()
const wizard = useNovoProjeto()
const flow = useFlow()
const roster = useRoster()
const providers = useProviders()

flow.start('novo-projeto', wizard.step)
watch(
  () => wizard.step,
  (value) => flow.goTo(value),
)
watch(
  () => flow.step,
  (value) => wizard.goBackTo(value as WizardStep),
)
onBeforeUnmount(() => flow.finish())

const stepTitles = computed(() => getStepTitles())
const createsItems = computed(() => getCreatesItems())
const index = computed(() => wizard.step - 1)
const previewName = computed(() => wizard.name || t('projects.steps.newProject'))
const previewColor = computed(() => resolveProjectColor(wizard.color))
const previewIconStyle = computed(() => ({
  backgroundColor: `color-mix(in srgb, var(--color-project-${previewColor.value}) 16%, transparent)`,
}))
const previewPath = computed(() =>
  wizard.originKind === 'folder'
    ? wizard.path || t('projects.wizard.folderNotChosen')
    : `${wizard.repo || 'owner/repo'} → ${wizard.parentDir || t('projects.wizard.targetFolder')}`,
)
const previewOrigin = computed(() => (wizard.originKind === 'folder' ? t('projects.folderOrigin') : t('projects.githubOrigin')))
const previewAgents = computed(() => roster.agents.slice(0, 6))
const leaderName = computed(() => roster.agents.find((a) => a.id === 'axiom')?.name ?? roster.agents[0]?.name ?? 'Ember')
const connectedProvidersText = computed(() => {
  const ready = providers.providers
    .filter((p) => p.installed)
    .map((p) => p.label || p.id)
  return ready.length > 0
    ? t('projects.wizard.connectedProviders', { list: ready.join(', ') })
    : t('projects.wizard.noConnectedProviders')
})
const permissionLabel = computed(() => {
  if (wizard.permissionLevel === 'leitura') return t('projects.edit.permissionRead')
  if (wizard.permissionLevel === 'liberado') return t('projects.edit.permissionFull')
  return t('projects.edit.permissionEdit')
})
</script>

<template>
  <section :class="PAGE_CLASSES">
    <UiPageHeader :title="stepTitles[index]" />
    <UiStepDots :total="stepTitles.length" :current="index" />

    <div :class="COLUMNS_CLASSES">
      <div :class="FORM_CLASSES">
        <ProjetoOrigemStep v-if="wizard.step === 1" />
        <TimeStep v-else-if="wizard.step === 2" />
        <PrimeiroPedidoStep v-else />
      </div>

      <aside :class="PREVIEW_CLASSES">
        <template v-if="wizard.step === 1">
          <h2 :class="HEADING_CLASSES">{{ t('projects.wizard.previewHeading') }}</h2>
          <div class="flex items-center gap-3">
            <span class="grid size-10 place-items-center rounded-md" :style="previewIconStyle" data-testid="preview-icon-badge">
              <ProjectIcon :icon="wizard.symbol" :color="previewColor" class="size-5" data-testid="preview-icon" />
            </span>
            <div class="min-w-0">
              <b class="block truncate text-ink">{{ previewName }}</b>
              <span class="block truncate font-mono text-small text-muted">{{ previewPath }}</span>
            </div>
          </div>
          <p class="text-caption text-muted">{{ previewOrigin }}</p>
          <h2 :class="HEADING_CLASSES">{{ t('projects.wizard.teamNextHeading') }}</h2>
          <div class="flex">
            <AgentPortrait
              v-for="(agent, position) in previewAgents"
              :key="agent.id"
              :who="agent.id"
              :size="PREVIEW_PORTRAIT_SIZE"
              :class="position > 0 && '-ml-2'"
            />
          </div>
          <h2 :class="HEADING_CLASSES">{{ t('projects.wizard.createsHeading') }}</h2>
          <ul class="flex flex-col gap-1.5 text-caption text-muted">
            <li v-for="item in createsItems" :key="item.name">
              <span class="font-mono text-ink">{{ item.name }}</span> {{ item.text }}
            </li>
          </ul>
          <p class="text-caption text-muted">{{ t('projects.wizard.createsNote') }}</p>
          <p class="text-caption text-muted">{{ connectedProvidersText }}</p>
        </template>
        <template v-else-if="wizard.step === 2">
          <h2 :class="HEADING_CLASSES">{{ t('projects.wizard.mapPreviewHeading') }}</h2>
          <p class="text-caption text-ink">{{ previewName }}</p>
          <p class="text-caption text-muted">
            {{ t('projects.wizard.activeAgentsCount', { count: roster.agents.length, leader: leaderName }) }}
          </p>
          <h2 :class="HEADING_CLASSES">{{ t('projects.wizard.sharedHeading') }}</h2>
          <p class="text-caption text-muted">{{ t('projects.wizard.sharedNote') }}</p>
        </template>
        <template v-else>
          <h2 :class="HEADING_CLASSES">{{ t('projects.wizard.summaryHeading') }}</h2>
          <dl class="flex flex-col gap-1.5 text-caption">
            <div class="flex gap-2"><dt class="w-24 text-muted">{{ t('projects.wizard.summaryOrigin') }}</dt><dd class="min-w-0 truncate text-ink">{{ previewPath }}</dd></div>
            <div class="flex gap-2"><dt class="w-24 text-muted">{{ t('projects.wizard.summaryType') }}</dt><dd class="text-ink">{{ previewOrigin }}</dd></div>
            <div class="flex gap-2"><dt class="w-24 text-muted">{{ t('projects.wizard.summaryName') }}</dt><dd class="text-ink">{{ previewName }}</dd></div>
            <div class="flex gap-2"><dt class="w-24 text-muted">{{ t('projects.wizard.summaryPermission') }}</dt><dd class="text-ink">{{ permissionLabel }}</dd></div>
            <div class="flex gap-2">
              <dt class="w-24 text-muted">{{ t('projects.wizard.summaryGraph') }}</dt>
              <dd class="text-ink">{{ wizard.autoScanGraph ? t('projects.wizard.summaryGraphOn') : t('projects.wizard.summaryGraphOff') }}</dd>
            </div>
          </dl>
        </template>
      </aside>
    </div>
  </section>
</template>
