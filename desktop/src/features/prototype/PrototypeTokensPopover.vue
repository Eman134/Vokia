<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import { PROTOTYPE_FONTS, type PrototypeTokens } from './prototypeTypes'

const tokens = defineModel<PrototypeTokens>({ required: true })
const emit = defineEmits<{ save: []; close: [] }>()

const LABEL_CLASSES = 'flex flex-col gap-1 text-[11.5px] text-muted'
const SEGMENT_CLASSES = 'h-6 cursor-pointer rounded-sm text-tiny font-medium'
const SEGMENT_ON = 'bg-surface font-semibold text-ink shadow-seg'

const { t } = useI18n()

function setTheme(theme: PrototypeTokens['theme']): void {
  tokens.value = { ...tokens.value, theme }
  emit('save')
}
</script>

<template>
  <div
    data-testid="prototype-sliders-popover"
    data-no-pan
    class="absolute top-3 right-3 z-20 flex w-56 flex-col gap-2.5 rounded-md border border-line bg-surface p-3 shadow-bar"
    @click.stop
    @pointerdown.stop
    @keydown.escape.stop="emit('close')"
  >
    <div class="flex items-center justify-between">
      <span class="text-caption font-semibold text-ink">{{ t('prototype.slidersTitle') }}</span>
      <button
        type="button"
        :aria-label="t('common.close')"
        :title="t('common.close')"
        class="grid size-6 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink"
        :class="INK_FOCUS_CLASSES"
        @click="emit('close')"
      >
        ×
      </button>
    </div>
    <label :class="LABEL_CLASSES">
      <span class="flex justify-between"><span>{{ t('prototype.tokenRadius') }}</span><strong class="font-mono text-ink">{{ tokens.radius }}px</strong></span>
      <input v-model.number="tokens.radius" type="range" min="0" max="24" class="w-full cursor-pointer accent-accent" @change="emit('save')" />
    </label>
    <label :class="LABEL_CLASSES">
      <span class="flex justify-between"><span>{{ t('prototype.tokenGap') }}</span><strong class="font-mono text-ink">{{ tokens.gap }}px</strong></span>
      <input v-model.number="tokens.gap" type="range" min="6" max="26" class="w-full cursor-pointer accent-accent" @change="emit('save')" />
    </label>
    <label :class="LABEL_CLASSES">
      <span>{{ t('prototype.tokenFont') }}</span>
      <select v-model="tokens.font" class="h-7 cursor-pointer rounded-sm border border-line bg-surface px-1.5 text-caption text-ink" @change="emit('save')">
        <option v-for="font in PROTOTYPE_FONTS" :key="font" :value="font">{{ t(`prototype.fonts.${font}`) }}</option>
      </select>
    </label>
    <div class="grid grid-cols-2 gap-1 rounded-md border border-line bg-surface-2 p-0.5">
      <button type="button" :class="[SEGMENT_CLASSES, tokens.theme === 'light' ? SEGMENT_ON : 'text-muted']" @click="setTheme('light')">
        {{ t('prototype.themeLight') }}
      </button>
      <button type="button" :class="[SEGMENT_CLASSES, tokens.theme === 'dark' ? SEGMENT_ON : 'text-muted']" @click="setTheme('dark')">
        {{ t('prototype.themeDark') }}
      </button>
    </div>
  </div>
</template>
