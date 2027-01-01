import { onScopeDispose, readonly, ref, watch } from 'vue'
import type { Ref } from 'vue'

export const LOADING_DELAY = 200
export const LOADING_MIN_DURATION = 300

export const useDelayedLoading = (
  loading: Ref<boolean>,
  delay = LOADING_DELAY,
  minDuration = LOADING_MIN_DURATION,
) => {
  const visible = ref(false)
  let showTimer: ReturnType<typeof setTimeout> | undefined
  let hideTimer: ReturnType<typeof setTimeout> | undefined
  let shownAt = 0

  const cancelShow = () => {
    if (showTimer === undefined) return
    clearTimeout(showTimer)
    showTimer = undefined
  }
  const cancelHide = () => {
    if (hideTimer === undefined) return
    clearTimeout(hideTimer)
    hideTimer = undefined
  }

  watch(
    loading,
    (pending) => {
      if (pending) {
        cancelHide()
        if (visible.value || showTimer !== undefined) return
        showTimer = setTimeout(() => {
          showTimer = undefined
          if (!loading.value) return
          shownAt = Date.now()
          visible.value = true
        }, delay)
        return
      }
      cancelShow()
      if (!visible.value) return
      const remaining = minDuration - (Date.now() - shownAt)
      if (remaining <= 0) {
        visible.value = false
        return
      }
      if (hideTimer === undefined) {
        hideTimer = setTimeout(() => {
          hideTimer = undefined
          if (!loading.value) visible.value = false
        }, remaining)
      }
    },
    { immediate: true },
  )

  onScopeDispose(() => {
    cancelShow()
    cancelHide()
    visible.value = false
  })

  return readonly(visible)
}
