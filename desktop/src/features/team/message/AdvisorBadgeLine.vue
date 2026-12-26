<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import AgentPortrait from '../AgentPortrait.vue'
import type { VokiaMessage } from '../events'

interface ParticipationInfo {
  agent: 'advisor' | 'review'
  label: string
  summary: string
}

const props = defineProps<{ message: VokiaMessage }>()
const expanded = ref(false)
const { t } = useI18n()

function cleanSummary(raw: string): string {
  return raw
    .replace(/\s+/g, ' ')
    .replace(/^#(?:veredito|verdict)\s+/i, '')
    .trim()
}

const participation = computed<ParticipationInfo | null>(() => {
  const msg = props.message
  if (msg.from === 'user' || msg.from === 'advisor') return null

  const tools = msg.activity?.tools ?? []
  for (const tool of tools) {
    const name = tool.name.toLowerCase()
    const rawDetail = tool.result || (typeof tool.detail === 'string' ? tool.detail : '')
    if (name.includes('advisor') || name.includes('consult')) {
      const detail = cleanSummary(rawDetail)
      return {
        agent: 'advisor',
        label: 'Advisor',
        summary: detail || t('advisor.badge.consulted'),
      }
    }
    if (name.includes('review') || name.includes('revis')) {
      const detail = cleanSummary(rawDetail)
      return {
        agent: 'review',
        label: t('advisor.badge.reviewLabel'),
        summary: detail || t('advisor.badge.reviewed'),
      }
    }
  }

  const thinking = msg.activity?.thinkingText ?? ''
  const verdictMatch = thinking.match(/#(?:veredito|verdict)\s+([^\n]+)/i)
  if (verdictMatch?.[1]) {
    return {
      agent: 'advisor',
      label: 'Advisor',
      summary: cleanSummary(verdictMatch[1]),
    }
  }

  if (/advisor consultado|advisor reviewed|advisor aprovou|advisor devolveu/i.test(thinking)) {
    return {
      agent: 'advisor',
      label: 'Advisor',
      summary: t('advisor.badge.participated'),
    }
  }

  return null
})
</script>

<template>
  <button
    v-if="participation"
    type="button"
    :title="participation.summary"
    class="group/adv mb-0.5 flex max-w-full cursor-pointer items-center gap-1.5 text-left text-tiny leading-tight text-muted transition-colors hover:text-ink"
    data-testid="message-advisor-badge"
    @click="expanded = !expanded"
  >
    <AgentPortrait :who="participation.agent === 'advisor' ? 'advisor' : 'ember'" :size="14" class="shrink-0 opacity-90" />
    <span class="shrink-0 font-semibold text-ink/85">{{ participation.label }}</span>
    <span
      class="min-w-0 text-faint group-hover/adv:text-muted"
      :class="expanded ? 'whitespace-pre-wrap break-words' : 'truncate'"
    >
      · {{ participation.summary }}
    </span>
  </button>
</template>
