import { beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope, nextTick } from 'vue'
import { useTenantOverview } from '@/composables/useTenantOverview'
import * as api from '@/api/overview'
import type { TenantOverview } from '@/types/overview'

vi.mock('@/api/overview', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/api/overview')>()),
  getTenantOverview: vi.fn(),
}))

const overview: TenantOverview = {
  tenant_id: '1001',
  code: 'test-tenant',
  name: '测试租户',
  status: 'active',
  created_at: '2026-12-31T00:00:00Z',
  updated_at: '2027-01-01T08:30:00Z',
  runtime_seconds: 90061,
  member_count: 12,
  active_member_count: 9,
  disabled_member_count: 2,
  removed_member_count: 1,
  role_count: 4,
  active_role_count: 3,
  disabled_role_count: 1,
  system_role_count: 1,
  custom_role_count: 3,
  available_permission_count: 11,
  member_role_assignment_count: 7,
  role_permission_grant_count: 15,
}
const deferred = <T>() => {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((done) => {
    resolve = done
  })
  return { promise, resolve }
}
const setup = () => {
  const scope = effectScope()
  const state = scope.run(useTenantOverview)!
  return { scope, state }
}

beforeEach(() => {
  vi.clearAllMocks()
  vi.mocked(api.getTenantOverview).mockResolvedValue(overview)
})

describe('租户总览请求生命周期', () => {
  it('首次加载成功后写入总览并结束忙碌状态', async () => {
    const pending = deferred<TenantOverview>()
    vi.mocked(api.getTenantOverview).mockReturnValueOnce(pending.promise)
    const { scope, state } = setup()
    const task = state.load()
    expect(state.loading.value).toBe(true)
    expect(state.overview.value).toBeNull()
    expect(state.error.value).toBe('')
    pending.resolve(overview)
    await task
    expect(state.loading.value).toBe(false)
    expect(state.overview.value).toEqual(overview)
    expect(vi.mocked(api.getTenantOverview).mock.calls[0]![0]).toBeInstanceOf(AbortSignal)
    scope.stop()
  })

  it('刷新期间保留旧总览，成功后替换为新结果', async () => {
    const { scope, state } = setup()
    await state.load()
    expect(state.overview.value).toEqual(overview)
    const pending = deferred<TenantOverview>()
    vi.mocked(api.getTenantOverview).mockReturnValueOnce(pending.promise)
    const task = state.load()
    expect(state.loading.value).toBe(true)
    expect(state.overview.value).toEqual(overview)
    expect(state.error.value).toBe('')
    const latest = { ...overview, name: '最新租户' }
    pending.resolve(latest)
    await task
    expect(state.loading.value).toBe(false)
    expect(state.overview.value).toEqual(latest)
    scope.stop()
  })

  it('重置后清空旧总览与错误', async () => {
    const { scope, state } = setup()
    await state.load()
    state.reset()
    expect(state.overview.value).toBeNull()
    expect(state.error.value).toBe('')
    scope.stop()
  })

  it('新请求取消旧请求，迟到结果不覆盖最新总览', async () => {
    const first = deferred<TenantOverview>()
    const second = deferred<TenantOverview>()
    vi.mocked(api.getTenantOverview)
      .mockReturnValueOnce(first.promise)
      .mockReturnValueOnce(second.promise)
    const { scope, state } = setup()
    const firstTask = state.load()
    const firstSignal = vi.mocked(api.getTenantOverview).mock.calls[0]![0]!
    const secondTask = state.load()
    expect(firstSignal.aborted).toBe(true)
    const latest = { ...overview, tenant_id: '1002', name: '新租户' }
    second.resolve(latest)
    await secondTask
    first.resolve(overview)
    await firstTask
    await nextTick()
    expect(state.overview.value).toEqual(latest)
    expect(state.loading.value).toBe(false)
    scope.stop()
  })

  it('失败显示简短错误，重试成功后清除错误并恢复卡片数据', async () => {
    vi.mocked(api.getTenantOverview).mockRejectedValueOnce({ status: 403 })
    const { scope, state } = setup()
    await state.load()
    expect(state.overview.value).toBeNull()
    expect(state.error.value).toContain('没有查看租户总览的权限')
    expect(state.loading.value).toBe(false)
    await state.load()
    expect(state.error.value).toBe('')
    expect(state.overview.value).toEqual(overview)
    scope.stop()
  })

  it('作用域销毁后取消请求并忽略迟到响应', async () => {
    const pending = deferred<TenantOverview>()
    vi.mocked(api.getTenantOverview).mockReturnValueOnce(pending.promise)
    const { scope, state } = setup()
    const task = state.load()
    const signal = vi.mocked(api.getTenantOverview).mock.calls[0]![0]!
    scope.stop()
    expect(signal.aborted).toBe(true)
    pending.resolve(overview)
    await task
    await nextTick()
    expect(state.overview.value).toBeNull()
    expect(state.error.value).toBe('')
  })
})
