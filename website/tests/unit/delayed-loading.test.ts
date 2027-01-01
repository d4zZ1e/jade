import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope, nextTick, ref } from 'vue'
import {
  LOADING_DELAY,
  LOADING_MIN_DURATION,
  useDelayedLoading,
} from '@/composables/useDelayedLoading'

const setup = (initial = false) => {
  const loading = ref(initial)
  const scope = effectScope()
  const visible = scope.run(() => useDelayedLoading(loading))!
  return { loading, visible, scope }
}

beforeEach(() => {
  vi.useFakeTimers()
})
afterEach(() => {
  vi.useRealTimers()
})

describe('延迟加载状态', () => {
  it('快速完成时从不展示加载状态', async () => {
    const { loading, visible, scope } = setup()
    loading.value = true
    await nextTick()
    expect(visible.value).toBe(false)
    await vi.advanceTimersByTimeAsync(LOADING_DELAY - 1)
    expect(visible.value).toBe(false)
    loading.value = false
    await vi.advanceTimersByTimeAsync(LOADING_DELAY)
    expect(visible.value).toBe(false)
    scope.stop()
  })

  it('超过延迟仍未完成才展示加载状态', async () => {
    const { loading, visible, scope } = setup()
    loading.value = true
    await nextTick()
    await vi.advanceTimersByTimeAsync(LOADING_DELAY)
    expect(visible.value).toBe(true)
    loading.value = false
    await nextTick()
    scope.stop()
  })

  it('加载状态展示后至少保留最短时长再隐藏', async () => {
    const { loading, visible, scope } = setup()
    loading.value = true
    await nextTick()
    await vi.advanceTimersByTimeAsync(LOADING_DELAY)
    expect(visible.value).toBe(true)
    loading.value = false
    await nextTick()
    expect(visible.value).toBe(true)
    await vi.advanceTimersByTimeAsync(LOADING_MIN_DURATION - 1)
    expect(visible.value).toBe(true)
    await vi.advanceTimersByTimeAsync(1)
    expect(visible.value).toBe(false)
    scope.stop()
  })

  it('最短时长内再次发起请求时保持连续展示', async () => {
    const { loading, visible, scope } = setup()
    loading.value = true
    await nextTick()
    await vi.advanceTimersByTimeAsync(LOADING_DELAY)
    loading.value = false
    await nextTick()
    loading.value = true
    await nextTick()
    await vi.advanceTimersByTimeAsync(LOADING_MIN_DURATION + LOADING_DELAY)
    expect(visible.value).toBe(true)
    loading.value = false
    await nextTick()
    expect(visible.value).toBe(false)
    scope.stop()
  })

  it('初始即为加载中时同样延迟展示', async () => {
    const { visible, scope } = setup(true)
    expect(visible.value).toBe(false)
    await vi.advanceTimersByTimeAsync(LOADING_DELAY)
    expect(visible.value).toBe(true)
    scope.stop()
  })

  it('作用域销毁时清理定时器并不再展示', async () => {
    const { loading, visible, scope } = setup()
    loading.value = true
    await nextTick()
    scope.stop()
    await vi.advanceTimersByTimeAsync(LOADING_DELAY + LOADING_MIN_DURATION)
    expect(visible.value).toBe(false)
  })
})
