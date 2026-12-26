import { computed } from 'vue'
import { useBalloons } from '../../balloon/useBalloons'
import { useDecisions } from '../../decisions/useDecisions'
import { useBtw } from './useBtw'
import { useVoiceCallStore } from './voiceCall/useVoiceCallStore'

/** Diz se há aviso, /btw, painel de decisões ou chamada ocupando o espaço acima da barra. */
export function useBarPopups() {
  const balloons = useBalloons()
  const btw = useBtw()
  const decisions = useDecisions()
  const call = useVoiceCallStore()
  const popupOpen = computed(
    () => balloons.items.length > 0 || btw.session() !== null || decisions.open || call.target !== null,
  )
  return { popupOpen }
}
