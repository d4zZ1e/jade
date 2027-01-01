import { beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope, nextTick } from 'vue'
import { useTenants } from '@/composables/useTenants'
import * as api from '@/api/tenants'
import type { Tenant } from '@/types/tenant'

vi.mock('@/api/tenants', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/api/tenants')>()),
  listTenants: vi.fn(),
  getTenant: vi.fn(),
  createTenant: vi.fn(),
  updateTenant: vi.fn(),
}))
const tenant: Tenant = {
  id: '9223372036854775807',
  code: 'acme',
  name: '测试租户',
  status: 'active',
  created_at: '2026-12-31T00:00:00Z',
  updated_at: '2026-12-31T00:00:00Z',
}
const result = (items = [tenant], total = 1, page = 1) => ({
  items,
  pagination: { page, page_size: 20, total, total_pages: Math.ceil(total / 20), has_next: false },
})
const deferred = <T>() => {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((done) => {
    resolve = done
  })
  return { promise, resolve }
}
const setup = () => {
  const scope = effectScope()
  const state = scope.run(useTenants)!
  return { scope, state }
}
beforeEach(() => {
  vi.clearAllMocks()
  vi.mocked(api.listTenants).mockResolvedValue(result())
  vi.mocked(api.getTenant).mockResolvedValue(tenant)
  vi.mocked(api.createTenant).mockResolvedValue(tenant)
  vi.mocked(api.updateTenant).mockResolvedValue(tenant)
})

