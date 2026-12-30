import { afterEach, describe, expect, it, vi } from 'vitest'
import { effectScope } from 'vue'
import { useDemoRecords } from '@/composables/useDemoRecords'
import * as service from '@/mocks/records'
import type { DemoRecord } from '@/types/demo-record'

afterEach(() => {
  vi.useRealTimers()
})

describe('异步数据场景', () => {
  it('覆盖正常、空、失败和重试恢复', async () => {
    vi.useFakeTimers()
    const scope = effectScope()
    const demo = scope.run(useDemoRecords)!
    for (const scenario of ['normal', 'empty', 'error'] as const) {
      const task = demo.load(scenario)
      expect(demo.status.value).toBe('loading')
      await vi.advanceTimersByTimeAsync(600)
      await task
      expect(demo.status.value).toBe(scenario === 'error' ? 'error' : 'success')
      expect(demo.records.value).toHaveLength(scenario === 'normal' ? 3 : 0)
    }
    const task = demo.retry()
    await vi.advanceTimersByTimeAsync(600)
    await task
    expect(demo.scenario.value).toBe('normal')
    expect(demo.records.value).toHaveLength(3)
    scope.stop()
  })
  it('即使旧服务忽略取消，迟到结果也不覆盖新场景', async () => {
    let completeOld: ((records: DemoRecord[]) => void) | undefined
    const oldResult = new Promise<DemoRecord[]>((resolve) => {
      completeOld = resolve
    })
    vi.spyOn(service, 'loadRecords').mockImplementation((scenario) =>
      scenario === 'normal' ? oldResult : Promise.resolve([]),
    )
    const scope = effectScope()
    const demo = scope.run(useDemoRecords)!
    const old = demo.load('normal')
    await demo.load('empty')
    completeOld!([{ id: 'old', name: '过期', status: '已完成', updatedAt: '2026-01-01' }])
    await old
    expect(demo.records.value).toEqual([])
    expect(demo.scenario.value).toBe('empty')
    scope.stop()
  })
  it('卸载取消请求并清理计时器', async () => {
    vi.useFakeTimers()
    const scope = effectScope()
    const demo = scope.run(useDemoRecords)!
    const task = demo.load()
    scope.stop()
    await task
    expect(demo.records.value).toEqual([])
    expect(demo.status.value).toBe('idle')
    expect(vi.getTimerCount()).toBe(0)
  })
})
