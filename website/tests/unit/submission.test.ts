import { afterEach, describe, expect, it, vi } from 'vitest'
import { effectScope } from 'vue'
import { useProfileSubmission } from '@/composables/useProfileSubmission'
import * as service from '@/mocks/profile'

afterEach(() => {
  vi.useRealTimers()
})

describe('异步提交生命周期', () => {
  it('待处理期间防重复，只提交一次并保留输入', async () => {
    vi.useFakeTimers()
    const spy = vi.spyOn(service, 'submitProfile')
    const scope = effectScope()
    const submission = scope.run(useProfileSubmission)!
    const input = { name: '  Jade  ', email: 'jade@example.com' }
    const first = submission.submit(input)
    expect(submission.pending.value).toBe(true)
    expect(await submission.submit(input)).toBe(false)
    expect(spy).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(600)
    expect(await first).toBe(true)
    expect(submission.result.value).toContain('示例提交成功')
    expect(submission.pending.value).toBe(false)
    expect(input.name).toBe('  Jade  ')
    scope.stop()
  })
  it('离开时取消，完成结果不泄漏且清理定时器', async () => {
    vi.useFakeTimers()
    const scope = effectScope()
    const submission = scope.run(useProfileSubmission)!
    const task = submission.submit({ name: 'Jade', email: 'jade@example.com' })
    scope.stop()
    await vi.advanceTimersByTimeAsync(600)
    expect(await task).toBe(false)
    expect(submission.result.value).toBe('')
    expect(submission.pending.value).toBe(false)
    expect(vi.getTimerCount()).toBe(0)
  })
})
