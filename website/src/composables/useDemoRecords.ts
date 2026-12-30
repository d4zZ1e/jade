import { onScopeDispose, ref } from 'vue'
import { loadRecords } from '@/mocks/records'
import type { DemoRecord, DemoScenario } from '@/types/demo-record'

export const useDemoRecords = () => {
  const scenario = ref<DemoScenario>('normal')
  const status = ref<'idle' | 'loading' | 'success' | 'error'>('idle')
  const records = ref<DemoRecord[]>([])
  const error = ref('')
  let controller: AbortController | undefined
  let requestId = 0
  const cancel = () => {
    requestId += 1
    controller?.abort()
    controller = undefined
    status.value = 'idle'
  }
  const load = async (next: DemoScenario = scenario.value): Promise<void> => {
    const currentId = ++requestId
    controller?.abort()
    const current = new AbortController()
    controller = current
    scenario.value = next
    status.value = 'loading'
    records.value = []
    error.value = ''
    try {
      const result = await loadRecords(next, current.signal)
      if (currentId !== requestId) return
      records.value = result
      status.value = 'success'
    } catch (cause) {
      if (currentId !== requestId || current.signal.aborted) return
      status.value = 'error'
      error.value = cause instanceof Error ? cause.message : '加载未完成，请重试。'
    } finally {
      if (currentId === requestId) controller = undefined
    }
  }
  const retry = () => load('normal')
  onScopeDispose(cancel)
  return { scenario, status, records, error, load, retry, cancel }
}
