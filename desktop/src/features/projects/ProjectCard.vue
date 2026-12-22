<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { MoreHorizontal, Pin } from 'lucide-vue-next'
import { ICON_BUTTON_CLASSES } from '../../ui/handDrawn'
import UiButton from '../../ui/UiButton.vue'
import ProjectIcon from './ProjectIcon.vue'
import { projectColorCss, projectColorOf } from './projectColors'
import { isCustomProjectImage } from './projectIcons'
import { PROJECTS_COPY } from './projetosCopy'
import type { Project } from './projectsApi'

const props = defineProps<{ project: Project; scanning?: boolean }>()
const emit = defineEmits<{ open: []; edit: []; pin: []; graph: []; scan: []; files: [] }>()

const { t } = useI18n()

const menuOpen = ref(false)
const menuRef = ref<HTMLElement | null>(null)

const iconColor = computed(() => projectColorOf(props.project))
const hasCustomImage = computed(() => isCustomProjectImage(props.project.symbol))
const iconBadgeStyle = computed(() => ({
  backgroundColor: hasCustomImage.value
    ? 'transparent'
    : `color-mix(in srgb, ${projectColorCss(iconColor.value)} 14%, transparent)`,
}))

const fullPath = computed(() => props.project.path || PROJECTS_COPY.emptyPath)

const shortPath = computed(() => {
  const raw = props.project.path.trim()
  if (!raw) return PROJECTS_COPY.emptyPath
  const parts = raw.split(/[\\/]/).filter(Boolean)
  if (parts.length <= 2) return raw
  return `…/${parts.slice(-2).join('/')}`
})

const subtitle = computed(() => {
  if (props.project.originKind === 'github' && props.project.originRepo) {
    return props.project.originRepo
  }
  return shortPath.value
})

const subtitleTitle = computed(() => {
  if (props.project.originKind === 'github' && props.project.originRepo) {
    return `${props.project.originRepo} · ${fullPath.value}`
  }
  return fullPath.value
})

function closeMenu() {
  menuOpen.value = false
}

function handleKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && menuOpen.value) {
    event.stopPropagation()
    closeMenu()
  }
}

function handleOutsideClick(event: MouseEvent) {
  if (menuOpen.value && menuRef.value && !menuRef.value.contains(event.target as Node)) {
    closeMenu()
  }
}

onMounted(() => {
  window.addEventListener('keydown', handleKeydown)
  window.addEventListener('mousedown', handleOutsideClick)
})

onUnmounted(() => {
  window.removeEventListener('keydown', handleKeydown)
  window.removeEventListener('mousedown', handleOutsideClick)
})

function runAction(action: () => void) {
  closeMenu()
  action()
}
</script>

