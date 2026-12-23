<script setup lang="ts">
import { SELECTED_CHOICE_CLASSES } from '../../ui/handDrawn'
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useAnchoredPopover } from '../../ui/useAnchoredPopover'
import ProjectIcon from './ProjectIcon.vue'
import { isHexColor, PROJECT_COLOR_KEYS, PROJECT_COLORS, projectColorCss, resolveProjectColor } from './projectColors'
import {
  DEFAULT_PROJECT_ICON,
  isCustomProjectImage,
  PROJECT_ICON_KEYS,
  PROJECT_ICONS,
} from './projectIcons'

const props = withDefaults(
  defineProps<{
    symbol: string
    color: string
    align?: 'left' | 'right'
    size?: 'sm' | 'md'
  }>(),
  {
    align: 'left',
    size: 'md',
  },
)

const emit = defineEmits<{
  'update:symbol': [value: string]
  'update:color': [value: string]
}>()

const { t } = useI18n()

const open = ref(false)
const rootRef = ref<HTMLElement | null>(null)
const triggerRef = ref<HTMLButtonElement | null>(null)
const fileInputRef = ref<HTMLInputElement | null>(null)
const hexInputRef = ref<HTMLInputElement | null>(null)
const uploadError = ref<string | null>(null)
const popoverRef = ref<HTMLElement | null>(null)
const { style: popoverStyle } = useAnchoredPopover(triggerRef, popoverRef, () => props.align)

const resolvedColor = computed(() => resolveProjectColor(props.color))
const hasCustomImage = computed(() => isCustomProjectImage(props.symbol))
const presetColors = computed(() => PROJECT_COLOR_KEYS.slice(0, 15))
const customHexActive = computed(() => isHexColor(resolvedColor.value))

const triggerStyle = computed(() => ({
  backgroundColor: hasCustomImage.value
    ? 'transparent'
    : `color-mix(in srgb, ${projectColorCss(resolvedColor.value)} 14%, transparent)`,
}))

function openHexPicker() {
  hexInputRef.value?.click()
}

function handleHexChange(event: Event) {
  const value = (event.target as HTMLInputElement).value
  if (isHexColor(value)) {
    emit('update:color', value)
  }
}

function togglePopover() {
  open.value = !open.value
  uploadError.value = null
}

function closePopover() {
  if (!open.value) return
  open.value = false
  uploadError.value = null
  void nextTick(() => triggerRef.value?.focus())
}

// O modal também fecha no Escape: com o seletor aberto, só o seletor fecha.
function handleEscape(event: KeyboardEvent) {
  if (!open.value) return
  event.stopPropagation()
  closePopover()
}

function handleOutsideClick(event: MouseEvent) {
  const target = event.target as Node
  if (open.value && !rootRef.value?.contains(target) && !popoverRef.value?.contains(target)) {
    open.value = false
    uploadError.value = null
  }
}

onMounted(() => window.addEventListener('mousedown', handleOutsideClick))

onUnmounted(() => window.removeEventListener('mousedown', handleOutsideClick))

function selectIcon(key: string) {
  emit('update:symbol', key)
}

function selectColor(key: string) {
  emit('update:color', key)
}

function triggerFileUpload() {
  uploadError.value = null
  fileInputRef.value?.click()
}

function handleFileChange(event: Event) {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file) return

  const reader = new FileReader()
  reader.onload = () => {
    const img = new Image()
    img.onload = () => {
      const size = 128
      const canvas = document.createElement('canvas')
      canvas.width = size
      canvas.height = size
      const ctx = canvas.getContext('2d')
      if (!ctx) return
      const minDim = Math.min(img.width, img.height)
      const sx = (img.width - minDim) / 2
      const sy = (img.height - minDim) / 2
      ctx.drawImage(img, sx, sy, minDim, minDim, 0, 0, size, size)
      const dataUrl = canvas.toDataURL('image/png')
      if (dataUrl.length > 350_000) {
        uploadError.value = t('projects.avatar.imageTooLarge')
        return
      }
      emit('update:symbol', dataUrl)
    }
    img.onerror = () => {
      uploadError.value = t('projects.avatar.invalidImage')
    }
    img.src = String(reader.result ?? '')
  }
  reader.readAsDataURL(file)
}

function clearCustomImage() {
  emit('update:symbol', DEFAULT_PROJECT_ICON)
}
</script>

