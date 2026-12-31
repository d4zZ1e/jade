import { beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope, nextTick } from 'vue'
import { useRoles } from '@/composables/useRoles'
import * as api from '@/api/roles'
import type { Role } from '@/types/role'

vi.mock('@/api/roles', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/api/roles')>()),
  listRoles: vi.fn(),
  getRole: vi.fn(),
  createRole: vi.fn(),
  updateRole: vi.fn(),
  deleteRole: vi.fn(),
}))
const role: Role = {
  id: '9223372036854775807',
  tenant_id: null,
  code: 'platform.auditor',
  name: '平台审计员',
  description: '只读审计平台配置',
  status: 'active',
  is_system: false,
  created_at: '2026-12-31T00:00:00Z',
  updated_at: '2026-12-31T00:00:00Z',
  version: 3,
}
const systemRole: Role = {
  ...role,
  id: '9223372036854775806',
  code: 'platform_admin',
  name: '平台管理员',
  is_system: true,
  version: 1,
}
const result = (items = [role], total = 1, page = 1) => ({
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
  const state = scope.run(useRoles)!
  return { scope, state }
}
beforeEach(() => {
  vi.clearAllMocks()
  vi.mocked(api.listRoles).mockResolvedValue(result())
  vi.mocked(api.getRole).mockResolvedValue(role)
  vi.mocked(api.createRole).mockResolvedValue(role)
  vi.mocked(api.updateRole).mockResolvedValue(role)
  vi.mocked(api.deleteRole).mockResolvedValue(undefined)
})

describe('角色请求生命周期', () => {
  it('旧请求被取消且延迟结果不覆盖最新筛选', async () => {
    const first = deferred<ReturnType<typeof result>>()
    vi.mocked(api.listRoles).mockReturnValueOnce(first.promise)
    const { scope, state } = setup()
    const signal = vi.mocked(api.listRoles).mock.calls[0]![1]!
    state.setStatus('disabled')
    await vi.waitFor(() => expect(state.items.value).toEqual([role]))
    expect(signal.aborted).toBe(true)
    first.resolve(result([{ ...role, name: '过期结果' }]))
    await nextTick()
    expect(state.items.value[0]?.name).toBe('平台审计员')
    scope.stop()
  })
  it('状态与每页数变化回到首页并合并为一次查询，保留默认排序', async () => {
    const { scope, state } = setup()
    await vi.waitFor(() => expect(state.loading.value).toBe(false))
    state.query.page = 3
    state.setPageSize(50)
    state.setStatus('active')
    await vi.waitFor(() => expect(api.listRoles).toHaveBeenCalledTimes(2))
    expect(vi.mocked(api.listRoles).mock.calls[1]![0]).toEqual({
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
    vi.mocked(api.listRoles)
      .mockResolvedValueOnce(result([], 21, 3))
      .mockResolvedValueOnce(result([role], 21, 2))
    state.query.page = 3
    await vi.waitFor(() => expect(state.query.page).toBe(2))
    await vi.waitFor(() => expect(state.items.value).toEqual([role]))
    expect(vi.mocked(api.listRoles).mock.calls.at(-1)![0].page).toBe(2)
    scope.stop()
  })
  it('列表失败与空数据不同，重试可恢复', async () => {
    vi.mocked(api.listRoles).mockRejectedValueOnce({ status: 403 })
    const { scope, state } = setup()
    await vi.waitFor(() => expect(state.error.value).toContain('权限'))
    expect(state.pagination.value).toBeNull()
    await state.load()
    expect(state.error.value).toBe('')
    expect(state.items.value).toEqual([role])
    scope.stop()
  })
  it('详情关闭或切换后旧结果不得回写', async () => {
    const detail = deferred<Role>()
    vi.mocked(api.getRole).mockReturnValueOnce(detail.promise)
    const { scope, state } = setup()
    state.openEditor(role)
    state.closeEditor()
    state.openEditor()
    detail.resolve(role)
    await nextTick()
    expect(state.editingRole.value).toBeNull()
    expect(state.editingId.value).toBeNull()
    scope.stop()
  })
  it('详情失败允许重试，未加载完成不能提交', async () => {
    vi.mocked(api.getRole).mockRejectedValueOnce({ status: 404 })
    const { scope, state } = setup()
    state.openEditor(role)
    expect(
      await state.saveRole({ code: 'platform.auditor', name: '平台审计员', description: '' }),
    ).toBe(false)
    await vi.waitFor(() => expect(state.detailError.value).toContain('不存在'))
    await state.loadDetail()
    expect(state.editingRole.value).toEqual(role)
    scope.stop()
  })
  it('提交互斥，编码冲突可区分并可在修正后重试', async () => {
    const pending = deferred<Role>()
    vi.mocked(api.createRole).mockReturnValueOnce(pending.promise)
    const { scope, state } = setup()
    state.openEditor()
    const input = { code: 'platform.auditor', name: '平台审计员', description: '' }
    const first = state.saveRole(input)
    expect(await state.saveRole(input)).toBe(false)
    state.closeEditor()
    expect(state.editorOpen.value).toBe(true)
    pending.resolve(role)
    expect(await first).toBe(true)
    expect(api.createRole).toHaveBeenCalledOnce()
    expect(state.editorOpen.value).toBe(false)
    state.openEditor()
    vi.mocked(api.createRole).mockRejectedValueOnce({ code: 'ROLE.CODE_CONFLICT' })
    expect(await state.saveRole(input)).toBe(false)
    expect(state.codeConflict.value).toBe(true)
    expect(state.editorOpen.value).toBe(true)
    expect(state.mutationError.value).toContain('编码已存在')
    expect(await state.saveRole({ ...input, code: 'platform.audit' })).toBe(true)
    expect(state.codeConflict.value).toBe(false)
    scope.stop()
  })
  it('写入成功后列表失败不能被显示为提交失败', async () => {
    const { scope, state } = setup()
    await nextTick()
    state.openEditor()
    vi.mocked(api.listRoles).mockRejectedValueOnce({ status: 500 })
    expect(await state.saveRole({ code: 'ops', name: '运维', description: '' })).toBe(true)
    expect(state.success.value).toContain('已创建')
    expect(state.error.value).toContain('暂不可用')
    expect(state.mutationError.value).toBe('')
    scope.stop()
  })
  it('编辑仅提交名称、描述与详情版本，清空描述提交 null', async () => {
    const { scope, state } = setup()
    state.openEditor(role)
    await vi.waitFor(() => expect(state.editingRole.value).toEqual(role))
    await state.saveRole({ code: 'not-writable', name: '平台审计', description: ' 新描述 ' })
    expect(api.updateRole).toHaveBeenLastCalledWith(
      role.id,
      { name: '平台审计', description: '新描述', version: 3 },
      expect.any(AbortSignal),
    )
    state.openEditor(role)
    await vi.waitFor(() => expect(state.editingRole.value).toEqual(role))
    await state.saveRole({ code: 'not-writable', name: '平台审计', description: '   ' })
    expect(api.updateRole).toHaveBeenLastCalledWith(
      role.id,
      { name: '平台审计', description: null, version: 3 },
      expect.any(AbortSignal),
    )
    scope.stop()
  })
  it('编辑版本冲突保留编辑内容并提示重新打开', async () => {
    const { scope, state } = setup()
    state.openEditor(role)
    await vi.waitFor(() => expect(state.editingRole.value).toEqual(role))
    vi.mocked(api.updateRole).mockRejectedValueOnce({ code: 'ROLE.VERSION_CONFLICT' })
    expect(
      await state.saveRole({ code: 'platform.auditor', name: '平台审计', description: '改' }),
    ).toBe(false)
    expect(state.editorOpen.value).toBe(true)
    expect(state.editingRole.value?.version).toBe(3)
    expect(state.mutationError.value).toContain('关闭弹窗后重新打开编辑')
    expect(state.codeConflict.value).toBe(false)
    scope.stop()
  })
  it('启停仅发送状态与读取版本，取消不请求', async () => {
    const { scope, state } = setup()
    state.openStatus(role)
    state.closeStatus()
    expect(await state.confirmStatus()).toBe(false)
    expect(api.updateRole).not.toHaveBeenCalled()
    state.openStatus(role)
    await state.confirmStatus()
    expect(api.updateRole).toHaveBeenLastCalledWith(
      role.id,
      { status: 'disabled', version: 3 },
      expect.any(AbortSignal),
    )
    state.openStatus({ ...role, status: 'disabled' })
    await state.confirmStatus()
    expect(api.updateRole).toHaveBeenLastCalledWith(
      role.id,
      { status: 'active', version: 3 },
      expect.any(AbortSignal),
    )
    scope.stop()
  })
  it('系统角色不进入启停或删除确认', async () => {
    const { scope, state } = setup()
    state.openStatus(systemRole)
    expect(state.statusTarget.value).toBeNull()
    state.openDelete(systemRole)
    expect(state.deleteTarget.value).toBeNull()
    scope.stop()
  })
  it('删除仅以目标版本调用接口，占用失败保留弹窗并可重试', async () => {
    const { scope, state } = setup()
    state.openDelete(role)
    state.closeDelete()
    expect(await state.confirmDelete()).toBe(false)
    state.openDelete(role)
    vi.mocked(api.deleteRole).mockRejectedValueOnce({ code: 'ROLE.IN_USE' })
    expect(await state.confirmDelete()).toBe(false)
    expect(state.mutationError.value).toContain('仍被分配')
    expect(state.deleteTarget.value).toEqual(role)
    expect(await state.confirmDelete()).toBe(true)
    expect(api.deleteRole).toHaveBeenLastCalledWith(role.id, 3, expect.any(AbortSignal))
    expect(state.deleteTarget.value).toBeNull()
    expect(state.success.value).toBe('角色已删除。')
    scope.stop()
  })
  it('启停版本冲突刷新列表并同步最新状态与版本，可重试成功', async () => {
    const { scope, state } = setup()
    await vi.waitFor(() => expect(state.loading.value).toBe(false))
    state.openStatus(role)
    vi.mocked(api.updateRole).mockRejectedValueOnce({ code: 'ROLE.VERSION_CONFLICT' })
    vi.mocked(api.listRoles).mockResolvedValueOnce(
      result([{ ...role, status: 'disabled', version: 5 }]),
    )
    expect(await state.confirmStatus()).toBe(false)
    expect(state.mutationError.value).toContain('已被其他管理员修改')
    expect(state.statusTarget.value).toMatchObject({ id: role.id, status: 'disabled', version: 5 })
    expect(await state.confirmStatus()).toBe(true)
    expect(api.updateRole).toHaveBeenLastCalledWith(
      role.id,
      { status: 'active', version: 5 },
      expect.any(AbortSignal),
    )
    scope.stop()
  })
  it('删除版本冲突后同步最新版本并可重试', async () => {
    const { scope, state } = setup()
    await vi.waitFor(() => expect(state.loading.value).toBe(false))
    state.openDelete(role)
    vi.mocked(api.deleteRole).mockRejectedValueOnce({ code: 'ROLE.VERSION_CONFLICT' })
    vi.mocked(api.listRoles).mockResolvedValueOnce(result([{ ...role, version: 6 }]))
    expect(await state.confirmDelete()).toBe(false)
    expect(state.mutationError.value).toContain('已被其他管理员修改')
    expect(state.deleteTarget.value?.version).toBe(6)
    expect(await state.confirmDelete()).toBe(true)
    expect(api.deleteRole).toHaveBeenLastCalledWith(role.id, 6, expect.any(AbortSignal))
    scope.stop()
  })
  it('卸载取消所有请求，延迟写入没有通知或刷新副作用', async () => {
    const pending = deferred<Role>()
    vi.mocked(api.createRole).mockReturnValueOnce(pending.promise)
    const { scope, state } = setup()
    state.openEditor()
    const task = state.saveRole({ code: 'ops', name: '运维', description: '' })
    const signal = vi.mocked(api.createRole).mock.calls[0]![1]!
    scope.stop()
    expect(signal.aborted).toBe(true)
    pending.resolve(role)
    expect(await task).toBe(false)
    expect(state.success.value).toBe('')
    expect(api.listRoles).toHaveBeenCalledOnce()
  })
})
