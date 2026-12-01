<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiBadge from '../../ui/UiBadge.vue'
import UiButton from '../../ui/UiButton.vue'
import ProjectIcon from './ProjectIcon.vue'
import { projectColorOf } from './projectColors'
import { PROJECTS_COPY } from './projetosCopy'
import type { Project } from './projectsApi'

const props = defineProps<{ project: Project; scanning?: boolean }>()
const emit = defineEmits<{ open: []; edit: []; pin: []; graph: []; scan: [] }>()

const { t } = useI18n()

const CARD_CLASSES = 'relative flex min-w-0 flex-col gap-4 overflow-hidden rounded-sm bg-surface py-5.5 pr-5.5 pl-7 shadow-paper'
const SPINE_CLASSES = 'absolute inset-y-0 left-0 w-1.5'
const HEADER_CLASSES = 'flex min-w-0 items-center gap-3.5'
const BADGE_CLASSES = 'size-7 shrink-0'
const NAME_CLASSES = 'truncate text-card-title font-bold text-ink'
const PATH_CLASSES = 'truncate font-mono text-meta text-muted'
const FOOTER_CLASSES = 'mt-auto flex flex-wrap items-center gap-2.5'

const spineColor = computed(() => `var(--color-project-${projectColorOf(props.project)})`)
const path = computed(() => props.project.path || PROJECTS_COPY.emptyPath)
const originLabel = computed(() =>
  props.project.originKind === 'github'
    ? `${t('projects.githubOrigin')} · ${props.project.originRepo ?? ''}`
    : t('projects.folderOrigin'),
)
</script>

<template>
  <article :class="CARD_CLASSES" data-testid="project-card">
    <span :class="SPINE_CLASSES" :style="{ backgroundColor: spineColor }" aria-hidden="true" />
    <div :class="HEADER_CLASSES">
      <ProjectIcon :icon="project.symbol" :color="projectColorOf(project)" :class="BADGE_CLASSES" data-testid="project-card-icon" />
      <div class="min-w-0">
        <div class="flex min-w-0 items-center gap-2">
          <b :class="NAME_CLASSES" class="min-w-0 block">{{ project.name }}</b>
          <UiBadge v-if="project.pinned" status="lote" :label="t('projects.pinned')" />
        </div>
        <div :class="PATH_CLASSES" :title="path">{{ path }}</div>
      </div>
    </div>
    <p v-if="project.description" class="text-body text-muted">{{ project.description }}</p>
    <div :class="FOOTER_CLASSES">
      <UiBadge status="backlog" :label="originLabel" />
      <span class="ml-auto" />
      <UiButton
        variant="quiet"
        size="sm"
        class="gap-1.5"
        data-testid="project-card-graph"
        @press="emit('graph')"
      >
        <svg class="size-3.5 shrink-0" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <circle cx="4" cy="4" r="2" />
          <circle cx="12" cy="4.5" r="2" />
          <circle cx="8" cy="12" r="2" />
          <path d="M5.7 5.1L7 10.2M10.3 5.5L8.9 10.2M6 4.1l4 .3" />
        </svg>
        {{ t('projects.graph') }}
      </UiButton>
      <UiButton
        variant="quiet"
        size="sm"
        data-testid="project-card-scan"
        :disabled="scanning || project.path.trim() === ''"
        @press="emit('scan')"
      >
        {{ scanning ? t('projects.scanningGraph') : t('projects.scanGraph') }}
      </UiButton>
      <UiButton
        variant="quiet"
        size="sm"
        data-testid="project-card-pin"
        :disabled="!project.pinned && project.path.trim() === ''"
        @press="emit('pin')"
      >
        {{ project.pinned ? t('projects.unpin') : t('projects.pin') }}
      </UiButton>
      <UiButton variant="quiet" size="sm" data-testid="project-card-edit" @press="emit('edit')">
        {{ PROJECTS_COPY.edit }}
      </UiButton>
      <UiButton variant="primary" size="lg" data-testid="project-card-open" @press="emit('open')">
        {{ PROJECTS_COPY.open }}
      </UiButton>
    </div>
  </article>
</template>
