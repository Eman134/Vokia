<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import MarkdownText from '../team/MarkdownText.vue'
import type { PrototypeChanges } from './prototypeChanges'
import type { PrototypeTurn } from './prototypeApi'

const props = defineProps<{ label: string; changes: PrototypeChanges; turn: PrototypeTurn | null }>()

const { t } = useI18n()

const SECTION_TITLE_CLASSES = 'text-tiny font-semibold uppercase text-muted'
const BODY_CLASSES = 'max-h-48 overflow-y-auto rounded-sm border border-line bg-surface-2 p-2 text-caption text-ink'

const changeGroups = computed(() =>
  [
    { key: 'changeKindEdited', frames: props.changes.edited },
    { key: 'changeKindAdded', frames: props.changes.added },
    { key: 'changeKindRemoved', frames: props.changes.removed },
    { key: 'changeKindMoved', frames: props.changes.moved },
  ].filter((group) => group.frames.length > 0),
)
const hasChanges = computed(() => changeGroups.value.length > 0 || props.changes.tokens)
const hasConversation = computed(() => Boolean(props.turn?.prompt || props.turn?.response))
</script>

<template>
  <div class="flex flex-col gap-2 pt-1.5" data-testid="prototype-history-details">
    <section class="flex flex-col gap-1">
      <p :class="SECTION_TITLE_CLASSES">{{ t('prototype.history.changes') }}</p>
      <ul v-if="hasChanges" class="flex flex-col gap-0.5 text-caption text-ink">
        <li v-for="group in changeGroups" :key="group.key">
          <span class="text-muted">{{ t(`prototype.history.${group.key}`) }}:</span> {{ group.frames.join(', ') }}
        </li>
        <li v-if="changes.tokens">{{ t('prototype.history.changeTokens') }}</li>
      </ul>
      <p v-else class="text-caption text-muted">{{ t('prototype.history.noChanges') }}</p>
    </section>
    <template v-if="hasConversation">
      <section v-if="turn?.prompt" class="flex flex-col gap-1">
        <p :class="SECTION_TITLE_CLASSES">{{ t('prototype.history.request') }}</p>
        <div :class="BODY_CLASSES" data-testid="prototype-history-prompt"><MarkdownText :text="turn.prompt" /></div>
      </section>
      <section v-if="turn?.response" class="flex flex-col gap-1">
        <p :class="SECTION_TITLE_CLASSES">{{ t('prototype.history.reply') }}</p>
        <div :class="BODY_CLASSES" data-testid="prototype-history-response"><MarkdownText :text="turn.response" /></div>
      </section>
    </template>
    <p v-else class="text-caption text-muted">{{ t('prototype.history.noConversation') }}</p>
    <p class="text-tiny text-muted">{{ t('prototype.history.restorePoint') }}: {{ label || t('prototype.history.untitled') }}</p>
  </div>
</template>
