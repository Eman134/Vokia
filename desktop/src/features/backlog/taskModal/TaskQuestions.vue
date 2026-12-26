<script setup lang="ts">
import { computed, ref } from 'vue'
import UiChip from '../../../ui/UiChip.vue'
import MarkdownText from '../../team/MarkdownText.vue'
import {
  OTHER_INPUT_LABEL,
  OTHER_OPTION,
  OTHER_PLACEHOLDER,
  QUESTIONS_TITLE,
  type BacklogItem,
  type TriageQuestion,
} from '../backlogTypes'
import { useItemQuestions } from '../useItemQuestions'
import { SECTION_HEADING_CLASSES, TEXT_INPUT_CLASSES } from './taskModalClasses'

const props = defineProps<{ item: BacklogItem; leader: string }>()

const itemQuestions = useItemQuestions()
const root = ref<HTMLElement>()
const drafts = ref<Record<string, string>>({})

const pending = computed(() => (props.item.questions ?? []).filter((question) => !question.selected?.trim()))

function isOtherAnswer(question: TriageQuestion): boolean {
  return question.selected !== undefined && !question.options.includes(question.selected)
}

function otherText(question: TriageQuestion): string {
  return drafts.value[question.id] ?? (question.selected === OTHER_OPTION ? '' : (question.selected ?? ''))
}

function saveOther(question: TriageQuestion): void {
  const text = otherText(question).trim()
  if (text !== '') itemQuestions.answer(props.item.id, question.id, text)
}

// Com texto livre já salvo, "Outro…" só leva o foco ao campo; regravar o marcador apagaria a resposta.
function pickOption(question: TriageQuestion, option: string): void {
  if (option === OTHER_OPTION && isOtherAnswer(question)) {
    root.value?.querySelector<HTMLInputElement>(`input[data-other-for="${CSS.escape(question.id)}"]`)?.focus()
    return
  }
  itemQuestions.answer(props.item.id, question.id, option)
}

// O change do campo pode chegar depois do fechamento do modal: quem fecha salva os rascunhos antes.
function saveDrafts(): void {
  props.item.questions?.filter(isOtherAnswer).forEach(saveOther)
}

defineExpose({ saveDrafts })
</script>

<template>
  <section v-if="pending.length" ref="root" class="flex flex-col gap-3">
    <h3 :class="SECTION_HEADING_CLASSES">{{ QUESTIONS_TITLE(leader) }}</h3>
    <div v-for="question in pending" :key="question.id" class="flex flex-col gap-1.5">
      <MarkdownText :text="question.text" tasks github-html class="text-control text-ink" />
      <MarkdownText v-if="question.detail" :text="question.detail" github-html />
      <div class="flex flex-wrap gap-1.5">
        <UiChip
          v-for="option in [...question.options, OTHER_OPTION]"
          :key="option"
          :label="option"
          :selected="question.selected === option || (option === OTHER_OPTION && isOtherAnswer(question))"
          @press="pickOption(question, option)"
        />
      </div>
      <input
        v-if="isOtherAnswer(question)"
        :data-other-for="question.id"
        :value="otherText(question)"
        :aria-label="OTHER_INPUT_LABEL"
        :placeholder="OTHER_PLACEHOLDER(leader)"
        :class="TEXT_INPUT_CLASSES"
        @input="drafts[question.id] = ($event.target as HTMLInputElement).value"
        @change="saveOther(question)"
      />
    </div>
  </section>
</template>
