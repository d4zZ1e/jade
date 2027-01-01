import { beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope, nextTick } from 'vue'
import { useRoles } from '@/composables/useRoles'
import * as api from '@/api/tenant-roles'
import type { Permission, Role } from '@/types/role'

vi.mock('@/api/tenant-roles', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/api/tenant-roles')>()),
  listTenantRoles: vi.fn(),
  listTenantPermissions: vi.fn(),
  listTenantRolePermissions: vi.fn(),
  getTenantRole: vi.fn(),
  createTenantRole: vi.fn(),
  grantTenantRolePermissions: vi.fn(),
  revokeTenantRolePermission: vi.fn(),
  updateTenantRole: vi.fn(),
  deleteTenantRole: vi.fn(),
}))

const role: Role = {
  id: '3001',
  tenant_id: '1001',
  code: 'tenant.operator',
  name: '租户运营员',
  description: '管理当前租户日常运营',
  status: 'active',
  is_system: false,
  created_at: '2027-01-01T00:00:00Z',
  updated_at: '2027-01-01T00:00:00Z',
  version: 3,
}
const systemRole: Role = {
  ...role,
  id: '3000',
  code: 'tenant_admin',
  name: '租户管理员',
  is_system: true,
  version: 1,
}
const permissionRead: Permission = {
  id: '5001',
  resource_id: '5000',
  resource_code: 'iam:role',
  scope: 'tenant',
  action: 'read',
  code: 'iam:role:read',
  status: 'active',
  description: '查看租户角色',
  created_at: '2027-01-01T00:00:00Z',
  updated_at: '2027-01-01T00:00:00Z',
}
const permissionCreate: Permission = {
  ...permissionRead,
  id: '5002',
  action: 'create',
  code: 'iam:role:create',
  description: '创建租户角色',
}
const permissions = [permissionRead, permissionCreate]
const pagination = { page: 1, page_size: 20, total: 2, total_pages: 1, has_next: false }
const setup = () => {
  const scope = effectScope()
  const state = scope.run(() => useRoles({ scope: 'tenant' }))!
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
  vi.mocked(api.listTenantRoles).mockResolvedValue({
    items: [systemRole, role],
    pagination,
  })
  vi.mocked(api.listTenantPermissions).mockResolvedValue(permissions)
  vi.mocked(api.listTenantRolePermissions).mockResolvedValue([permissionRead])
  vi.mocked(api.getTenantRole).mockResolvedValue(role)
  vi.mocked(api.createTenantRole).mockResolvedValue(role)
  vi.mocked(api.grantTenantRolePermissions).mockImplementation(async (_roleId, codes) =>
    codes.map((code) => (code === permissionCreate.code ? permissionCreate : permissionRead)),
  )
  vi.mocked(api.revokeTenantRolePermission).mockResolvedValue(undefined)
  vi.mocked(api.updateTenantRole).mockResolvedValue(role)
  vi.mocked(api.deleteTenantRole).mockResolvedValue(undefined)
})

describe('租户角色请求生命周期', () => {
  it('默认查询当前租户全部角色并支持状态筛选', async () => {
    const { state } = setup()
    await vi.waitFor(() => expect(state.loading.value).toBe(false))
    expect(api.listTenantRoles).toHaveBeenCalledWith(
      { page: 1, page_size: 20, sort: '-created_at' },
      expect.any(AbortSignal),
    )
    expect(state.items.value.map((item) => item.code)).toEqual(['tenant_admin', 'tenant.operator'])

    state.setStatus('disabled')
    await vi.waitFor(() => expect(vi.mocked(api.listTenantRoles)).toHaveBeenCalledTimes(2))
    expect(vi.mocked(api.listTenantRoles).mock.calls[1]![0]).toEqual({
      page: 1,
      page_size: 20,
      sort: '-created_at',
      status: 'disabled',
    })
  })

  it('创建租户角色后批量绑定所选租户权限', async () => {
    const { state } = setup()
    await vi.waitFor(() => expect(state.loading.value).toBe(false))
    await openCreate(state)
    expect(api.listTenantPermissions).toHaveBeenCalledWith(expect.any(AbortSignal))

    const saved = await state.saveRole({
      code: 'tenant.operator',
      name: '租户运营员',
      description: '管理当前租户日常运营',
      permissionCodes: ['iam:role:read', 'iam:role:create'],
    })
    expect(saved).toBe(true)
    expect(api.createTenantRole).toHaveBeenCalledWith(
      {
        code: 'tenant.operator',
        name: '租户运营员',
        description: '管理当前租户日常运营',
      },
      expect.any(AbortSignal),
    )
    expect(api.grantTenantRolePermissions).toHaveBeenCalledWith(
      role.id,
      ['iam:role:read', 'iam:role:create'],
      expect.any(AbortSignal),
    )
    expect(state.success.value).toBe('角色已创建并绑定 2 项权限。')
  })

  it('编辑租户角色时按差异授予并撤销租户权限', async () => {
    const { state } = setup()
    await vi.waitFor(() => expect(state.loading.value).toBe(false))
    await openEdit(state)
    expect(api.getTenantRole).toHaveBeenCalledWith(role.id, expect.any(AbortSignal))
    expect(api.listTenantPermissions).toHaveBeenCalled()
    expect(api.listTenantRolePermissions).toHaveBeenCalledWith(role.id, expect.any(AbortSignal))
    expect(state.boundPermissions.value).toEqual([permissionRead])

    const saved = await state.saveRole({
      code: role.code,
      name: '租户运营',
      description: '',
      permissionCodes: [permissionCreate.code],
    })
    expect(saved).toBe(true)
    expect(api.updateTenantRole).toHaveBeenCalledWith(
      role.id,
      { name: '租户运营', description: null, version: 3 },
      expect.any(AbortSignal),
    )
    expect(api.grantTenantRolePermissions).toHaveBeenCalledWith(
      role.id,
      [permissionCreate.code],
      expect.any(AbortSignal),
    )
    expect(api.revokeTenantRolePermission).toHaveBeenCalledWith(
      role.id,
      permissionRead.id,
      expect.any(AbortSignal),
    )
    expect(state.success.value).toBe('角色信息已更新，权限已同步。')
  })

  it('启停与删除租户角色提交读取版本并防止系统角色操作', async () => {
    const { state } = setup()
    await vi.waitFor(() => expect(state.loading.value).toBe(false))

    state.openStatus(systemRole)
    expect(state.statusTarget.value).toBeNull()
    state.openDelete(systemRole)
    expect(state.deleteTarget.value).toBeNull()

    state.setStatus(undefined)
    await nextTick()
    state.openStatus(role)
    expect(await state.confirmStatus()).toBe(true)
    expect(api.updateTenantRole).toHaveBeenCalledWith(
      role.id,
      { status: 'disabled', version: 3 },
      expect.any(AbortSignal),
    )

    state.openDelete(role)
    expect(await state.confirmDelete()).toBe(true)
    expect(api.deleteTenantRole).toHaveBeenCalledWith(role.id, 3, expect.any(AbortSignal))
  })

  it('租户角色请求失败显示租户管理员权限提示', async () => {
    vi.mocked(api.listTenantRoles).mockRejectedValueOnce({ status: 403 })
    const { state } = setup()
    await vi.waitFor(() => expect(state.loading.value).toBe(false))
    expect(state.error.value).toBe('没有执行此操作的权限，请联系租户管理员。')
    expect(state.items.value).toEqual([])
  })
})
