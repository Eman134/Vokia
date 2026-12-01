<script setup lang="ts">
import { computed } from 'vue'
import type { AvatarExpression } from '../identities/avatarProfiles'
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
  const profile = roster.profileOf(props.who)
  return `Avatar de ${profile?.name ?? `${props.who.charAt(0).toUpperCase()}${props.who.slice(1)}`}`
})
</script>

<template>
  <svg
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
