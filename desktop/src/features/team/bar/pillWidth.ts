const COMPACT_WIDTH_CLASS = 'w-fit max-w-[min(26rem,100%)]'
const EXPANDED_WIDTH_CLASS = 'w-full max-w-[min(var(--container-bar),100%)]'
const CONTENT_WIDTH_CLASS = 'w-fit max-w-full'
const VOICE_CALL_WIDTH_CLASS = 'w-fit min-w-[min(22rem,100%)] max-w-[min(34rem,100%)]'

export interface PillWidthState {
  voiceCall: boolean
  ultraExpanded: boolean
  conversationPage: boolean
  expanded: boolean
  pillExpanded: boolean
  flowActive: boolean
}

export function pillWidthClassOf(state: PillWidthState): string {
  if (state.voiceCall) return VOICE_CALL_WIDTH_CLASS
  if (state.ultraExpanded) return EXPANDED_WIDTH_CLASS
  if (state.conversationPage && state.expanded && !state.flowActive) return CONTENT_WIDTH_CLASS
  if (!state.conversationPage && state.pillExpanded) return EXPANDED_WIDTH_CLASS
  return state.flowActive ? CONTENT_WIDTH_CLASS : COMPACT_WIDTH_CLASS
}
