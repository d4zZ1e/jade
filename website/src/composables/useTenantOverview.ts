import { onScopeDispose, ref } from 'vue'
import axios from 'axios'
import { getTenantOverview, overviewErrorMessage } from '@/api/overview'
import type { TenantOverview } from '@/types/overview'

export const useTenantOverview = () => {
  const overview = ref<TenantOverview | null>(null)
  const loading = ref(false)
  const error = ref('')
  let controller: AbortController | undefined
  let disposed = false

  const load = async (): Promise<void> => {
    controller?.abort()
    const next = new AbortController()
    controller = next
    loading.value = true
    error.value = ''
    overview.value = null
    try {
      const result = await getTenantOverview(next.signal)
      if (disposed || next.signal.aborted) return
      overview.value = result
    } catch (cause) {
      if (!disposed && !next.signal.aborted && !axios.isCancel(cause))
        error.value = overviewErrorMessage(cause)
    } finally {
      if (!disposed && controller === next) loading.value = false
    }
  }

  onScopeDispose(() => {
    disposed = true
    controller?.abort()
  })

  return { overview, loading, error, load }
}
