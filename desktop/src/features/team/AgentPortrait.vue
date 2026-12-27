<script setup lang="ts">
import { computed } from 'vue'
import type { AvatarExpression } from '../identities/avatarProfiles'
import ProviderAvatar from '../providers/ProviderAvatar.vue'
import { agentArt } from './agentArt'
import { emotionToExpression } from './agentEmotion'
import { DEFAULT_PORTRAIT_SIZE } from './portraitArt'
import { useAgentEmotion } from './useAgentEmotion'
import { useRoster } from './useRoster'

const props = withDefaults(
  defineProps<{
    who: string
    size?: number
    live?: boolean
    animated?: boolean
    emotion?: AvatarExpression
  }>(),
  {
    size: DEFAULT_PORTRAIT_SIZE,
    live: false,
    animated: false,
  },
)

const roster = useRoster()
const provider = computed(() => roster.directProviderOf(props.who))
// Evita instanciar watchers e timers quando o retrato é estático.
const liveEmotion = props.live ? useAgentEmotion(() => props.who) : null

const resolvedEmotion = computed(() => {
  if (props.emotion !== undefined) return props.emotion
  if (liveEmotion !== null) return liveEmotion.value
  return 'base'
})

const art = computed(() => {
  if (props.emotion !== undefined) return agentArt(props.who, props.emotion)
  if (liveEmotion !== null) {
    return liveEmotion.value === 'base' ? agentArt(props.who) : agentArt(props.who, emotionToExpression(liveEmotion.value, 'feliz'))
  }
  return agentArt(props.who)
})
const label = computed(() => {
  const name = roster.profileOf(props.who)?.name ?? provider.value?.label
  return `Avatar de ${name ?? `${props.who.charAt(0).toUpperCase()}${props.who.slice(1)}`}`
})
</script>

<template>
  <ProviderAvatar v-if="provider" :provider-id="provider.id" :label="provider.label" :size="size" role="img" :aria-label="label" />
  <svg
    v-else
    :width="size"
    :height="size"
    viewBox="0 0 64 64"
    role="img"
    :aria-label="label"
    :data-drop-animated="animated ? 'true' : undefined"
    :data-drop-emotion="animated ? resolvedEmotion : undefined"
  >
    <g v-html="art" />
  </svg>
</template>
