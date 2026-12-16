<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useNavigation } from '../../shell/useNavigation'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import type { ArtifactDocument } from '../artifacts/artifactApi'
import { useBacklog } from '../backlog/useBacklog'
import { useProjects } from '../projects/useProjects'
import { agentName } from '../team/agents'
import { composerDraftKey, useConversationDrafts } from '../team/useConversationDrafts'
import { useFeed } from '../team/useFeed'
import { useRoster } from '../team/useRoster'
import { editPrototypeLayers } from './prototypeApi'
import PrototypeInlineEditBox from './PrototypeInlineEditBox.vue'
import PrototypeNodeView from './PrototypeNodeView.vue'
import { exportNodeToVueSnippet, parsePrototypeBody, type PrototypeTokens } from './prototypeTypes'

const props = defineProps<{
  document: ArtifactDocument
  zoom?: number
  showSliders?: boolean
}>()

const emit = defineEmits<{
  updated: [doc: ArtifactDocument]
  'update:showSliders': [value: boolean]
}>()

const { t } = useI18n()
const projects = useProjects()
const roster = useRoster()
const feed = useFeed()
const drafts = useConversationDrafts()
const backlog = useBacklog()
const navigation = useNavigation()

const stageRef = ref<HTMLElement>()
const tool = ref<'select' | 'pan'>('select')
const panX = ref(0)
const panY = ref(0)
const selectedFrameId = ref<string | null>(null)
const selectedLayerId = ref<string | null>(null)
const selectedTag = ref<string>('div')
const editBoxPos = ref<{ x: number; y: number } | null>(null)
const localTokens = ref<PrototypeTokens>({ radius: 10, gap: 14, theme: 'light' })

const proto = computed(() => parsePrototypeBody(props.document.body))
const zoomScale = computed(() => props.zoom ?? 1)

watch(
  () => proto.value.tokens,
  (tokens) => {
    localTokens.value = { ...tokens }
  },
  { immediate: true, deep: true },
)

const defaultAssignee = computed(() => {
  if (props.document.author) return agentName(props.document.author)
  return roster.agents[0]?.name ?? 'Designer'
})

const assignees = computed(() => {
  const names = roster.agents.map((a) => a.name)
  if (!names.includes(defaultAssignee.value)) names.unshift(defaultAssignee.value)
  return names
})

function onSelectNode(payload: { frameId: string; layerId: string; tag: string; element: HTMLElement }): void {
  if (tool.value === 'pan') return
  selectedFrameId.value = payload.frameId
  selectedLayerId.value = payload.layerId
  selectedTag.value = payload.tag
  const stage = stageRef.value
  if (stage) {
    const elRect = payload.element.getBoundingClientRect()
    const stageRect = stage.getBoundingClientRect()
    editBoxPos.value = {
      x: Math.max(20, (elRect.left - stageRect.left) / zoomScale.value),
      y: (elRect.bottom - stageRect.top) / zoomScale.value + 12,
    }
  }
}

function closeEditBox(): void {
  editBoxPos.value = null
}

function onSubmitInlineEdit(payload: { prompt: string; assignee: string }): void {
  if (!selectedLayerId.value || !selectedFrameId.value) return
  const key = composerDraftKey('conversation', projects.selected?.id, feed.screen)
  const existing = drafts.getText(key).trim()
  const directive = `@${payload.assignee} [${props.document.title}](artifact://${props.document.id}) (${selectedFrameId.value} › #${selectedLayerId.value} <${selectedTag.value}>): ${payload.prompt}`
  drafts.setText(key, existing ? `${existing}\n\n${directive}\n` : `${directive}\n`)
  closeEditBox()
  feed.notify(t('prototype.sentToAssignee', { agent: payload.assignee, layer: `#${selectedLayerId.value}` }))
  navigation.goTo('conversas')
}

async function saveTokens(): Promise<void> {
  const projectId = projects.selected?.id
  const frameId = proto.value.frames[0]?.id
  if (!projectId || !frameId) return
  try {
    const updated = await editPrototypeLayers(projectId, props.document.id, frameId, [
      { op: 'set_tokens', tokens: { ...localTokens.value } },
    ])
    emit('updated', updated)
  } catch (error) {
    feed.notify(error instanceof Error ? error.message : String(error))
  }
}

function onViewportPointerDown(event: PointerEvent): void {
  if (tool.value !== 'pan' && (event.target as HTMLElement | null)?.closest('[data-proto-frame]')) return
  const startX = event.clientX - panX.value
  const startY = event.clientY - panY.value
  const onMove = (move: PointerEvent) => {
    panX.value = move.clientX - startX
    panY.value = move.clientY - startY
  }
  const onUp = () => {
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerup', onUp)
  }
  window.addEventListener('pointermove', onMove)
  window.addEventListener('pointerup', onUp)
}

function resetCamera(): void {
  panX.value = 0
  panY.value = 0
}