<template>
  <article
    :class="[
      'group relative flex min-w-0 cursor-pointer flex-col gap-3 rounded-md border bg-surface p-4 shadow-paper transition-[border-color,box-shadow] duration-150 ease-out hover:border-ink/30 motion-reduce:transition-none',
      project.selected ? 'border-accent/50 ring-1 ring-accent/20' : 'border-line',
    ]"
    data-testid="project-card"
    @click="emit('open')"
  >
    <header class="flex min-w-0 items-start justify-between gap-2.5">
      <div class="flex min-w-0 flex-1 items-center gap-3">
        <span
          class="grid size-10 shrink-0 place-items-center overflow-hidden rounded-full border border-line/60"
          :style="iconBadgeStyle"
        >
          <ProjectIcon
            :icon="project.symbol"
            :color="iconColor"
            :class="hasCustomImage ? 'size-full' : 'size-5'"
            data-testid="project-card-icon"
          />
        </span>

        <div class="min-w-0 flex-1">
          <div class="flex min-w-0 items-center gap-2">
            <h2 class="truncate text-card-title font-semibold text-ink">{{ project.name }}</h2>
            <span
              v-if="project.selected"
              class="inline-flex shrink-0 items-center gap-1 rounded-full bg-ok/15 px-2 py-0.5 text-tiny font-medium text-ok"
            >
              <span class="size-1.5 rounded-full bg-ok" aria-hidden="true" />
              {{ t('projects.activeBadge') }}
            </span>
          </div>
          <p class="truncate font-mono text-tiny text-muted" :title="subtitleTitle">
            {{ subtitle }}
          </p>
        </div>
      </div>

      <div class="flex shrink-0 items-center gap-1" @click.stop>
        <button
          type="button"
          :class="[
            ICON_BUTTON_CLASSES,
            'size-7! transition-opacity',
            project.pinned ? 'bg-accent-soft/60 text-accent! opacity-100' : 'opacity-0 group-hover:opacity-100 focus-visible:opacity-100',
          ]"
          :title="project.pinned ? t('projects.unpin') : t('projects.pin')"
          :aria-label="project.pinned ? t('projects.unpin') : t('projects.pin')"
          :disabled="!project.pinned && project.path.trim() === ''"
          data-testid="project-card-pin"
          @click="emit('pin')"
        >
          <Pin class="size-3.5" :class="project.pinned && 'fill-current'" aria-hidden="true" />
        </button>

        <div ref="menuRef" class="relative">
          <button
            type="button"
            :class="[ICON_BUTTON_CLASSES, 'size-7!']"
            :title="PROJECTS_COPY.edit"
            :aria-label="PROJECTS_COPY.edit"
            :aria-expanded="menuOpen"
            @click="menuOpen = !menuOpen"
          >
            <MoreHorizontal class="size-4" aria-hidden="true" />
          </button>

          <div
            v-if="menuOpen"
            role="menu"
            class="absolute top-full right-0 z-30 mt-1 w-44 rounded-md border border-line bg-surface p-1 shadow-paper"
          >
            <button
              type="button"
              role="menuitem"
              class="flex w-full cursor-pointer items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-caption text-ink hover:bg-surface-2"
              data-testid="project-card-edit"
              @click="runAction(() => emit('edit'))"
            >
              {{ PROJECTS_COPY.edit }}
            </button>
            <button
              v-if="project.path.trim() !== ''"
              type="button"
              role="menuitem"
              class="flex w-full cursor-pointer items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-caption text-ink hover:bg-surface-2"
              data-testid="project-card-files"
              @click="runAction(() => emit('files'))"
            >
              {{ t('workspaceTree.toggleLabel') }}
            </button>
            <button
              type="button"
              role="menuitem"
              class="flex w-full cursor-pointer items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-caption text-ink hover:bg-surface-2"
              data-testid="project-card-graph"
              @click="runAction(() => emit('graph'))"
            >
              {{ t('projects.graph') }}
            </button>
            <button
              type="button"
              role="menuitem"
              :disabled="scanning || project.path.trim() === ''"
              class="flex w-full cursor-pointer items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-caption text-ink hover:bg-surface-2 disabled:cursor-not-allowed disabled:opacity-50"
              data-testid="project-card-scan"
              @click="runAction(() => emit('scan'))"
            >
              {{ scanning ? t('projects.scanningGraph') : t('projects.scanGraph') }}
            </button>
          </div>
        </div>
      </div>
    </header>

    <p v-if="project.description" class="line-clamp-2 text-pretty text-caption leading-relaxed text-muted">
      {{ project.description }}
    </p>

    <footer class="mt-auto flex items-center justify-between gap-2 pt-1" @click.stop>
      <span class="truncate text-tiny text-muted">
        {{ project.originKind === 'github' ? t('projects.githubOrigin') : t('projects.folderOrigin') }}
        <template v-if="scanning"> · {{ t('projects.scanningGraph') }}</template>
      </span>
      <UiButton variant="quiet" size="sm" data-testid="project-card-open" @press="emit('open')">
        {{ PROJECTS_COPY.open }} →
      </UiButton>
    </footer>
  </article>
</template>
