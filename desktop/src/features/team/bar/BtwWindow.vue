<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiStateGlyph from '../../../ui/UiStateGlyph.vue'
import { INK_FOCUS_CLASSES } from '../../../ui/handDrawn'
import AgentPortrait from '../AgentPortrait.vue'
import MarkdownText from '../MarkdownText.vue'
import { agentName } from '../agents'
import { useBtw } from './useBtw'

const { t } = useI18n()
const btw = useBtw()
const active = computed(() => btw.session())
const copied = ref(false)

async function copyAnswer(): Promise<void> {
  const text = active.value?.answer
  if (!text) return
  try {
    await navigator.clipboard.writeText(text)
    copied.value = true
    setTimeout(() => {
      copied.value = false
    }, 1500)
  } catch {
  }
}

function onKeydown(e: KeyboardEvent): void {
  if (e.key === 'Escape' && active.value) {
    btw.dismiss()
  }
}

onMounted(() => window.addEventListener('keydown', onKeydown))
onUnmounted(() => window.removeEventListener('keydown', onKeydown))
</script>

<template>
  <aside
    v-if="active"
    data-testid="btw-window"
    class="pointer-events-auto flex min-h-20 w-[min(540px,100%)] flex-col rounded-md border border-line bg-surface p-3.5 shadow-paper"
    role="status"
    aria-live="polite"
  >
    <header class="flex items-center gap-2">
      <AgentPortrait :who="active.agent" :size="20" class="shrink-0" />
      <span class="rounded-sm bg-accent-soft px-1.5 py-0.5 font-mono text-tiny font-semibold text-accent">/btw</span>
      <span class="text-caption font-semibold text-ink">{{ agentName(active.agent) }}</span>
      <span
        v-if="active.status === 'thinking'"
        class="inline-flex items-center gap-1.5 text-tiny text-muted"
      >
        <UiStateGlyph state="think" tone="accent" :size="13" />
        {{ t('team.btw.thinking') }}
      </span>
      <div class="ml-auto flex items-center gap-1.5">
        <button
          v-if="active.status === 'done' && active.answer"
          type="button"
          :class="`cursor-pointer rounded-sm px-1.5 py-0.5 text-tiny text-muted transition-colors duration-150 hover:bg-hover hover:text-ink motion-reduce:transition-none ${INK_FOCUS_CLASSES}`"
          @click="copyAnswer"
        >
          {{ copied ? t('common.copied') : t('common.copy') }}
        </button>
        <button
          type="button"
          :class="`inline-flex size-6 cursor-pointer items-center justify-center rounded-sm text-muted transition-colors duration-150 hover:bg-hover hover:text-ink motion-reduce:transition-none ${INK_FOCUS_CLASSES}`"
          :aria-label="t('team.btw.closeAria')"
          :title="t('team.btw.closeTitle')"
          @click="btw.dismiss()"
        >
          ×
        </button>
      </div>
    </header>

    <p class="mt-1.5 truncate text-meta text-muted" :title="active.question">
      {{ active.question }}
    </p>

    <div
      v-if="active.status === 'done'"
      class="mt-2 max-h-64 min-h-0 overflow-y-auto border-t border-line pt-2 text-small text-ink"
    >
      <MarkdownText :text="active.answer || t('team.btw.noAnswer')" agent-mentions />
    </div>
    <p v-else-if="active.status === 'error'" class="mt-2 flex items-center gap-1.5 border-t border-line pt-2 text-caption text-danger">
      <UiStateGlyph state="err" tone="danger" :size="13" />
      <span>{{ active.error }}</span>
    </p>
  </aside>
</template>
