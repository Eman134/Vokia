<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'

export type FormatAction =
  | 'h1'
  | 'h2'
  | 'bold'
  | 'italic'
  | 'strike'
  | 'ul'
  | 'ol'
  | 'check'
  | 'code'
  | 'link'
  | 'table'

const emit = defineEmits<{ apply: [action: FormatAction] }>()

const { t } = useI18n()

const BTN_CLASSES =
  `inline-flex h-7 min-w-7 cursor-pointer items-center justify-center rounded-sm px-1.5 text-small text-muted transition-colors hover:bg-hover hover:text-ink ${INK_FOCUS_CLASSES}`
</script>

<template>
  <div
    role="toolbar"
    :aria-label="t('artifacts.document.toolbar.ariaLabel')"
    class="flex flex-wrap items-center gap-0.5 rounded-md border border-line bg-surface-2 px-1.5 py-1"
    data-testid="artifact-format-toolbar"
  >
    <button type="button" :class="BTN_CLASSES" :title="t('artifacts.document.toolbar.h1')" @click="emit('apply', 'h1')">H1</button>
    <button type="button" :class="BTN_CLASSES" :title="t('artifacts.document.toolbar.h2')" @click="emit('apply', 'h2')">H2</button>
    <span class="mx-1 h-4 w-px bg-line" aria-hidden="true" />
    <button type="button" :class="BTN_CLASSES" :title="t('artifacts.document.toolbar.bold')" @click="emit('apply', 'bold')"><strong>B</strong></button>
    <button type="button" :class="BTN_CLASSES" :title="t('artifacts.document.toolbar.italic')" @click="emit('apply', 'italic')"><em>I</em></button>
    <button type="button" :class="BTN_CLASSES" :title="t('artifacts.document.toolbar.strike')" @click="emit('apply', 'strike')"><s>S</s></button>
    <span class="mx-1 h-4 w-px bg-line" aria-hidden="true" />
    <button type="button" :class="BTN_CLASSES" :title="t('artifacts.document.toolbar.ul')" @click="emit('apply', 'ul')">• {{ t('artifacts.document.toolbar.list') }}</button>
    <button type="button" :class="BTN_CLASSES" :title="t('artifacts.document.toolbar.ol')" @click="emit('apply', 'ol')">1.</button>
    <button type="button" :class="BTN_CLASSES" :title="t('artifacts.document.toolbar.check')" @click="emit('apply', 'check')">☑</button>
    <button type="button" :class="BTN_CLASSES" :title="t('artifacts.document.toolbar.code')" @click="emit('apply', 'code')"><span class="font-mono text-tiny">&lt;/&gt;</span></button>
    <span class="mx-1 h-4 w-px bg-line" aria-hidden="true" />
    <button type="button" :class="BTN_CLASSES" :title="t('artifacts.document.toolbar.link')" @click="emit('apply', 'link')">{{ t('artifacts.document.toolbar.link') }}</button>
    <button type="button" :class="BTN_CLASSES" :title="t('artifacts.document.toolbar.table')" @click="emit('apply', 'table')">{{ t('artifacts.document.toolbar.table') }}</button>
  </div>
</template>
