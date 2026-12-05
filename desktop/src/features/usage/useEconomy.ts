import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { onEvent } from '../team/eventRegistry'
import { t } from '../../i18n'
import { saveSetting } from '../settings/settingsApi'
import { useBalloons } from '../balloon/useBalloons'
import type { VokiaEconomyLevelChanged } from '../team/events'
import { fetchEconomy, saveEconomyLevel, type EconomyAuto, type EconomyLevel } from './economyApi'

export const ECONOMY_AUTO_SETTING_KEY = 'economy_auto'
export const ECONOMY_LEVELS: readonly EconomyLevel[] = ['normal', 'economic']
export const ECONOMY_AUTO_MODES: readonly EconomyAuto[] = ['ask', 'on', 'off']
const AUTO_NOTICE_ID = 'economy-auto'

// O nível vale para o app inteiro e o backend é a fonte da verdade: o evento atualiza qualquer origem da mudança.
export const useEconomy = defineStore('economy', () => {
  const balloons = useBalloons()
  const level = ref<EconomyLevel>('normal')
  const auto = ref<EconomyAuto>('ask')
  const engagedByAuto = ref(false)
  const error = ref<string | null>(null)
  const economic = computed(() => level.value === 'economic')

  async function load(): Promise<void> {
    try {
      const status = await fetchEconomy()
      level.value = status.level
      auto.value = status.auto
      engagedByAuto.value = status.engagedByAuto
      error.value = null
    } catch (failure) {
      error.value = t('economy.readError', { error: String(failure) })
    }
  }

  async function setLevel(next: EconomyLevel): Promise<void> {
    try {
      const status = await saveEconomyLevel(next)
      level.value = status.level
      engagedByAuto.value = status.engagedByAuto
      error.value = null
    } catch (failure) {
      error.value = t('economy.saveError', { error: String(failure) })
    }
  }

  async function setAuto(next: EconomyAuto): Promise<void> {
    const previous = auto.value
    auto.value = next
    try {
      await saveSetting(ECONOMY_AUTO_SETTING_KEY, next)
      error.value = null
    } catch (failure) {
      auto.value = previous
      error.value = t('economy.saveError', { error: String(failure) })
    }
  }

  function apply(event: VokiaEconomyLevelChanged): void {
    level.value = event.level
    engagedByAuto.value = event.auto && event.level === 'economic'
    if (!event.auto) return
    const key = event.level === 'economic' ? 'economy.autoOnNotice' : 'economy.autoOffNotice'
    balloons.replace(AUTO_NOTICE_ID, noticeOf(key)) || balloons.enqueue(noticeOf(key))
  }

  function noticeOf(key: string) {
    return {
      id: AUTO_NOTICE_ID,
      kind: 'alert' as const,
      source: 'uso do plano' as const,
      title: t(`${key}Title`),
      text: t(`${key}Text`),
      actions: [{ id: 'ok', label: t('economy.noticeOk') }],
    }
  }

  return { level, auto, engagedByAuto, error, economic, load, setLevel, setAuto, apply }
})

export function registerEconomyEvents(): void {
  onEvent('economy-level-changed', (event) => useEconomy().apply(event))
}
