<script setup lang="ts">
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import UiIcon from '../../../ui/UiIcon.vue'
import { usePopoverMenu } from '../../../ui/usePopoverMenu'

defineProps<{
  busy?: boolean
  exporting?: boolean
}>()

const emit = defineEmits<{
  export: []
  versions: []
  saveVersion: []
  copyLink: []
  duplicate: []
  showInArtifacts: []
  shortcuts: []
  delete: []
}>()

const ICON_MORE = 'M5 12h.01M12 12h.01M19 12h.01'
const ICON_DOWNLOAD = 'M12 3v12m0 0-4-4m4 4 4-4M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2'
const ICON_VERSIONS = 'M12 8v4l3 2m6-2a9 9 0 1 1-18 0 9 9 0 0 1 18 0Z'
const ICON_FLAG = 'M5 21V5m0 0h11l-2 4 2 4H5'
const ICON_LINK = 'M10 13a5 5 0 0 0 7.07 0l2.12-2.12a5 5 0 0 0-7.07-7.07L10.7 5.22M14 11a5 5 0 0 0-7.07 0L4.8 13.12a5 5 0 0 0 7.07 7.07l1.41-1.41'
const ICON_DUPLICATE = 'M9 9h10v10H9V9Zm-4 6H4a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1h9a1 1 0 0 1 1 1v1'
const ICON_FOLDER = 'M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Z'
const ICON_KEYBOARD = 'M3 7a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Zm4 3h.01M11 10h.01M15 10h.01M7 14h10'
const ICON_TRASH = 'M4 7h16m-2 0-1 12a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2L6 7m3-3h6a1 1 0 0 1 1 1v2H8V5a1 1 0 0 1 1-1Z'

const ITEM_CLASSES =
  `flex w-full cursor-pointer items-center gap-2.5 rounded-sm px-2.5 py-1.5 text-left text-small text-ink transition-colors hover:bg-hover disabled:cursor-not-allowed disabled:opacity-50 ${INK_FOCUS_CLASSES}`

const { t } = useI18n()
const root = ref<HTMLElement>()
const trigger = ref<HTMLElement>()
const menu = usePopoverMenu(root, trigger)

function triggerAction(action: () => void): void {
  menu.close()
  action()
}
</script>

<template>
  <div ref="root" class="relative" @keydown.esc="menu.onEscape">
    <button
      ref="trigger"
      type="button"
      :aria-label="t('artifacts.document.moreOptions')"
      :aria-expanded="menu.open.value"
      aria-haspopup="menu"
      data-testid="artifact-more-options"
      :class="`inline-flex size-8 cursor-pointer items-center justify-center rounded-md border border-transparent text-muted transition-colors hover:border-line hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`"
      @click="menu.toggle"
    >
      <UiIcon :path="ICON_MORE" class="size-4" />
    </button>

    <div
      v-if="menu.open.value"
      role="menu"
      data-testid="artifact-options-menu"
      class="absolute right-0 top-9 z-40 flex w-56 flex-col gap-0.5 rounded-md border border-line bg-surface p-1.5 shadow-paper"
    >
      <button type="button" role="menuitem" :disabled="busy || exporting" :class="ITEM_CLASSES" @click="triggerAction(() => emit('export'))">
        <UiIcon :path="ICON_DOWNLOAD" class="size-4 shrink-0 text-muted" />
        <span class="flex-1">{{ exporting ? t('artifacts.document.exporting') : t('artifacts.document.options.download') }}</span>
      </button>

      <button type="button" role="menuitem" :disabled="busy" :class="ITEM_CLASSES" @click="triggerAction(() => emit('versions'))">
        <UiIcon :path="ICON_VERSIONS" class="size-4 shrink-0 text-muted" />
        <span class="flex-1">{{ t('artifacts.document.options.versions') }}</span>
      </button>

      <button type="button" role="menuitem" :disabled="busy" :class="ITEM_CLASSES" @click="triggerAction(() => emit('saveVersion'))">
        <UiIcon :path="ICON_FLAG" class="size-4 shrink-0 text-muted" />
        <span class="flex-1">{{ t('artifacts.document.options.saveVersion') }}</span>
      </button>

      <button type="button" role="menuitem" :disabled="busy" :class="ITEM_CLASSES" @click="triggerAction(() => emit('copyLink'))">
        <UiIcon :path="ICON_LINK" class="size-4 shrink-0 text-muted" />
        <span class="flex-1">{{ t('artifacts.document.options.copyLink') }}</span>
      </button>

      <button type="button" role="menuitem" :disabled="busy" :class="ITEM_CLASSES" @click="triggerAction(() => emit('duplicate'))">
        <UiIcon :path="ICON_DUPLICATE" class="size-4 shrink-0 text-muted" />
        <span class="flex-1">{{ t('artifacts.document.options.duplicate') }}</span>
      </button>

      <button type="button" role="menuitem" :disabled="busy" :class="ITEM_CLASSES" @click="triggerAction(() => emit('showInArtifacts'))">
        <UiIcon :path="ICON_FOLDER" class="size-4 shrink-0 text-muted" />
        <span class="flex-1">{{ t('artifacts.document.options.showInArtifacts') }}</span>
      </button>

      <button type="button" role="menuitem" :class="ITEM_CLASSES" @click="triggerAction(() => emit('shortcuts'))">
        <UiIcon :path="ICON_KEYBOARD" class="size-4 shrink-0 text-muted" />
        <span class="flex-1">{{ t('artifacts.document.options.shortcuts') }}</span>
      </button>

      <div class="my-1 h-px bg-line" role="separator" />

      <button
        type="button"
        role="menuitem"
        :disabled="busy"
        :class="`flex w-full cursor-pointer items-center gap-2.5 rounded-sm px-2.5 py-1.5 text-left text-small text-danger transition-colors hover:bg-hover disabled:cursor-not-allowed disabled:opacity-50 ${INK_FOCUS_CLASSES}`"
        @click="triggerAction(() => emit('delete'))"
      >
        <UiIcon :path="ICON_TRASH" class="size-4 shrink-0 text-danger" />
        <span class="flex-1">{{ t('artifacts.document.options.moveToTrash') }}</span>
      </button>
    </div>
  </div>
</template>
