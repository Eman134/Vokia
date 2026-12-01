<script setup lang="ts">
import { computed, onBeforeUnmount, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import AgentPortrait from '../team/AgentPortrait.vue'
import { useFlow } from '../team/useFlow'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import UiPageHeader from '../../ui/UiPageHeader.vue'
import UiStepDots from '../../ui/UiStepDots.vue'
import PrimeiroPedidoStep from './PrimeiroPedidoStep.vue'
import ProjetoOrigemStep from './ProjetoOrigemStep.vue'
import TimeStep from './TimeStep.vue'
import ProjectIcon from './ProjectIcon.vue'
import {
  getCreatesItems,
  getStepTitles,
  PROJECTS_COPY,
  SAMPLE_TEAM_PREVIEW,
} from './projetosCopy'
import { useNovoProjeto, type WizardStep } from './useNovoProjeto'

const PREVIEW_PORTRAIT_SIZE = 28
const PAGE_CLASSES = `flex min-w-0 flex-1 flex-col gap-5 overflow-y-auto ${PAGE_INSET_CLASSES}`
const COLUMNS_CLASSES = 'flex flex-wrap items-start gap-5.5'
const FORM_CLASSES = 'flex min-w-0 basis-[560px] flex-1 flex-col gap-5.5 rounded-md bg-surface p-7'
const PREVIEW_CLASSES = 'flex min-w-0 basis-[360px] flex-col gap-4 rounded-md border border-line p-6'
const HEADING_CLASSES = 'text-label font-medium text-muted'

const { t } = useI18n()
const wizard = useNovoProjeto()
const flow = useFlow()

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
const previewName = computed(() => wizard.name || 'novo-projeto')
const previewPath = computed(() =>
  wizard.originKind === 'folder'
    ? wizard.path || t('projects.wizard.folderNotChosen')
    : `${wizard.repo || 'owner/repo'} → ${wizard.parentDir || t('projects.wizard.targetFolder')}`,
)
const previewOrigin = computed(() => (wizard.originKind === 'folder' ? t('projects.folderOrigin') : t('projects.githubOrigin')))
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
          <h2 :class="HEADING_CLASSES">{{ PROJECTS_COPY.previewHeading }}</h2>
          <div class="flex items-center gap-3">
            <span class="grid size-10 place-items-center rounded-md bg-accent-soft text-accent">
              <ProjectIcon :icon="wizard.symbol" class="size-5" data-testid="preview-icon" />
            </span>
            <div class="min-w-0">
              <b class="block truncate text-ink">{{ previewName }}</b>
              <span class="block truncate font-mono text-small text-muted">{{ previewPath }}</span>
            </div>
          </div>
          <p class="text-caption text-muted">{{ previewOrigin }}</p>
          <h2 :class="HEADING_CLASSES">{{ PROJECTS_COPY.teamNextHeading }}</h2>
          <div class="flex">
            <AgentPortrait
              v-for="(who, position) in SAMPLE_TEAM_PREVIEW"
              :key="who"
              :who="who"
              :size="PREVIEW_PORTRAIT_SIZE"
              :class="position > 0 && '-ml-2'"
            />
          </div>
          <h2 :class="HEADING_CLASSES">{{ PROJECTS_COPY.createsHeading }}</h2>
          <ul class="flex flex-col gap-1.5 text-caption text-muted">
            <li v-for="item in createsItems" :key="item.name">
              <span class="font-mono text-ink">{{ item.name }}</span> {{ item.text }}
            </li>
          </ul>
          <p class="text-caption text-muted">{{ PROJECTS_COPY.createsNote }}</p>
          <p class="text-caption text-muted">{{ PROJECTS_COPY.cliNote }}</p>
        </template>
        <template v-else-if="wizard.step === 2">
          <h2 :class="HEADING_CLASSES">{{ PROJECTS_COPY.mapPreviewHeading }}</h2>
          <p class="text-caption text-ink">{{ previewName }}</p>
          <p class="text-caption text-muted">{{ PROJECTS_COPY.mapPreviewNote }}</p>
          <h2 :class="HEADING_CLASSES">{{ PROJECTS_COPY.sharedHeading }}</h2>
          <p class="text-caption text-muted">{{ PROJECTS_COPY.sharedNote }}</p>
        </template>
        <template v-else>
          <h2 :class="HEADING_CLASSES">{{ PROJECTS_COPY.summaryHeading }}</h2>
          <dl class="flex flex-col gap-1.5 text-caption">
            <div class="flex gap-2"><dt class="w-24 text-muted">Origem</dt><dd class="min-w-0 truncate text-ink">{{ previewPath }}</dd></div>
            <div class="flex gap-2"><dt class="w-24 text-muted">Tipo</dt><dd class="text-ink">{{ previewOrigin }}</dd></div>
            <div class="flex gap-2"><dt class="w-24 text-muted">Nome</dt><dd class="text-ink">{{ previewName }}</dd></div>
          </dl>
        </template>
      </aside>
    </div>
  </section>
</template>
