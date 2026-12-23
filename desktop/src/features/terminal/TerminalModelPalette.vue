<script setup lang="ts">
import UiSelectionMark from '../../ui/UiSelectionMark.vue'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import UiIcon from '../../ui/UiIcon.vue'
import { INK_FOCUS_CLASSES, SELECTED_ROW_CLASSES } from '../../ui/handDrawn'
import { useProjects } from '../projects/useProjects'
import { useProviders } from '../providers/useProviders'
import { computePalettePositionStyle } from './palettePosition'
import {
  buildRecentTerminalOptions,
  readRecentTerminalKeys,
  recordRecentTerminalKey,
} from './paletteRecents'
import { SHELL_PROVIDER_ID } from './ptyApi'
import { usePtyTerminals } from './usePtyTerminals'

interface LaunchOption {
  key: string
  renderKey?: string
  group: string
  providerId: string
  model?: string
  label: string
  commandPreview: string
}

const SEARCH_ICON = 'M7 12a5 5 0 1 0 0-10 5 5 0 0 0 0 10z M10.8 10.8 14 14'

const { t } = useI18n()
const pty = usePtyTerminals()
const providersStore = useProviders()
const projectsStore = useProjects()

const query = ref('')
const selectedIndex = ref(0)
const recentKeys = ref<string[]>(readRecentTerminalKeys())
const inputRef = ref<HTMLInputElement | null>(null)
const panelRef = ref<HTMLElement | null>(null)
const viewport = ref({
  width: typeof window !== 'undefined' ? window.innerWidth : 1280,
  height: typeof window !== 'undefined' ? window.innerHeight : 720,
})

const panelStyle = computed(() => computePalettePositionStyle(pty.paletteAnchor, viewport.value))

function updateViewport(): void {
  viewport.value = { width: window.innerWidth, height: window.innerHeight }
}

const allOptions = computed<LaunchOption[]>(() => {
  const list: LaunchOption[] = []
  const enabledProviders = providersStore.providers.filter((p) => p.enabled)

  for (const provider of enabledProviders) {
    const models = provider.models.length > 0 ? provider.models : [provider.defaultModel]
    const uniqueModels = [...new Set(models.filter((m) => m.trim() !== ''))]
    const cmdBase = provider.defaultCommand.trim() || provider.id
    const flag = provider.id === 'codex' || provider.id === 'opencode' ? '-m' : '--model'

    for (const model of uniqueModels) {
      list.push({
        key: `${provider.id}:${model}`,
        group: provider.label,
        providerId: provider.id,
        model,
        label: model,
        commandPreview: `${cmdBase} ${flag} ${model}`,
      })
    }
  }

  list.push({
    key: SHELL_PROVIDER_ID,
    group: t('terminal.palette.shellGroup'),
    providerId: SHELL_PROVIDER_ID,
    label: t('terminal.palette.systemShell'),
    commandPreview: t('terminal.palette.systemShellCmd'),
  })

  return list
})

const filteredOptions = computed<LaunchOption[]>(() => {
  const q = query.value.trim().toLowerCase()
  if (q === '') {
    const recents = buildRecentTerminalOptions(
      allOptions.value,
      recentKeys.value,
      t('terminal.palette.recentGroup'),
    )
    return [...recents, ...allOptions.value]
  }
  return allOptions.value.filter((item) =>
    `${item.group} ${item.label} ${item.commandPreview}`.toLowerCase().includes(q),
  )
})

const groupedOptions = computed(() => {
  const groups: { group: string; items: { option: LaunchOption; flatIndex: number }[] }[] = []
  filteredOptions.value.forEach((option, flatIndex) => {
    const existing = groups[groups.length - 1]
    if (existing && existing.group === option.group) {
      existing.items.push({ option, flatIndex })
    } else {
      groups.push({ group: option.group, items: [{ option, flatIndex }] })
    }
  })
  return groups
})

const currentCwd = computed(() => projectsStore.selected?.path ?? '')
const shortCwd = computed(() => {
  const raw = currentCwd.value.trim()
  if (!raw) return t('terminal.palette.defaultDir')
  const parts = raw.split(/[\\/]/).filter(Boolean)
  return parts.length > 2 ? `.../${parts.slice(-2).join('/')}` : raw
})

async function launch(option: LaunchOption): Promise<void> {
  if (pty.spawning) return
  recentKeys.value = recordRecentTerminalKey(recentKeys.value, option.key)
  await pty.spawn({
    providerId: option.providerId,
    model: option.model,
    cwd: currentCwd.value || undefined,
    title: option.commandPreview,
  })
}

