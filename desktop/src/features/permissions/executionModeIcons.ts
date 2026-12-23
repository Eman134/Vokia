import type { Component } from 'vue'
import { ClipboardList, Hand, ShieldCheck, Zap } from 'lucide-vue-next'
import type { ExecutionMode } from './executionModes'

export const EXECUTION_MODE_ICONS: Record<ExecutionMode, Component> = {
  planejamento: ClipboardList,
  manual: Hand,
  auto: ShieldCheck,
  bypass: Zap,
}
