<script setup lang="ts">
import { FileText, LayoutTemplate, MessageSquare, Upload } from 'lucide-vue-next'
import type { Component } from 'vue'
import { useI18n } from 'vue-i18n'
import UiEmpty from '../../../ui/UiEmpty.vue'
import VokiaMascot from '../../brand/VokiaMascot.vue'

type EmptyAction = 'document' | 'import' | 'prototype' | 'conversation'

const CARD_CLASSES =
  'group flex cursor-pointer flex-col items-start gap-1 rounded-md border border-dashed border-line bg-surface/80 p-3 text-left transition-colors hover:border-ink hover:bg-hover disabled:cursor-not-allowed disabled:opacity-50'

defineProps<{ hasProject: boolean }>()
const emit = defineEmits<{ choose: [action: EmptyAction] }>()

const { t } = useI18n()
const actions: readonly { id: EmptyAction; icon: Component; needsProject: boolean }[] = [
  { id: 'document', icon: FileText, needsProject: true },
  { id: 'import', icon: Upload, needsProject: true },
  { id: 'prototype', icon: LayoutTemplate, needsProject: true },
  { id: 'conversation', icon: MessageSquare, needsProject: false },
]
</script>

<template>
  <UiEmpty :title="t('artifacts.emptyTitle')" :text="t('artifacts.empty.text')">
    <template #mascot>
      <VokiaMascot look="tudo-em-dia" />
    </template>
    <template #action>
      <div class="mt-2 grid w-full max-w-[540px] grid-cols-1 gap-2 sm:grid-cols-2">
        <button
          v-for="action in actions"
          :key="action.id"
          type="button"
          :disabled="action.needsProject && !hasProject"
          :class="CARD_CLASSES"
          @click="emit('choose', action.id)"
        >
          <span class="flex items-center gap-1.5 text-small font-semibold text-ink">
            <component :is="action.icon" class="size-3.5 text-muted group-hover:text-ink" />
            <span>{{ t(`artifacts.empty.${action.id}.title`) }}</span>
          </span>
          <span class="text-tiny text-muted">{{ t(`artifacts.empty.${action.id}.hint`) }}</span>
        </button>
      </div>
    </template>
  </UiEmpty>
</template>
