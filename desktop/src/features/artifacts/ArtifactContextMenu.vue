<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'

const props = defineProps<{
  x: number
  y: number
  canEdit: boolean
  canRename?: boolean
  archived: boolean
}>()

const emit = defineEmits<{
  close: []
  open: []
  copyMention: []
  rename: []
  edit: []
  export: []
  archive: []
  delete: []
}>()

const { t } = useI18n()
const menuRef = ref<HTMLElement | null>(null)

const positionStyle = computed(() => {
  const maxWidth = 216
  const maxHeight = 260
  const left = typeof window === 'undefined' ? props.x : Math.max(8, Math.min(props.x, window.innerWidth - maxWidth))
  const top = typeof window === 'undefined' ? props.y : Math.max(8, Math.min(props.y, window.innerHeight - maxHeight))
  return { left: `${left}px`, top: `${top}px` }
})

function onPointerDown(event: PointerEvent): void {
  const target = event.target as Node | null
  if (menuRef.value && target && menuRef.value.contains(target)) return
  emit('close')
}

function onKeyDown(event: KeyboardEvent): void {
  if (event.key === 'Escape') emit('close')
}

onMounted(() => {
  window.addEventListener('pointerdown', onPointerDown)
  window.addEventListener('keydown', onKeyDown)
})

onUnmounted(() => {
  window.removeEventListener('pointerdown', onPointerDown)
  window.removeEventListener('keydown', onKeyDown)
})
</script>

<template>
  <Teleport to="body">
    <div
      ref="menuRef"
      role="menu"
      :style="positionStyle"
      class="fixed z-50 min-w-[200px] rounded-md border border-line bg-surface p-1.5 shadow-paper"
      @contextmenu.prevent
    >
      <button
        type="button"
        role="menuitem"
        class="flex w-full cursor-pointer items-center gap-2.5 rounded-sm px-2.5 py-1.5 text-left text-caption text-ink transition hover:bg-hover focus:outline-none focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-ink"
        @click="emit('open')"
      >
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" class="text-muted" aria-hidden="true">
          <path d="M9.5 2.5h4v4" />
          <path d="M13.5 2.5 7 9" />
          <path d="M12.5 9.5v3a1 1 0 0 1-1 1h-8a1 1 0 0 1-1-1v-8a1 1 0 0 1 1-1h3" />
        </svg>
        <span>{{ t('artifacts.contextMenu.open') }}</span>
      </button>

      <button
        type="button"
        role="menuitem"
        class="flex w-full cursor-pointer items-center gap-2.5 rounded-sm px-2.5 py-1.5 text-left text-caption text-ink transition hover:bg-hover focus:outline-none focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-ink"
        @click="emit('copyMention')"
      >
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" class="text-muted" aria-hidden="true">
          <circle cx="8" cy="8" r="2.75" />
          <path d="M10.75 8v1.25a1.75 1.75 0 0 0 3.5 0V8a6.25 6.25 0 1 0-2.5 5" />
        </svg>
        <span>{{ t('artifacts.contextMenu.copyMention') }}</span>
      </button>

      <button
        v-if="canRename"
        type="button"
        role="menuitem"
        class="flex w-full cursor-pointer items-center gap-2.5 rounded-sm px-2.5 py-1.5 text-left text-caption text-ink transition hover:bg-hover focus:outline-none focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-ink"
        @click="emit('rename')"
      >
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" class="text-muted" aria-hidden="true">
          <path d="M2.5 12.5h11" />
          <path d="M10.5 2.5a1.5 1.5 0 0 1 2 2L6 11l-2.5.5.5-2.5Z" />
        </svg>
        <span>{{ t('artifacts.contextMenu.rename') }}</span>
      </button>

      <button
        v-if="canEdit"
        type="button"
        role="menuitem"
        class="flex w-full cursor-pointer items-center gap-2.5 rounded-sm px-2.5 py-1.5 text-left text-caption text-ink transition hover:bg-hover focus:outline-none focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-ink"
        @click="emit('edit')"
      >
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" class="text-muted" aria-hidden="true">
          <path d="M11.5 2.5a1.5 1.5 0 0 1 2 2L5.25 12.75 2.5 13.5l.75-2.75Z" />
        </svg>
        <span>{{ t('artifacts.contextMenu.edit') }}</span>
      </button>

      <button
        type="button"
        role="menuitem"
        class="flex w-full cursor-pointer items-center gap-2.5 rounded-sm px-2.5 py-1.5 text-left text-caption text-ink transition hover:bg-hover focus:outline-none focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-ink"
        @click="emit('export')"
      >
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" class="text-muted" aria-hidden="true">
          <path d="M8 2.5v7.5" />
          <path d="m5 7.5 3 3 3-3" />
          <path d="M2.5 12.5v1a1 1 0 0 0 1 1h9a1 1 0 0 0 1-1v-1" />
        </svg>
        <span>{{ t('artifacts.contextMenu.export') }}</span>
      </button>

      <div class="my-1 border-t border-line" />

      <button
        type="button"
        role="menuitem"
        class="flex w-full cursor-pointer items-center gap-2.5 rounded-sm px-2.5 py-1.5 text-left text-caption text-ink transition hover:bg-hover focus:outline-none focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-ink"
        @click="emit('archive')"
      >
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" class="text-muted" aria-hidden="true">
          <rect x="2" y="2.5" width="12" height="3" rx="0.75" />
          <path d="M3.25 5.5v7.25a1 1 0 0 0 1 1h7.5a1 1 0 0 0 1-1V5.5" />
          <path v-if="archived" d="M8 11.5V7.75M6.25 9.25 8 7.5l1.75 1.75" />
          <path v-else d="M6.5 8.5h3" />
        </svg>
        <span>{{ archived ? t('artifacts.contextMenu.unarchive') : t('artifacts.contextMenu.archive') }}</span>
      </button>

      <button
        type="button"
        role="menuitem"
        class="flex w-full cursor-pointer items-center gap-2.5 rounded-sm px-2.5 py-1.5 text-left text-caption text-danger transition hover:bg-danger/10 focus:outline-none focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-ink"
        @click="emit('delete')"
      >
        <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="M2.75 4.25h10.5" />
          <path d="M6 4.25V2.75a.75.75 0 0 1 .75-.75h2.5a.75.75 0 0 1 .75.75v1.5" />
          <path d="M4.25 4.25 4.75 13a1 1 0 0 0 1 .95h4.5a1 1 0 0 0 1-.95l.5-8.75" />
        </svg>
        <span>{{ t('artifacts.contextMenu.delete') }}</span>
      </button>
    </div>
  </Teleport>
</template>
