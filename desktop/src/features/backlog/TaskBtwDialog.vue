<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import UiButton from '../../ui/UiButton.vue'
import UiCloseButton from '../../ui/UiCloseButton.vue'
import UiStateGlyph from '../../ui/UiStateGlyph.vue'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import AgentPortrait from '../team/AgentPortrait.vue'
import MarkdownText from '../team/MarkdownText.vue'
import { agentName } from '../team/agents'
import { useBtw } from '../team/bar/useBtw'
import { useProjects } from '../projects/useProjects'
import { trapFocus } from './dialogFocus'

const TITLE_ID = 'task-btw-titulo'
const COPIED_RESET_MS = 1500
const OVERLAY_CLASSES = 'fixed inset-0 z-60 flex items-center justify-center bg-overlay p-4'
const DIALOG_CLASSES =
  'flex max-h-[calc(100dvh-2rem)] w-140 max-w-full flex-col gap-3 overflow-y-auto rounded-md border border-line bg-surface p-5 shadow-paper'
const LINK_BUTTON_CLASSES = `cursor-pointer rounded-sm px-1.5 py-0.5 text-tiny text-muted transition-colors duration-150 hover:bg-hover hover:text-ink motion-reduce:transition-none ${INK_FOCUS_CLASSES}`
const INPUT_CLASSES =
  'min-w-0 flex-1 rounded-sm border border-line bg-surface-2 px-2.5 py-1.5 text-caption text-ink outline-none placeholder:text-faint focus:border-ink'

const props = defineProps<{
  itemId: string
  code: string
  title: string
  agent: string
}>()
const emit = defineEmits<{ close: []; openThread: [] }>()

const { t } = useI18n()
const projects = useProjects()
const btw = useBtw()
const dialog = ref<HTMLElement>()
const input = ref<HTMLInputElement>()
const draft = ref('')
const copied = ref(false)
const opener = document.activeElement as HTMLElement | null
let copiedTimer: ReturnType<typeof setTimeout> | undefined

const session = computed(() => btw.session(props.itemId))
const thinking = computed(() => session.value?.status === 'thinking')
const shownAgent = computed(() => session.value?.agent ?? props.agent)

function ask(question: string): void {
  void btw.ask({
    projectId: projects.selected?.id ?? null,
    agent: props.agent,
    itemId: props.itemId,
    question,
  })
}

function submit(): void {
  const text = draft.value.trim()
  if (text === '' || thinking.value) return
  draft.value = ''
  ask(t('backlog.modal.btwQuestion', { code: props.code, title: props.title, text }))
}

function retry(): void {
  if (session.value) ask(session.value.question)
}

async function copyAnswer(): Promise<void> {
  const text = session.value?.answer
  if (!text) return
  try {
    await navigator.clipboard.writeText(text)
  } catch {
    return
  }
  copied.value = true
  clearTimeout(copiedTimer)
  copiedTimer = setTimeout(() => {
    copied.value = false
  }, COPIED_RESET_MS)
}

onMounted(() => nextTick(() => input.value?.focus()))
onUnmounted(() => {
  clearTimeout(copiedTimer)
  opener?.focus()
})
</script>

<template>
  <Teleport to="body">
    <div :class="OVERLAY_CLASSES" data-testid="task-btw-dialog" @click.self="emit('close')" @pointerdown.stop @mousedown.stop>
      <section
        ref="dialog"
        role="dialog"
        aria-modal="true"
        :aria-labelledby="TITLE_ID"
        tabindex="-1"
        :class="DIALOG_CLASSES"
        @keydown.esc.stop="emit('close')"
        @keydown.tab="trapFocus($event, dialog)"
      >
        <header class="flex items-center gap-2">
          <AgentPortrait :who="shownAgent" :size="22" class="shrink-0" />
          <span class="rounded-sm bg-accent-soft px-1.5 py-0.5 font-mono text-tiny font-semibold text-accent">/btw</span>
          <h2 :id="TITLE_ID" class="min-w-0 truncate text-control font-bold text-ink">
            {{ t('backlog.modal.btwDialogTitle', { agent: agentName(shownAgent), code }) }}
          </h2>
          <UiCloseButton class="ml-auto" @press="emit('close')" />
        </header>

        <div v-if="session" class="flex flex-col gap-2" role="status" aria-live="polite" data-testid="task-btw-result">
          <p class="wrap-break-word text-meta text-muted">{{ session.question }}</p>
          <span v-if="thinking" class="inline-flex items-center gap-1.5 text-tiny text-muted">
            <UiStateGlyph state="think" tone="accent" :size="13" />
            {{ t('team.btw.thinking') }}
          </span>
          <div v-else-if="session.status === 'done'" class="max-h-72 overflow-y-auto border-t border-line pt-2 text-small text-ink">
            <MarkdownText :text="session.answer || t('team.btw.noAnswer')" agent-mentions />
          </div>
          <div v-else class="flex items-start gap-2 border-t border-line pt-2">
            <UiStateGlyph state="err" tone="danger" :size="13" class="mt-0.5" />
            <p class="min-w-0 flex-1 text-caption text-danger">{{ session.error }}</p>
            <button type="button" :class="LINK_BUTTON_CLASSES" @click="retry">{{ t('backlog.modal.btwRetry') }}</button>
          </div>
        </div>
        <p v-else class="text-caption text-muted">{{ t('backlog.modal.btwEmpty') }}</p>

        <form class="flex items-center gap-2" @submit.prevent="submit">
          <input
            ref="input"
            v-model="draft"
            type="text"
            :class="INPUT_CLASSES"
            :placeholder="t('backlog.modal.btwPlaceholder', { code, agent: agentName(agent) })"
            :disabled="thinking"
          />
          <UiButton type="submit" variant="primary" size="sm" :disabled="draft.trim() === '' || thinking">
            {{ t('backlog.modal.send') }}
          </UiButton>
        </form>

        <footer class="flex items-center gap-1.5">
          <button type="button" :class="LINK_BUTTON_CLASSES" @click="emit('openThread')">
            {{ t('backlog.modal.btwOpenThread') }}
          </button>
          <button
            v-if="session?.status === 'done' && session.answer"
            type="button"
            :class="LINK_BUTTON_CLASSES"
            @click="copyAnswer"
          >
            {{ copied ? t('common.copied') : t('common.copy') }}
          </button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>