async function copyVueSnippet(): Promise<void> {
  const frame = proto.value.frames.find((f) => f.id === selectedFrameId.value) ?? proto.value.frames[0]
  if (!frame) return
  const nodeId = selectedLayerId.value ?? frame.rootIds[0]
  if (!nodeId) return
  const code = exportNodeToVueSnippet(frame, nodeId)
  try {
    await navigator.clipboard.writeText(code)
    feed.notify(t('prototype.copiedVue', { layer: `#${nodeId}` }))
  } catch {
    feed.notify(t('prototype.copyFailed'))
  }
}

function createBacklogCard(): void {
  const frame = proto.value.frames.find((f) => f.id === selectedFrameId.value) ?? proto.value.frames[0]
  const layer = selectedLayerId.value ? `#${selectedLayerId.value}` : frame?.title ?? props.document.title
  const code = frame && selectedLayerId.value ? exportNodeToVueSnippet(frame, selectedLayerId.value) : ''
  backlog.startRequest({
    title: t('prototype.cardTitle', { target: layer }),
    description: `[${props.document.title}](artifact://${props.document.id}) — ${layer}${code ? `\n\n\`\`\`html\n${code}\n\`\`\`` : ''}`,
  })
}
</script>

<template>
  <div
    data-testid="prototype-canvas-view"
    class="relative flex h-full min-h-0 flex-1 overflow-auto bg-paper select-none"
    :class="tool === 'pan' ? 'cursor-grab active:cursor-grabbing' : ''"
    style="background-image: radial-gradient(var(--color-dot) 1.2px, transparent 1.2px); background-size: 20px 20px;"
    @click="closeEditBox"
    @pointerdown="onViewportPointerDown"
  >
    <!-- Sliders opcionais de tokens -->
    <div
      v-if="showSliders"
      data-testid="prototype-sliders-popover"
      class="absolute top-3 right-3 z-20 flex w-56 flex-col gap-2.5 rounded-md border border-line bg-surface p-3 shadow-bar"
      @click.stop
      @pointerdown.stop
    >
      <div class="flex items-center justify-between">
        <span class="text-caption font-semibold text-ink">{{ t('prototype.slidersTitle') }}</span>
        <button
          type="button"
          :aria-label="t('common.close')"
          :title="t('common.close')"
          class="grid size-6 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink focus:outline-none focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-ink"
          @click="emit('update:showSliders', false)"
        >
          ×
        </button>
      </div>
      <label class="flex flex-col gap-1 text-[11.5px] text-muted">
        <span class="flex justify-between"><span>{{ t('prototype.tokenRadius') }}</span><strong class="font-mono text-ink">{{ localTokens.radius }}px</strong></span>
        <input v-model.number="localTokens.radius" type="range" min="0" max="24" class="w-full cursor-pointer accent-accent" @change="saveTokens" />
      </label>
      <label class="flex flex-col gap-1 text-[11.5px] text-muted">
        <span class="flex justify-between"><span>{{ t('prototype.tokenGap') }}</span><strong class="font-mono text-ink">{{ localTokens.gap }}px</strong></span>
        <input v-model.number="localTokens.gap" type="range" min="6" max="26" class="w-full cursor-pointer accent-accent" @change="saveTokens" />
      </label>
      <div class="grid grid-cols-2 gap-1 rounded-md border border-line bg-surface-2 p-0.5">
        <button
          type="button"
          class="h-6 cursor-pointer rounded-sm text-tiny font-medium"
          :class="localTokens.theme === 'light' ? 'bg-surface font-semibold text-ink shadow-seg' : 'text-muted'"
          @click="localTokens.theme = 'light'; void saveTokens()"
        >
          {{ t('prototype.themeLight') }}
        </button>
        <button
          type="button"
          class="h-6 cursor-pointer rounded-sm text-tiny font-medium"
          :class="localTokens.theme === 'dark' ? 'bg-surface font-semibold text-ink shadow-seg' : 'text-muted'"
          @click="localTokens.theme = 'dark'; void saveTokens()"
        >
          {{ t('prototype.themeDark') }}
        </button>
      </div>
    </div>

    <!-- Palco com os frames -->
    <div
      ref="stageRef"
      class="relative flex min-w-max items-start gap-8 p-9 pb-36"
      :style="{ transform: `translate(${panX}px, ${panY}px) scale(${zoomScale})`, transformOrigin: '0 0' }"
    >
      <div v-for="frame in proto.frames" :key="frame.id" class="flex flex-col gap-2">
        <div class="flex items-center justify-between px-0.5 text-[11.5px] font-medium text-muted">
          <span>{{ frame.title }}</span>
          <span class="font-mono text-[10.5px] text-faint">{{ frame.width }} × {{ frame.height }}</span>
        </div>
        <div
          data-proto-frame
          class="flex flex-col rounded-md border border-line p-5 shadow-bar"
          :style="{
            width: `${frame.width}px`,
            minHeight: `${frame.height}px`,
            gap: `${localTokens.gap}px`,
            '--p-radius': `${localTokens.radius}px`,
            '--p-bg': localTokens.theme === 'dark' ? '#18181b' : '#ffffff',
            '--p-surface': localTokens.theme === 'dark' ? '#232328' : '#f8f7f4',
            '--p-ink': localTokens.theme === 'dark' ? '#f4f4f5' : '#18181b',
            '--p-muted': localTokens.theme === 'dark' ? '#a1a1aa' : '#64646f',
            '--p-line': localTokens.theme === 'dark' ? '#32323a' : '#e4e2dc',
            '--p-accent': localTokens.theme === 'dark' ? '#f58a5b' : '#c94a1d',
            background: 'var(--p-bg)',
            color: 'var(--p-ink)',
          }"
        >
          <PrototypeNodeView
            v-for="rootId in frame.rootIds"
            :key="rootId"
            :frame="frame"
            :node-id="rootId"
            :selected-layer-id="selectedLayerId"
            :selected-frame-id="selectedFrameId"
            @select="onSelectNode"
          />
        </div>
      </div>

      <PrototypeInlineEditBox
        v-if="selectedLayerId && editBoxPos"
        :layer-id="selectedLayerId"
        :tag="selectedTag"
        :x="editBoxPos.x"
        :y="editBoxPos.y"
        :default-assignee="defaultAssignee"
        :assignees="assignees"
        @submit="onSubmitInlineEdit"
        @close="closeEditBox"
      />
    </div>

    <!-- Toolbar flutuante mínima -->
    <div
      class="fixed bottom-4 left-1/2 z-15 flex -translate-x-1/2 items-center gap-1 rounded-md border border-line bg-surface px-1.5 py-1 shadow-bar"
      style="position: sticky; margin: auto auto 14px;"
      @click.stop
      @pointerdown.stop
    >
      <button
        type="button"
        class="grid size-7 cursor-pointer place-items-center rounded-sm transition-colors"
        :class="[tool === 'select' ? 'bg-accent-soft text-accent' : 'text-muted hover:bg-hover hover:text-ink', INK_FOCUS_CLASSES]"
        :title="t('prototype.toolSelect')"
        :aria-label="t('prototype.toolSelect')"
        :aria-pressed="tool === 'select'"
        @click="tool = 'select'"
      >
        <svg viewBox="0 0 24 24" class="size-3.5" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 3l7.07 16.97 2.51-7.39 7.39-2.51L3 3z" /></svg>
      </button>
      <button
        type="button"
        class="grid size-7 cursor-pointer place-items-center rounded-sm transition-colors"
        :class="[tool === 'pan' ? 'bg-accent-soft text-accent' : 'text-muted hover:bg-hover hover:text-ink', INK_FOCUS_CLASSES]"
        :title="t('prototype.toolPan')"
        :aria-label="t('prototype.toolPan')"
        :aria-pressed="tool === 'pan'"
        @click="tool = 'pan'"
      >
        <svg viewBox="0 0 24 24" class="size-3.5" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 11V6a2 2 0 0 0-4 0v4M14 10V4a2 2 0 0 0-4 0v6M10 10.5V6a2 2 0 0 0-4 0v8l-2-2a2 2 0 0 0-2.8 2.8L7 21h9a6 6 0 0 0 6-6v-5a2 2 0 1 0-4 0" /></svg>
      </button>
      <div class="mx-0.5 h-4 w-px bg-line" aria-hidden="true" />
      <button
        type="button"
        class="grid size-7 cursor-pointer place-items-center rounded-sm text-muted hover:bg-hover hover:text-ink"
        :class="INK_FOCUS_CLASSES"
        :title="t('prototype.resetCamera')"
        :aria-label="t('prototype.resetCamera')"
        @click="resetCamera"
      >
        <svg viewBox="0 0 24 24" class="size-3.5" fill="none" stroke="currentColor" stroke-width="2"><path d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7" /></svg>
      </button>
      <div class="mx-0.5 h-4 w-px bg-line" aria-hidden="true" />
      <button
        type="button"
        class="h-6.5 cursor-pointer rounded-sm px-2 text-[11.5px] font-medium text-muted hover:bg-hover hover:text-ink"
        :class="INK_FOCUS_CLASSES"
        @click="copyVueSnippet"
      >
        {{ t('prototype.copyVue') }}
      </button>
      <button
        type="button"
        class="h-6.5 cursor-pointer rounded-sm px-2 text-[11.5px] font-medium text-muted hover:bg-hover hover:text-ink"
        :class="INK_FOCUS_CLASSES"
        @click="createBacklogCard"
      >
        {{ t('prototype.createCard') }}
      </button>
    </div>
  </div>
</template>
