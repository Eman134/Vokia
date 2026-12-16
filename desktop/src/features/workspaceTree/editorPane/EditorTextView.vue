<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { HIDDEN_SCROLLBAR_CLASSES } from '../../../ui/pageLayout'
import { highlightCodeLine, isCodeFileExtension } from '../codeHighlight'
import type { WorkspaceFileContent } from '../workspaceTreeApi'
import { CODE_SCROLL_CLASSES, formatBytes, NOTICE_CLASSES } from './editorPaneStyle'
import type { EditorSession } from './useEditorSession'

const GUTTER_CLASSES = 'w-12 shrink-0 bg-surface/35 pr-3 text-right text-muted/60 select-none'
const TEXTAREA_CLASSES = 'relative z-10 h-full w-full resize-none border-0 bg-transparent p-3 font-mono text-small leading-relaxed focus:outline-none'

const props = defineProps<{ file: WorkspaceFileContent; session: EditorSession }>()

const { t } = useI18n()
const editor = ref<HTMLTextAreaElement>()
const highlight = ref<HTMLElement>()
const gutter = ref<HTMLElement>()

const isCode = computed(() => isCodeFileExtension(props.session.ext.value))
const fileLines = computed(() => props.file.content.split('\n'))
const draftLines = computed(() => props.session.draft.value.split('\n'))
const compactedNotice = computed(() => t('workspaceTree.fileModal.compactedNotice', { size: formatBytes(props.file.sizeBytes) }))

// Na edição de código o texto do textarea é transparente: o realce por baixo precisa rolar junto, e a numeração também.
function syncScroll(): void {
  const element = editor.value
  if (!element) return
  if (highlight.value) {
    highlight.value.scrollTop = element.scrollTop
    highlight.value.scrollLeft = element.scrollLeft
  }
  if (gutter.value) gutter.value.scrollTop = element.scrollTop
}

defineExpose({ editor })
</script>

<template>
  <div v-if="file.isBinary" :class="NOTICE_CLASSES">{{ t('workspaceTree.fileModal.binaryNotice') }}</div>
  <div v-else-if="file.tooLarge && !file.compacted" :class="NOTICE_CLASSES">
    {{ t('workspaceTree.fileModal.tooLargeNotice', { size: formatBytes(file.sizeBytes) }) }}
  </div>
  <div v-else-if="session.editing.value" class="flex h-full min-h-0 overflow-hidden bg-paper font-mono text-small leading-relaxed">
    <div ref="gutter" aria-hidden="true" :class="`w-12 shrink-0 overflow-hidden border-r border-line/60 bg-surface/40 py-3 pr-3 text-right text-muted/60 select-none ${HIDDEN_SCROLLBAR_CLASSES}`">
      <div v-for="n in draftLines.length" :key="n">{{ n }}</div>
    </div>
    <div class="relative min-w-0 flex-1 overflow-hidden">
      <pre
        v-if="isCode"
        ref="highlight"
        aria-hidden="true"
        :class="`pointer-events-none absolute inset-0 m-0 overflow-hidden p-3 font-mono text-small leading-relaxed whitespace-pre ${HIDDEN_SCROLLBAR_CLASSES}`"
      ><template v-for="(line, li) in draftLines" :key="li"><span v-for="(tok, ti) in highlightCodeLine(line, session.ext.value)" :key="ti" :class="tok.className">{{ tok.text }}</span>{{ '\n' }}</template></pre>
      <textarea
        ref="editor"
        v-model="session.draft.value"
        spellcheck="false"
        wrap="off"
        data-testid="file-modal-editor"
        :class="[TEXTAREA_CLASSES, isCode ? 'text-transparent caret-ink selection:bg-accent/25' : 'text-ink']"
        @scroll="syncScroll"
      />
    </div>
  </div>
  <div v-else :class="`${CODE_SCROLL_CLASSES} ${HIDDEN_SCROLLBAR_CLASSES}`" data-testid="file-modal-viewer">
    <p v-if="file.compacted" class="mx-3 mb-2 rounded-sm border border-line bg-surface-2 px-3 py-1.5 font-sans text-caption text-muted">{{ compactedNotice }}</p>
    <div v-for="(line, index) in fileLines" :key="index" class="flex min-w-max hover:bg-hover/60">
      <span :class="GUTTER_CLASSES" class="border-r border-line/50">{{ index + 1 }}</span>
      <span class="pl-3 whitespace-pre">
        <template v-if="isCode">
          <span v-for="(tok, ti) in highlightCodeLine(line, session.ext.value)" :key="ti" :class="tok.className">{{ tok.text }}</span>
        </template>
        <span v-else class="text-ink">{{ line }}</span>
      </span>
    </div>
  </div>
</template>