describe('租户请求生命周期', () => {
  it('旧请求被取消且延迟结果不覆盖最新筛选', async () => {
    const first = deferred<ReturnType<typeof result>>()
    vi.mocked(api.listTenants).mockReturnValueOnce(first.promise)
    const { scope, state } = setup()
    const signal = vi.mocked(api.listTenants).mock.calls[0]![1]!
    state.setStatus('disabled')
    await vi.waitFor(() => expect(state.items.value).toEqual([tenant]))
    expect(signal.aborted).toBe(true)
    first.resolve(result([{ ...tenant, name: '过期结果' }]))
    await nextTick()
    expect(state.items.value[0]?.name).toBe('测试租户')
    scope.stop()
  })
  it('刷新期间保留旧列表，成功后替换为新结果', async () => {
    const { scope, state } = setup()
    await vi.waitFor(() => expect(state.items.value).toEqual([tenant]))
    const pending = deferred<ReturnType<typeof result>>()
    vi.mocked(api.listTenants).mockReturnValueOnce(pending.promise)
    const task = state.load()
    expect(state.loading.value).toBe(true)
    expect(state.items.value).toEqual([tenant])
    const latest = { ...tenant, name: '最新租户' }
    pending.resolve(result([latest]))
    await task
    expect(state.loading.value).toBe(false)
    expect(state.items.value).toEqual([latest])
    scope.stop()
  })
  it('状态与每页数变化回到首页并合并为一次查询，保留默认排序', async () => {
    const { scope, state } = setup()
    await vi.waitFor(() => expect(state.loading.value).toBe(false))
    state.query.page = 3
    state.setPageSize(50)
    state.setStatus('active')
    await vi.waitFor(() => expect(api.listTenants).toHaveBeenCalledTimes(2))
    expect(vi.mocked(api.listTenants).mock.calls[1]![0]).toEqual({
      page: 1,
      page_size: 50,
      sort: '-created_at',
      status: 'active',
    })
    scope.stop()
  })
  it('页码越界回退至有效页', async () => {
    const { scope, state } = setup()
    await nextTick()
    vi.mocked(api.listTenants)
      .mockResolvedValueOnce(result([], 21, 3))
      .mockResolvedValueOnce(result([tenant], 21, 2))
    state.query.page = 3
    await vi.waitFor(() => expect(state.query.page).toBe(2))
    await vi.waitFor(() => expect(state.items.value).toEqual([tenant]))
    expect(vi.mocked(api.listTenants).mock.calls.at(-1)![0].page).toBe(2)
    scope.stop()
  })
  it('列表失败与空数据不同，重试可恢复', async () => {
    vi.mocked(api.listTenants).mockRejectedValueOnce({ status: 403 })
    const { scope, state } = setup()
    await vi.waitFor(() => expect(state.error.value).toContain('权限'))
    expect(state.pagination.value).toBeNull()
    await state.load()
    expect(state.error.value).toBe('')
    expect(state.items.value).toEqual([tenant])
    scope.stop()
  })
  it('详情关闭或切换后旧结果不得回写', async () => {
    const detail = deferred<Tenant>()
    vi.mocked(api.getTenant).mockReturnValueOnce(detail.promise)
    const { scope, state } = setup()
    state.openEditor(tenant)
    state.closeEditor()
    state.openEditor()
    detail.resolve(tenant)
    await nextTick()
    expect(state.editingTenant.value).toBeNull()
    expect(state.editingId.value).toBeNull()
    scope.stop()
  })
  it('详情失败允许重试，未加载完成不能提交', async () => {
    vi.mocked(api.getTenant).mockRejectedValueOnce({ status: 404 })
    const { scope, state } = setup()
    state.openEditor(tenant)
    expect(await state.saveTenant({ code: 'x', name: '新名称' })).toBe(false)
    await vi.waitFor(() => expect(state.detailError.value).toContain('不存在'))
    await state.loadDetail()
    expect(state.editingTenant.value).toEqual(tenant)
    scope.stop()
  })
  it('提交互斥，失败保留弹窗并允许修正后重试', async () => {
    const pending = deferred<Tenant>()
    vi.mocked(api.createTenant).mockReturnValueOnce(pending.promise)
    const { scope, state } = setup()
    state.openEditor()
    const first = state.saveTenant({ code: 'acme', name: '测试租户' })
    expect(await state.saveTenant({ code: 'acme', name: '测试租户' })).toBe(false)
    state.closeEditor()
    expect(state.editorOpen.value).toBe(true)
    pending.resolve(tenant)
    expect(await first).toBe(true)
    expect(api.createTenant).toHaveBeenCalledOnce()
    expect(state.editorOpen.value).toBe(false)
    state.openEditor()
    vi.mocked(api.createTenant).mockRejectedValueOnce({ code: 'TENANT.CODE_CONFLICT' })
    expect(await state.saveTenant({ code: 'acme', name: '测试租户' })).toBe(false)
    expect(state.codeConflict.value).toBe(true)
    expect(state.editorOpen.value).toBe(true)
    expect(await state.saveTenant({ code: 'other', name: '测试租户' })).toBe(true)
    scope.stop()
  })
  it('写入成功后列表失败不能被显示为提交失败', async () => {
    const { scope, state } = setup()
    await nextTick()
    state.openEditor()
    vi.mocked(api.listTenants).mockRejectedValueOnce({ status: 500 })
    expect(await state.saveTenant({ code: 'acme', name: '测试租户' })).toBe(true)
    expect(state.success.value).toContain('已创建')
    expect(state.error.value).toContain('暂不可用')
    expect(state.mutationError.value).toBe('')
    scope.stop()
  })
  it('编辑仅发送名称，启停仅发送状态，取消不发送', async () => {
    const { scope, state } = setup()
    state.openEditor(tenant)
    await vi.waitFor(() => expect(state.editingTenant.value).toEqual(tenant))
    await state.saveTenant({ code: 'not-writable', name: '新名称' })
    expect(api.updateTenant).toHaveBeenLastCalledWith(
      tenant.id,
      { name: '新名称' },
      expect.any(AbortSignal),
    )
    state.openStatus(tenant)
    state.closeStatus()
    expect(await state.confirmStatus()).toBe(false)
    state.openStatus(tenant)
    await state.confirmStatus()
    expect(api.updateTenant).toHaveBeenLastCalledWith(
      tenant.id,
      { status: 'disabled' },
      expect.any(AbortSignal),
    )
    scope.stop()
  })
  it('卸载取消所有请求，延迟写入没有通知或刷新副作用', async () => {
    const pending = deferred<Tenant>()
    vi.mocked(api.createTenant).mockReturnValueOnce(pending.promise)
    const { scope, state } = setup()
    state.openEditor()
    const task = state.saveTenant({ code: 'acme', name: '测试租户' })
    const signal = vi.mocked(api.createTenant).mock.calls[0]![1]!
    scope.stop()
    expect(signal.aborted).toBe(true)
    pending.resolve(tenant)
    expect(await task).toBe(false)
    expect(state.success.value).toBe('')
    expect(api.listTenants).toHaveBeenCalledOnce()
  })
})
