import { beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope, nextTick } from 'vue'
import { useRoles } from '@/composables/useRoles'
import * as api from '@/api/roles'
import type { Permission, Role } from '@/types/role'

vi.mock('@/api/roles', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/api/roles')>()),
  listRoles: vi.fn(),
  listPlatformPermissions: vi.fn(),
  listRolePermissions: vi.fn(),
  getRole: vi.fn(),
  createRole: vi.fn(),
  grantRolePermissions: vi.fn(),
  revokeRolePermission: vi.fn(),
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
const permissionRead: Permission = {
  id: '9223372036854775001',
  resource_id: '9223372036854775000',
  resource_code: 'platform:user',
  scope: 'platform',
  action: 'read',
  code: 'platform:user:read',
  status: 'active',
  description: '查看平台用户',
  created_at: '2026-12-31T00:00:00Z',
  updated_at: '2026-12-31T00:00:00Z',
}
const permissionCreate: Permission = {
  ...permissionRead,
  id: '9223372036854775002',
  action: 'create',
  code: 'platform:user:create',
  description: '创建平台用户',
}
const permissions = [permissionRead, permissionCreate]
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
const openCreate = async (state: ReturnType<typeof useRoles>) => {
  state.openEditor()
  await vi.waitFor(() => expect(state.permissionsLoading.value).toBe(false))
}
const openEdit = async (state: ReturnType<typeof useRoles>, target: Role = role) => {
  state.openEditor(target)
  await vi.waitFor(() => {
    expect(state.detailLoading.value).toBe(false)
    expect(state.permissionsLoading.value).toBe(false)
    expect(state.boundPermissionsLoading.value).toBe(false)
  })
}
beforeEach(() => {
  vi.clearAllMocks()
  vi.mocked(api.listRoles).mockResolvedValue(result())
  vi.mocked(api.listPlatformPermissions).mockResolvedValue(permissions)
  vi.mocked(api.listRolePermissions).mockResolvedValue([permissionRead])
  vi.mocked(api.getRole).mockResolvedValue(role)
  vi.mocked(api.createRole).mockResolvedValue(role)
  vi.mocked(api.grantRolePermissions).mockImplementation(async (_roleId, codes) =>
    codes.map((code) => (code === permissionCreate.code ? permissionCreate : permissionRead)),
  )
  vi.mocked(api.revokeRolePermission).mockResolvedValue(undefined)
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
    await openCreate(state)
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
    await openCreate(state)
    const input = {
      code: 'platform.auditor',
      name: '平台审计员',
      description: '',
      permissionCodes: [permissionRead.code],
    }
    const first = state.saveRole(input)
    expect(await state.saveRole(input)).toBe(false)
    state.closeEditor()
    expect(state.editorOpen.value).toBe(true)
    pending.resolve(role)
    expect(await first).toBe(true)
    expect(api.createRole).toHaveBeenCalledOnce()
    expect(api.grantRolePermissions).toHaveBeenCalledWith(
      role.id,
      [permissionRead.code],
      expect.any(AbortSignal),
    )
    expect(state.editorOpen.value).toBe(false)
    await openCreate(state)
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
    await openCreate(state)
    vi.mocked(api.listRoles).mockRejectedValueOnce({ status: 500 })
    expect(
      await state.saveRole({
        code: 'ops',
        name: '运维',
        description: '',
        permissionCodes: [permissionRead.code],
      }),
    ).toBe(true)
    expect(state.success.value).toContain('已创建')
    expect(state.error.value).toContain('暂不可用')
    expect(state.mutationError.value).toBe('')
    scope.stop()
  })
  it('编辑仅提交名称、描述与详情版本，清空描述提交 null', async () => {
    const { scope, state } = setup()
    await openEdit(state)
    await state.saveRole({ code: 'not-writable', name: '平台审计', description: ' 新描述 ' })
    expect(api.updateRole).toHaveBeenLastCalledWith(
      role.id,
      { name: '平台审计', description: '新描述', version: 3 },
      expect.any(AbortSignal),
    )
    await openEdit(state)
    await state.saveRole({ code: 'not-writable', name: '平台审计', description: '   ' })
    expect(api.updateRole).toHaveBeenLastCalledWith(
      role.id,
      { name: '平台审计', description: null, version: 3 },
      expect.any(AbortSignal),
    )
    expect(api.grantRolePermissions).not.toHaveBeenCalled()
    expect(api.revokeRolePermission).not.toHaveBeenCalled()
    scope.stop()
  })
  it('编辑版本冲突保留编辑内容并提示重新打开', async () => {
    const { scope, state } = setup()
    await openEdit(state)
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
  it('编辑弹窗并行加载详情、权限目录与已绑定权限，加载完成前不能保存', async () => {
    const bound = deferred<Permission[]>()
    vi.mocked(api.listRolePermissions).mockReturnValueOnce(bound.promise)
    const { scope, state } = setup()
    state.openEditor(role)
    await vi.waitFor(() => expect(state.editingRole.value).toEqual(role))
    expect(api.listPlatformPermissions).toHaveBeenCalledOnce()
    expect(api.listRolePermissions).toHaveBeenCalledWith(role.id, expect.any(AbortSignal))
    expect(state.boundPermissionsLoading.value).toBe(true)
    expect(
      await state.saveRole({
        code: role.code,
        name: role.name,
        description: '',
        permissionCodes: [],
      }),
    ).toBe(false)
    expect(state.mutationError.value).toContain('仍在加载')
    expect(api.updateRole).not.toHaveBeenCalled()
    bound.resolve([permissionRead])
    await vi.waitFor(() => expect(state.boundPermissionsLoading.value).toBe(false))
    expect(state.boundPermissions.value).toEqual([permissionRead])
    scope.stop()
  })
  it('编辑按差异批量授予新增权限并逐个撤销移除权限，先更新资料', async () => {
    const { scope, state } = setup()
    await openEdit(state)
    expect(
      await state.saveRole({
        code: role.code,
        name: '平台审计',
        description: '新描述',
        permissionCodes: [permissionCreate.code],
      }),
    ).toBe(true)
    expect(api.updateRole).toHaveBeenCalledWith(
      role.id,
      { name: '平台审计', description: '新描述', version: 3 },
      expect.any(AbortSignal),
    )
    expect(api.grantRolePermissions).toHaveBeenCalledWith(
      role.id,
      [permissionCreate.code],
      expect.any(AbortSignal),
    )
    expect(api.revokeRolePermission).toHaveBeenCalledWith(
      role.id,
      permissionRead.id,
      expect.any(AbortSignal),
    )
    const updateOrder = vi.mocked(api.updateRole).mock.invocationCallOrder[0]!
    const grantOrder = vi.mocked(api.grantRolePermissions).mock.invocationCallOrder[0]!
    const revokeOrder = vi.mocked(api.revokeRolePermission).mock.invocationCallOrder[0]!
    expect(updateOrder).toBeLessThan(grantOrder)
    expect(grantOrder).toBeLessThan(revokeOrder)
    expect(state.success.value).toBe('角色信息已更新，权限已同步。')
    expect(state.editorOpen.value).toBe(false)
    expect(state.permissionProgress.value).toBeNull()
    scope.stop()
  })
  it('编辑允许撤销全部权限，取消全部勾选不会触发授予', async () => {
    const { scope, state } = setup()
    await openEdit(state)
    expect(
      await state.saveRole({
        code: role.code,
        name: role.name,
        description: role.description ?? '',
        permissionCodes: [],
      }),
    ).toBe(true)
    expect(api.grantRolePermissions).not.toHaveBeenCalled()
    expect(api.revokeRolePermission).toHaveBeenCalledOnce()
    expect(api.revokeRolePermission).toHaveBeenCalledWith(
      role.id,
      permissionRead.id,
      expect.any(AbortSignal),
    )
    expect(state.success.value).toBe('角色信息已更新，权限已同步。')
    scope.stop()
  })
  it('编辑权限未变化时仅更新资料', async () => {
    const { scope, state } = setup()
    await openEdit(state)
    expect(
      await state.saveRole({
        code: role.code,
        name: role.name,
        description: role.description ?? '',
        permissionCodes: [permissionRead.code],
      }),
    ).toBe(true)
    expect(api.updateRole).toHaveBeenCalledOnce()
    expect(api.grantRolePermissions).not.toHaveBeenCalled()
    expect(api.revokeRolePermission).not.toHaveBeenCalled()
    expect(state.success.value).toBe('角色信息已更新。')
    scope.stop()
  })
  it('编辑权限同步部分失败后重试只继续剩余步骤，不重复更新资料或授予', async () => {
    vi.mocked(api.revokeRolePermission).mockRejectedValueOnce({
      code: 'PERMISSION.NOT_FOUND',
      status: 404,
    })
    const { scope, state } = setup()
    await openEdit(state)
    const input = {
      code: role.code,
      name: role.name,
      description: role.description ?? '',
      permissionCodes: [permissionCreate.code],
    }
    expect(await state.saveRole(input)).toBe(false)
    expect(api.updateRole).toHaveBeenCalledOnce()
    expect(api.grantRolePermissions).toHaveBeenCalledOnce()
    expect(api.revokeRolePermission).toHaveBeenCalledOnce()
    expect(state.editorOpen.value).toBe(true)
    expect(state.permissionProgress.value).toEqual({ total: 1 })
    expect(state.mutationError.value).toContain('角色信息已更新，但权限同步未完成')
    expect(state.mutationError.value).toContain('剩余 1 项')
    expect(state.mutationError.value).toContain('权限不存在或已失效')
    expect(
      await state.saveRole({
        ...input,
        name: '重试时不重复更新',
        permissionCodes: [permissionRead.code],
      }),
    ).toBe(true)
    expect(api.updateRole).toHaveBeenCalledOnce()
    expect(api.grantRolePermissions).toHaveBeenCalledOnce()
    expect(api.revokeRolePermission).toHaveBeenCalledTimes(2)
    expect(api.revokeRolePermission).toHaveBeenLastCalledWith(
      role.id,
      permissionRead.id,
      expect.any(AbortSignal),
    )
    expect(state.permissionProgress.value).toBeNull()
    expect(state.editorOpen.value).toBe(false)
    expect(state.success.value).toBe('角色信息已更新，权限已同步。')
    scope.stop()
  })
  it('编辑逐个撤销权限时记录已完成项，重试不重复撤销', async () => {
    vi.mocked(api.listRolePermissions).mockResolvedValueOnce([permissionRead, permissionCreate])
    vi.mocked(api.revokeRolePermission)
      .mockResolvedValueOnce(undefined)
      .mockRejectedValueOnce({ status: 500 })
    const { scope, state } = setup()
    await openEdit(state)
    const input = {
      code: role.code,
      name: role.name,
      description: role.description ?? '',
      permissionCodes: [],
    }
    expect(await state.saveRole(input)).toBe(false)
    expect(state.permissionProgress.value).toEqual({ total: 1 })
    expect(state.mutationError.value).toContain('剩余 1 项')
    expect(vi.mocked(api.revokeRolePermission).mock.calls.map(([, id]) => id)).toEqual([
      permissionRead.id,
      permissionCreate.id,
    ])
    expect(await state.saveRole(input)).toBe(true)
    expect(vi.mocked(api.revokeRolePermission).mock.calls.map(([, id]) => id)).toEqual([
      permissionRead.id,
      permissionCreate.id,
      permissionCreate.id,
    ])
    expect(api.updateRole).toHaveBeenCalledOnce()
    expect(api.grantRolePermissions).not.toHaveBeenCalled()
    expect(state.editorOpen.value).toBe(false)
    scope.stop()
  })
  it('权限同步阶段的版本冲突不会被误判为资料版本冲突', async () => {
    vi.mocked(api.grantRolePermissions).mockRejectedValueOnce({ code: 'ROLE.VERSION_CONFLICT' })
    const { scope, state } = setup()
    await openEdit(state)
    expect(
      await state.saveRole({
        code: role.code,
        name: role.name,
        description: role.description ?? '',
        permissionCodes: [permissionCreate.code],
      }),
    ).toBe(false)
    expect(api.updateRole).toHaveBeenCalledOnce()
    expect(state.mutationError.value).toContain('权限同步未完成')
    expect(state.mutationError.value).not.toContain('关闭弹窗后重新打开编辑')
    expect(state.editorOpen.value).toBe(true)
    expect(state.permissionProgress.value).toEqual({ total: 2 })
    scope.stop()
  })
  it('编辑权限目录加载失败时阻止保存', async () => {
    vi.mocked(api.listPlatformPermissions).mockRejectedValueOnce({ status: 403 })
    const { scope, state } = setup()
    await openEdit(state)
    expect(state.permissionsError.value).toContain('没有执行此操作的权限')
    expect(
      await state.saveRole({
        code: role.code,
        name: role.name,
        description: role.description ?? '',
        permissionCodes: [permissionRead.code],
      }),
    ).toBe(false)
    expect(state.mutationError.value).toContain('没有执行此操作的权限')
    expect(api.updateRole).not.toHaveBeenCalled()
    scope.stop()
  })
  it('编辑已绑定权限加载失败时阻止保存，重试加载后可保存', async () => {
    vi.mocked(api.listRolePermissions).mockRejectedValueOnce({ status: 403 })
    const { scope, state } = setup()
    await openEdit(state)
    expect(state.boundPermissionsError.value).toContain('没有执行此操作的权限')
    expect(
      await state.saveRole({
        code: role.code,
        name: role.name,
        description: role.description ?? '',
        permissionCodes: [permissionRead.code],
      }),
    ).toBe(false)
    expect(state.mutationError.value).toContain('没有执行此操作的权限')
    expect(api.updateRole).not.toHaveBeenCalled()
    await state.loadEditorPermissions()
    expect(state.boundPermissionsError.value).toBe('')
    expect(state.boundPermissions.value).toEqual([permissionRead])
    expect(
      await state.saveRole({
        code: role.code,
        name: role.name,
        description: role.description ?? '',
        permissionCodes: [permissionRead.code],
      }),
    ).toBe(true)
    expect(api.updateRole).toHaveBeenCalledOnce()
    scope.stop()
  })
  it('编辑权限目录为空时阻止保存', async () => {
    vi.mocked(api.listPlatformPermissions).mockResolvedValueOnce([])
    const { scope, state } = setup()
    await openEdit(state)
    expect(
      await state.saveRole({
        code: role.code,
        name: role.name,
        description: role.description ?? '',
        permissionCodes: [],
      }),
    ).toBe(false)
    expect(state.mutationError.value).toContain('没有可绑定的权限')
    expect(api.updateRole).not.toHaveBeenCalled()
    scope.stop()
  })
  it('编辑权限同步中断后关闭弹窗会刷新列表并提示资料已更新', async () => {
    vi.mocked(api.revokeRolePermission).mockRejectedValueOnce({ status: 500 })
    const { scope, state } = setup()
    await openEdit(state)
    expect(
      await state.saveRole({
        code: role.code,
        name: role.name,
        description: role.description ?? '',
        permissionCodes: [permissionCreate.code],
      }),
    ).toBe(false)
    expect(state.permissionProgress.value).toEqual({ total: 1 })
    state.closeEditor()
    expect(state.editorOpen.value).toBe(false)
    expect(state.permissionProgress.value).toBeNull()
    expect(state.success.value).toBe('角色信息已更新，但权限同步尚未完成。')
    await vi.waitFor(() => expect(api.listRoles).toHaveBeenCalledTimes(2))
    scope.stop()
  })
  it('关闭编辑弹窗取消已绑定权限请求，延迟结果不回写', async () => {
    const pending = deferred<Permission[]>()
    vi.mocked(api.listRolePermissions).mockReturnValueOnce(pending.promise)
    const { scope, state } = setup()
    state.openEditor(role)
    const signal = vi.mocked(api.listRolePermissions).mock.calls[0]![1]!
    state.closeEditor()
    pending.resolve([permissionRead])
    await nextTick()
    expect(signal.aborted).toBe(true)
    expect(state.boundPermissions.value).toEqual([])
    scope.stop()
  })
  it('创建弹窗加载平台权限，失败可重试并回到可提交状态', async () => {
    vi.mocked(api.listPlatformPermissions).mockRejectedValueOnce({ status: 403 })
    const { scope, state } = setup()
    state.openEditor()
    await vi.waitFor(() => expect(state.permissionsError.value).toContain('没有执行此操作的权限'))
    expect(state.permissions.value).toEqual([])
    await state.loadPermissions()
    expect(state.permissionsError.value).toBe('')
    expect(state.permissions.value).toEqual(permissions)
    scope.stop()
  })
  it('关闭或重开创建弹窗取消旧权限目录请求，延迟结果不回写', async () => {
    const pending = deferred<Permission[]>()
    vi.mocked(api.listPlatformPermissions).mockReturnValueOnce(pending.promise)
    const { scope, state } = setup()
    state.openEditor()
    const signal = vi.mocked(api.listPlatformPermissions).mock.calls[0]![0]!
    state.closeEditor()
    await openCreate(state)
    pending.resolve([permissionRead])
    await nextTick()
    expect(signal.aborted).toBe(true)
    expect(state.permissions.value).toEqual(permissions)
    scope.stop()
  })
  it('创建角色后一次批量授权并播报绑定数量', async () => {
    const { scope, state } = setup()
    await openCreate(state)
    const input = {
      code: 'ops',
      name: '运维',
      description: '',
      permissionCodes: [permissionRead.code, permissionCreate.code],
    }
    expect(await state.saveRole(input)).toBe(true)
    expect(api.createRole).toHaveBeenCalledWith(
      { code: 'ops', name: '运维', description: '' },
      expect.any(AbortSignal),
    )
    expect(api.grantRolePermissions).toHaveBeenCalledTimes(1)
    expect(api.grantRolePermissions).toHaveBeenCalledWith(
      role.id,
      [permissionRead.code, permissionCreate.code],
      expect.any(AbortSignal),
    )
    expect(state.success.value).toBe('角色已创建并绑定 2 项权限。')
    expect(state.editorOpen.value).toBe(false)
    expect(state.permissionProgress.value).toBeNull()
    scope.stop()
  })
  it('创建时未选权限、目录未就绪或权限失效均不创建角色', async () => {
    const pendingPermissions = deferred<Permission[]>()
    vi.mocked(api.listPlatformPermissions).mockReturnValueOnce(pendingPermissions.promise)
    const { scope, state } = setup()
    state.openEditor()
    const input = {
      code: 'ops',
      name: '运维',
      description: '',
      permissionCodes: [permissionRead.code],
    }
    expect(await state.saveRole(input)).toBe(false)
    expect(state.mutationError.value).toContain('仍在加载')
    pendingPermissions.resolve(permissions)
    await vi.waitFor(() => expect(state.permissionsLoading.value).toBe(false))
    expect(await state.saveRole({ ...input, permissionCodes: [] })).toBe(false)
    expect(state.mutationError.value).toBe('请至少选择一个权限。')
    expect(await state.saveRole({ ...input, permissionCodes: ['platform:unknown:read'] })).toBe(
      false,
    )
    expect(state.mutationError.value).toContain('所选权限已失效')
    expect(api.createRole).not.toHaveBeenCalled()
    scope.stop()
  })
  it('权限绑定失败保留弹窗与待绑定权限，重试整批提交且不重复创建角色', async () => {
    const { scope, state } = setup()
    vi.mocked(api.grantRolePermissions).mockRejectedValueOnce({
      code: 'PERMISSION.NOT_ASSIGNABLE',
      status: 422,
    })
    await openCreate(state)
    const input = {
      code: 'ops',
      name: '运维',
      description: '',
      permissionCodes: [permissionRead.code, permissionCreate.code],
    }
    expect(await state.saveRole(input)).toBe(false)
    expect(api.createRole).toHaveBeenCalledOnce()
    expect(state.editorOpen.value).toBe(true)
    expect(state.permissionProgress.value).toEqual({ total: 2 })
    expect(state.mutationError.value).toContain('角色已创建')
    expect(state.mutationError.value).toContain('共 2 项')
    expect(state.mutationError.value).toContain('不可分配')
    expect(api.grantRolePermissions).toHaveBeenCalledTimes(1)
    expect(await state.saveRole(input)).toBe(true)
    expect(api.createRole).toHaveBeenCalledOnce()
    expect(api.grantRolePermissions).toHaveBeenCalledTimes(2)
    expect(vi.mocked(api.grantRolePermissions).mock.calls.map(([, codes]) => codes)).toEqual([
      [permissionRead.code, permissionCreate.code],
      [permissionRead.code, permissionCreate.code],
    ])
    expect(state.permissionProgress.value).toBeNull()
    expect(state.editorOpen.value).toBe(false)
    scope.stop()
  })
  it('权限绑定中断后关闭弹窗会刷新列表并提示角色已创建', async () => {
    const { scope, state } = setup()
    vi.mocked(api.grantRolePermissions).mockRejectedValueOnce({
      code: 'PERMISSION.NOT_ASSIGNABLE',
      status: 422,
    })
    await openCreate(state)
    expect(
      await state.saveRole({
        code: 'ops',
        name: '运维',
        description: '',
        permissionCodes: [permissionRead.code],
      }),
    ).toBe(false)
    state.closeEditor()
    expect(state.editorOpen.value).toBe(false)
    expect(state.permissionProgress.value).toBeNull()
    expect(state.success.value).toContain('权限绑定尚未完成')
    await vi.waitFor(() => expect(api.listRoles).toHaveBeenCalledTimes(2))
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
    await openCreate(state)
    const task = state.saveRole({
      code: 'ops',
      name: '运维',
      description: '',
      permissionCodes: [permissionRead.code],
    })
    const signal = vi.mocked(api.createRole).mock.calls[0]![1]!
    scope.stop()
    expect(signal.aborted).toBe(true)
    pending.resolve(role)
    expect(await task).toBe(false)
    expect(state.success.value).toBe('')
    expect(api.listRoles).toHaveBeenCalledOnce()
  })
})
