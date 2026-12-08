<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import UiIcon from '../ui/UiIcon.vue'
import { projectIconOf } from '../features/projects/projectIcons'
import { useProjects } from '../features/projects/useProjects'
import { PAGE_LABELS } from './railNav'
import { useNavigation } from './useNavigation'

const { t } = useI18n()
const projects = useProjects()
const navigation = useNavigation()

const project = computed(() => projects.selected)
const icon = computed(() => (project.value ? projectIconOf(project.value.symbol) : null))
const pageLabel = computed(() => PAGE_LABELS[navigation.page] ?? '')
</script>

<template>
  <div
    v-if="project"
    class="flex h-9 shrink-0 items-center gap-2 border-b border-line bg-surface px-4 text-small"
    data-testid="project-context-bar"
    :aria-label="t('app.projectContextAria', { project: project.name, page: pageLabel })"
  >
    <span
      class="inline-flex size-5 shrink-0 items-center justify-center rounded-sm border border-line bg-surface-2 text-muted"
      :style="project.color ? { color: project.color, borderColor: project.color } : undefined"
      aria-hidden="true"
    >
      <UiIcon v-if="icon" :path="icon.path" :size="12" />
    </span>
    <span class="max-w-[260px] truncate font-semibold text-ink" :title="project.path || project.name">
      {{ project.name }}
    </span>
    <span v-if="pageLabel" class="text-faint" aria-hidden="true">/</span>
    <span v-if="pageLabel" class="truncate text-muted">
      {{ pageLabel }}
    </span>
  </div>
</template>