function onInputKeydown(event: KeyboardEvent): void {
  const total = filteredOptions.value.length
  if (event.key === 'Escape') {
    event.preventDefault()
    pty.closePalette()
    return
  }
  if (total === 0) return
  if (event.key === 'ArrowDown') {
    event.preventDefault()
    selectedIndex.value = (selectedIndex.value + 1) % total
  } else if (event.key === 'ArrowUp') {
    event.preventDefault()
    selectedIndex.value = (selectedIndex.value - 1 + total) % total
  } else if (event.key === 'Enter') {
    event.preventDefault()
    const target = filteredOptions.value[selectedIndex.value]
    if (target) void launch(target)
  }
}

function onOutsidePointerDown(event: PointerEvent): void {
  if (!pty.paletteOpen) return
  const target = event.target as HTMLElement | null
  if (!target) return
  if (panelRef.value?.contains(target)) return
  if (target.closest('[data-terminal-launcher]')) return
  pty.closePalette()
}

watch(
  () => pty.paletteOpen,
  (open) => {
    if (!open) return
    updateViewport()
    query.value = ''
    selectedIndex.value = 0
    if (providersStore.providers.length === 0) {
      void providersStore.load()
    }
    void nextTick(() => inputRef.value?.focus())
  },
)

watch(filteredOptions, (next) => {
  if (selectedIndex.value >= next.length) {
    selectedIndex.value = 0
  }
})

onMounted(() => {
  document.addEventListener('pointerdown', onOutsidePointerDown)
  window.addEventListener('resize', updateViewport)
})
onUnmounted(() => {
  document.removeEventListener('pointerdown', onOutsidePointerDown)
  window.removeEventListener('resize', updateViewport)
})
</script>

<template>
  <div
    v-if="pty.paletteOpen"
    ref="panelRef"
    role="dialog"
    :aria-label="t('terminal.palette.aria')"
    class="fixed z-60 flex w-max min-w-[min(21rem,calc(100vw-1.5rem))] max-w-[calc(100vw-1.5rem)] flex-col overflow-hidden rounded-md border border-line bg-surface shadow-paper"
    :style="panelStyle"
    data-testid="terminal-model-palette"
  >
    <div class="flex shrink-0 items-center gap-2 border-b border-line px-3 py-2.5 text-muted">
      <UiIcon :path="SEARCH_ICON" :size="14" class="flex-none" />
      <input
        ref="inputRef"
        v-model="query"
        type="text"
        class="min-w-0 flex-1 bg-transparent text-label text-ink placeholder:text-faint focus:outline-none"
        :placeholder="t('terminal.palette.searchPlaceholder')"
        autocomplete="off"
        @keydown="onInputKeydown"
      />
    </div>

    <div class="flex min-h-0 max-h-64 flex-1 flex-col gap-0.5 overflow-y-auto p-1.5">
      <p v-if="filteredOptions.length === 0" class="px-2 py-4 text-center text-small text-muted">
        {{ t('terminal.palette.empty') }}
      </p>
      <template v-for="section in groupedOptions" :key="section.group">
        <div class="px-2 pt-2 pb-1 text-tiny font-semibold uppercase tracking-wider text-faint">
          {{ section.group }}
        </div>
        <button
          v-for="{ option, flatIndex } in section.items"
          :key="option.renderKey ?? option.key"
          type="button"
          :disabled="pty.spawning"
          :class="[
            'relative flex w-full cursor-pointer items-baseline justify-between gap-x-4 rounded-sm px-2 py-1.5 text-left text-label transition-colors disabled:cursor-not-allowed disabled:opacity-50',
            INK_FOCUS_CLASSES,
            flatIndex === selectedIndex ? SELECTED_ROW_CLASSES : 'text-ink hover:bg-hover',
          ]"
          @mouseenter="selectedIndex = flatIndex"
          @click="launch(option)"
        >
          <span class="min-w-0 truncate font-medium">{{ option.label }}</span>
          <span class="min-w-0 max-w-[55%] shrink truncate font-mono text-tiny text-faint">
            {{ option.commandPreview }}
          </span>
          <UiSelectionMark v-if="flatIndex === selectedIndex" />
        </button>
      </template>
    </div>

    <div class="flex shrink-0 items-center justify-between gap-2 border-t border-line bg-surface-2 px-3 py-1.5 font-mono text-tiny text-faint">
      <span class="truncate" :title="currentCwd">{{ shortCwd }}</span>
      <span class="shrink-0">{{ t('terminal.palette.footerHint') }}</span>
    </div>
  </div>
</template>
