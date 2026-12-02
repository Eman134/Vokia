<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import ProjectIcon from './ProjectIcon.vue'
import { HAND_SELECTED_CLASSES, INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { PROJECT_ICON_KEYS, PROJECT_ICONS } from './projectIcons'

const model = defineModel<string>({ required: true })
const { t } = useI18n()

const ICON_BUTTON_CLASSES =
  `grid size-10 cursor-pointer place-items-center rounded-md border ${INK_FOCUS_CLASSES}`
const ICON_ACTIVE_CLASSES = `${HAND_SELECTED_CLASSES} text-ink`
const ICON_INACTIVE_CLASSES = 'border-line text-muted hover:border-faint hover:text-ink'
</script>

<template>
  <div class="flex flex-col gap-1.5">
    <span id="project-icon-label" class="text-label font-medium text-muted">{{ t('projects.edit.iconLabel') }}</span>
    <div role="radiogroup" aria-labelledby="project-icon-label" class="flex flex-wrap gap-2" data-testid="field-symbol">
      <button
        v-for="key in PROJECT_ICON_KEYS"
        :key="key"
        type="button"
        role="radio"
        :aria-checked="model === key"
        :aria-label="PROJECT_ICONS[key].label"
        :title="PROJECT_ICONS[key].label"
        :data-testid="`project-icon-${key}`"
        :class="[ICON_BUTTON_CLASSES, model === key ? ICON_ACTIVE_CLASSES : ICON_INACTIVE_CLASSES]"
        @click="model = key"
      >
        <ProjectIcon :icon="key" class="size-5" />
      </button>
    </div>
  </div>
</template>
