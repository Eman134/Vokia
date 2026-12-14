<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { ICON_BUTTON_CLASSES } from '../../ui/handDrawn'
import UiBadge from '../../ui/UiBadge.vue'
import UiButton from '../../ui/UiButton.vue'
import ProjectIcon from './ProjectIcon.vue'
import { projectColorCss, projectColorOf } from './projectColors'
import { isCustomProjectImage } from './projectIcons'
import { PROJECTS_COPY } from './projetosCopy'
import type { Project } from './projectsApi'

const props = defineProps<{ project: Project; scanning?: boolean }>()
const emit = defineEmits<{ open: []; edit: []; pin: []; graph: []; scan: []; files: [] }>()

const { t } = useI18n()

const iconColor = computed(() => projectColorOf(props.project))
const hasCustomImage = computed(() => isCustomProjectImage(props.project.symbol))
const iconBadgeStyle = computed(() => ({
  backgroundColor: hasCustomImage.value
    ? 'transparent'
    : `color-mix(in srgb, ${projectColorCss(iconColor.value)} 14%, transparent)`,
}))
const path = computed(() => props.project.path || PROJECTS_COPY.emptyPath)
const originLabel = computed(() =>
  props.project.originKind === 'github'
    ? `${t('projects.githubOrigin')} · ${props.project.originRepo ?? ''}`
    : t('projects.folderOrigin'),
)
</script>

<template>
  <article
    :class="[
      'relative flex min-w-0 flex-col gap-3 overflow-hidden rounded-xl border bg-surface p-4 shadow-paper transition-[border-color,transform] duration-150 ease-out hover:border-ink/25 motion-reduce:transition-none',
      project.selected ? 'border-ink/30 ring-1 ring-ink/15' : 'border-line',
    ]"
    data-testid="project-card"
  >
    <header class="flex min-w-0 flex-wrap items-start justify-between gap-2">
      <div class="flex min-w-[9rem] flex-1 items-center gap-2.5">
        <span
          class="grid size-9 shrink-0 place-items-center overflow-hidden rounded-full border border-line/60"
          :style="iconBadgeStyle"
        >
          <ProjectIcon
            :icon="project.symbol"
            :color="iconColor"
            :class="hasCustomImage ? 'size-full' : 'size-4.5'"
            data-testid="project-card-icon"
          />
        </span>
        <div class="min-w-0">
          <div class="flex min-w-0 flex-wrap items-center gap-1.5">
            <h2 class="truncate text-card-title font-bold text-ink">{{ project.name }}</h2>
            <UiBadge v-if="project.selected" status="livre" label="Ativo" />
          </div>
          <p class="truncate font-mono text-meta text-muted" :title="path">{{ path }}</p>
        </div>
      </div>

      <div class="flex shrink-0 items-center gap-1">
        <button
          v-if="project.path.trim() !== ''"
          type="button"
          :class="[ICON_BUTTON_CLASSES, 'size-7!']"
          :title="t('workspaceTree.toggleLabel')"
          :aria-label="t('workspaceTree.toggleLabel')"
          data-testid="project-card-files"
          @click="emit('files')"
        >
          <svg class="size-3.5" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M2 4.5A1.5 1.5 0 0 1 3.5 3h3l1.3 1.5h4.7A1.5 1.5 0 0 1 14 6v6a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 12z" />
          </svg>
        </button>
        <button
          type="button"
          :class="[ICON_BUTTON_CLASSES, 'size-7!', project.pinned ? 'bg-accent-soft/60 text-accent!' : '']"
          :title="project.pinned ? t('projects.unpin') : t('projects.pin')"
          :aria-label="project.pinned ? t('projects.unpin') : t('projects.pin')"
          :disabled="!project.pinned && project.path.trim() === ''"
          data-testid="project-card-pin"
          @click="emit('pin')"
        >
          <svg class="size-3.5" viewBox="0 0 16 16" :fill="project.pinned ? 'currentColor' : 'none'" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M9.8 2.2 13.8 6.2 11.4 7.3 9.7 10.6 5.4 6.3 8.7 4.6Z" />
            <path d="M6.8 9.2 2.5 13.5" />
          </svg>
        </button>
        <button
          type="button"
          :class="[ICON_BUTTON_CLASSES, 'size-7!']"
          :title="PROJECTS_COPY.edit"
          :aria-label="PROJECTS_COPY.edit"
          data-testid="project-card-edit"
          @click="emit('edit')"
        >
          <svg class="size-3.5" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M11.5 2.5a1.5 1.5 0 0 1 2.1 2.1L5.4 12.8 2.5 13.5l.7-2.9Z" />
          </svg>
        </button>
      </div>
    </header>

    <div class="flex min-w-0 flex-wrap items-center gap-2">
      <UiBadge status="backlog" :label="originLabel" />
    </div>

    <p v-if="project.description" class="line-clamp-2 text-pretty text-caption leading-relaxed text-muted">
      {{ project.description }}
    </p>

    <footer class="mt-auto flex flex-wrap items-center justify-between gap-2 border-t border-line/60 pt-3">
      <div class="flex flex-wrap items-center gap-1.5">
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
          class="gap-1.5"
          data-testid="project-card-scan"
          :disabled="scanning || project.path.trim() === ''"
          @press="emit('scan')"
        >
          <svg
            :class="['size-3.5 shrink-0', scanning && 'motion-safe:animate-spin']"
            viewBox="0 0 16 16"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <circle cx="8" cy="8" r="5.5" />
            <path d="M8 8 11.5 5.5" />
            <circle cx="8" cy="8" r="1.2" fill="currentColor" />
          </svg>
          {{ scanning ? t('projects.scanningGraph') : t('projects.scanGraph') }}
        </UiButton>
      </div>

      <UiButton variant="primary" size="sm" data-testid="project-card-open" @press="emit('open')">
        {{ PROJECTS_COPY.open }}
      </UiButton>
    </footer>
  </article>
</template>