<template>
  <div ref="rootRef" class="relative inline-flex shrink-0" @keydown.esc="handleEscape">
    <button
      ref="triggerRef"
      type="button"
      class="group relative grid cursor-pointer place-items-center overflow-hidden rounded-full border border-line transition-colors hover:border-accent focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent"
      :class="size === 'sm' ? 'size-8' : 'size-10'"
      :style="triggerStyle"
      :title="t('projects.avatar.triggerHint')"
      :aria-label="t('projects.avatar.triggerHint')"
      :aria-expanded="open"
      data-testid="project-avatar-trigger"
      @click="togglePopover"
    >
      <ProjectIcon
        :icon="symbol"
        :color="resolvedColor"
        :class="hasCustomImage ? 'size-full' : size === 'sm' ? 'size-4' : 'size-5'"
      />
    </button>

    <Teleport to="body">
    <div
      v-if="open"
      ref="popoverRef"
      role="dialog"
      :aria-label="t('projects.avatar.popoverLabel')"
      class="fixed z-[60] w-72 overflow-y-auto rounded-md border border-line bg-surface p-3 shadow-paper"
      :style="popoverStyle"
      data-testid="project-avatar-popover"
      @keydown.esc="handleEscape"
    >
      <div class="mb-2.5">
        <p class="mb-1.5 text-tiny font-medium uppercase tracking-wide text-muted">
          {{ t('projects.avatar.colorsHeading') }}
        </p>
        <div class="grid grid-cols-8 gap-1.5">
          <button
            v-for="key in presetColors"
            :key="key"
            type="button"
            class="grid size-6 cursor-pointer place-items-center rounded-full border transition-transform hover:scale-110"
            :class="resolvedColor === key ? 'border-ink ring-2 ring-ink/25' : 'border-transparent'"
            :style="{ backgroundColor: `var(--color-project-${key})` }"
            :title="PROJECT_COLORS[key].label"
            :aria-label="PROJECT_COLORS[key].label"
            @click="selectColor(key)"
          />
          <button
            type="button"
            class="grid size-6 cursor-pointer place-items-center rounded-full border border-dashed text-small font-semibold leading-none transition-transform hover:scale-110"
            :class="customHexActive ? 'border-ink ring-2 ring-ink/25 text-accent-ink' : 'border-line text-muted hover:border-accent hover:text-ink'"
            :style="customHexActive ? { backgroundColor: resolvedColor } : undefined"
            :title="t('projects.avatar.customColor')"
            :aria-label="t('projects.avatar.customColor')"
            data-testid="project-avatar-hex-btn"
            @click="openHexPicker"
          >
            +
          </button>
          <input
            ref="hexInputRef"
            type="color"
            class="sr-only"
            :value="customHexActive ? resolvedColor : '#4f46e5'"
            data-testid="project-avatar-hex-input"
            @input="handleHexChange"
          />
        </div>
      </div>

      <div class="mb-2.5">
        <p class="mb-1.5 text-tiny font-medium uppercase tracking-wide text-muted">
          {{ t('projects.avatar.iconsHeading') }}
        </p>
        <div class="grid max-h-40 grid-cols-8 gap-1 overflow-y-auto pr-0.5">
          <button
            v-for="key in PROJECT_ICON_KEYS"
            :key="key"
            type="button"
            class="grid size-7 cursor-pointer place-items-center rounded-md border transition-colors"
            :class="symbol === key ? SELECTED_CHOICE_CLASSES : 'border-transparent text-muted hover:bg-surface-2 hover:text-ink'"
            :title="PROJECT_ICONS[key].label"
            :aria-label="PROJECT_ICONS[key].label"
            @click="selectIcon(key)"
          >
            <ProjectIcon :icon="key" :color="resolvedColor" class="size-4" />
          </button>
        </div>
      </div>

      <div class="border-t border-line pt-2.5">
        <input
          ref="fileInputRef"
          type="file"
          accept="image/png,image/jpeg,image/webp,image/gif"
          class="hidden"
          data-testid="project-avatar-file-input"
          @change="handleFileChange"
        />
        <div class="flex items-center justify-between gap-2">
          <button
            type="button"
            class="inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-line bg-surface-2 px-2.5 py-1 text-caption font-medium text-ink transition-colors hover:border-accent"
            data-testid="project-avatar-upload-btn"
            @click="triggerFileUpload"
          >
            <span>{{ t('projects.avatar.uploadImage') }}</span>
          </button>
          <button
            v-if="hasCustomImage"
            type="button"
            class="cursor-pointer text-caption text-muted hover:text-danger"
            @click="clearCustomImage"
          >
            {{ t('projects.avatar.removeImage') }}
          </button>
        </div>
        <p v-if="uploadError" class="mt-1 text-tiny text-danger">{{ uploadError }}</p>
      </div>
    </div>
    </Teleport>
  </div>
</template>
