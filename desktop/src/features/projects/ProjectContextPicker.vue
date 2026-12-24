<script setup lang="ts">
import UiSelectionMark from '../../ui/UiSelectionMark.vue'
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { Check, ChevronDown, Folder, Search } from 'lucide-vue-next'
import { INK_FOCUS_CLASSES, SELECTED_ROW_CLASSES } from '../../ui/handDrawn'
import { COMPOSER_LABEL_CLASSES } from '../team/composer/composerLabel'
import { projectColorOf } from './projectColors'
import ProjectIcon from './ProjectIcon.vue'
import { useProjects } from './useProjects'

defineOptions({ name: 'ProjectContextPicker' })

const props = withDefaults(
  defineProps<{
    modelValue: number | null
    allowNone?: boolean
    placement?: 'up' | 'down'
  }>(),
  {
    allowNone: true,
    placement: 'up',
  },
)

const emit = defineEmits<{
  'update:modelValue': [projectId: number | null]
}>()

const { t } = useI18n()
const projects = useProjects()
const open = ref(false)
const query = ref('')
const rootRef = ref<HTMLElement | null>(null)
const inputRef = ref<HTMLInputElement | null>(null)

const selectedProject = computed(() => {
  if (props.modelValue === null) return null
  return projects.projects.find((p) => p.id === props.modelValue) ?? null
})

const selectedLabel = computed(() => selectedProject.value?.name ?? t('workHub.noProject'))
const triggerTitle = computed(() => `${t('workHub.projectContextAria')}: ${selectedLabel.value}`)

const filteredProjects = computed(() => {
  const q = query.value.trim().toLowerCase()
  if (!q) return projects.projects
  return projects.projects.filter((p) => p.name.toLowerCase().includes(q))
})

async function toggle(): Promise<void> {
  open.value = !open.value
  if (open.value) {
    query.value = ''
    await nextTick()
    inputRef.value?.focus()
  }
}

function select(projectId: number | null): void {
  open.value = false
  if (projectId === props.modelValue) return
  emit('update:modelValue', projectId)
}

function onPointerDown(event: PointerEvent): void {
  if (open.value && event.target instanceof Node && !rootRef.value?.contains(event.target)) {
    open.value = false
  }
}

// O modal de Configurações também fecha no Escape: com a lista aberta, só a lista fecha.
function onEscape(event: KeyboardEvent): void {
  if (!open.value) return
  event.stopPropagation()
  open.value = false
}

onMounted(() => {
  window.addEventListener('pointerdown', onPointerDown)
})

onUnmounted(() => {
  window.removeEventListener('pointerdown', onPointerDown)
})
</script>

<template>
  <div ref="rootRef" class="relative inline-flex items-center" @keydown.esc="onEscape">
    <button
      type="button"
      class="inline-flex cursor-pointer items-center gap-1.5 rounded-sm px-1.5 py-0.5 text-tiny text-muted transition-colors hover:bg-hover hover:text-ink"
      :class="INK_FOCUS_CLASSES"
      :title="triggerTitle"
      :aria-label="triggerTitle"
      aria-haspopup="listbox"
      :aria-expanded="open"
      data-testid="project-context-picker"
      @click="toggle"
    >
      <ProjectIcon
        v-if="selectedProject"
        :icon="selectedProject.symbol"
        :color="projectColorOf(selectedProject)"
        class="size-3.5 shrink-0"
      />
      <Folder v-else class="size-3.5 shrink-0 text-faint" />
      <span :class="['max-w-40 truncate', COMPOSER_LABEL_CLASSES]">{{ selectedLabel }}</span>
      <ChevronDown :class="['size-3 shrink-0 opacity-70', COMPOSER_LABEL_CLASSES]" />
    </button>

    <div
      v-if="open"
      :class="[
        'absolute left-0 z-30 flex w-60 flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper',
        placement === 'down' ? 'top-full mt-1.5' : 'bottom-full mb-1.5',
      ]"
    >
      <div
        v-if="projects.projects.length > 4"
        class="flex items-center gap-2 border-b border-line px-2.5 py-2"
      >
        <Search class="size-3.5 shrink-0 text-muted" />
        <input
          ref="inputRef"
          v-model="query"
          type="text"
          :placeholder="t('sidebar.searchProjects')"
          class="min-w-0 flex-1 border-0 bg-transparent text-caption text-ink outline-none placeholder:text-faint"
        />
      </div>

      <ul role="listbox" :aria-label="t('workHub.projectContextAria')" class="flex max-h-56 flex-col gap-0.5 overflow-y-auto p-1">
        <li v-if="allowNone && !query.trim()" role="presentation">
          <button
            type="button"
            role="option"
            :aria-selected="modelValue === null"
            :class="[
              'flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 text-left text-caption transition-colors',
              modelValue === null
                ? SELECTED_ROW_CLASSES
                : 'text-muted hover:bg-hover/70 hover:text-ink',
              INK_FOCUS_CLASSES,
            ]"
            @click="select(null)"
          >
            <Folder class="size-3.5 shrink-0 text-faint" />
            <span class="min-w-0 flex-1 truncate">{{ t('workHub.noProject') }}</span>
            <Check v-if="modelValue === null" class="size-3.5 shrink-0 text-accent" />
            <UiSelectionMark v-if="modelValue === null" />
          </button>
        </li>

        <li v-for="proj in filteredProjects" :key="proj.id" role="presentation">
          <button
            type="button"
            role="option"
            :aria-selected="modelValue === proj.id"
            :class="[
              'flex w-full cursor-pointer items-center gap-2 rounded-sm px-2 py-1.5 text-left text-caption transition-colors',
              modelValue === proj.id
                ? SELECTED_ROW_CLASSES
                : 'text-ink hover:bg-hover/70',
              INK_FOCUS_CLASSES,
            ]"
            @click="select(proj.id)"
          >
            <ProjectIcon
              :icon="proj.symbol"
              :color="projectColorOf(proj)"
              class="size-3.5 shrink-0"
            />
            <span class="min-w-0 flex-1 truncate">{{ proj.name }}</span>
            <Check v-if="modelValue === proj.id" class="size-3.5 shrink-0 text-accent" />
            <UiSelectionMark v-if="modelValue === proj.id" />
          </button>
        </li>

        <li v-if="filteredProjects.length === 0" class="px-2 py-3 text-center text-tiny text-faint">
          {{ t('sidebar.noProjectFound') }}
        </li>
      </ul>
    </div>
  </div>
</template>
