import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import type { VueWrapper } from '@vue/test-utils'
import TenantRolesView from '@/views/TenantRolesView.vue'
import * as api from '@/api/tenant-roles'
import type { Permission, Role } from '@/types/role'
import { messageText, mountWithMessage } from './message-provider'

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

const customRole: Role = {
  id: '9223372036854775807',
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
  ...customRole,
  id: '9223372036854775806',
  code: 'tenant_admin',
  name: '租户管理员',
  description: '内置租户管理员',
  is_system: true,
  version: 1,
}
const permissionRead: Permission = {
  id: '9223372036854775001',
  resource_id: '9223372036854775000',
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
  id: '9223372036854775002',
  action: 'create',
  code: 'iam:role:create',
  description: '创建租户角色',
}
const permissionGrant: Permission = {
  ...permissionRead,
  id: '9223372036854775003',
  resource_id: '9223372036854775005',
  resource_code: 'iam:permission',
  action: 'grant',
  code: 'iam:permission:grant',
  description: '授予租户权限',
}
const permissions = [permissionRead, permissionCreate, permissionGrant]
const pagination = { page: 1, page_size: 20, total: 2, total_pages: 1, has_next: false }
let wrapper: VueWrapper | undefined
const buttons = () => Array.from(document.querySelectorAll('button'))
const findTextButton = (label: string): HTMLButtonElement => {
  const match = buttons().find((button) => button.textContent?.trim() === label)
  if (!match) throw new Error(`未找到按钮：${label}`)
  return match
}
const findLabelButton = (label: string): HTMLButtonElement => {
  const match = buttons().find((button) => button.getAttribute('aria-label') === label)
  if (!match) throw new Error(`未找到按钮：${label}`)
  return match
}
const findDialogButton = (dialogLabel: string, text: string): HTMLButtonElement => {
  const dialog = document.querySelector(`[role="dialog"][aria-label="${dialogLabel}"]`)
  if (!dialog) throw new Error(`未找到弹窗：${dialogLabel}`)
  const match = Array.from(dialog.querySelectorAll('button')).find(
    (button) => button.textContent?.trim() === text,
  )
  if (!match) throw new Error(`未找到弹窗按钮：${text}`)
  return match
}
const setFieldValue = (id: string, value: string) => {
  const field = document.getElementById(id) as HTMLInputElement | HTMLTextAreaElement | null
  if (!field) throw new Error(`未找到输入：${id}`)
  field.value = value
  field.dispatchEvent(new Event('input'))
}
const selectPermission = async (code: string) => {
  const node = Array.from(document.querySelectorAll('[role="treeitem"]')).find((item) =>
    item.textContent?.includes(code),
  ) as HTMLElement | undefined
  if (!node) throw new Error(`未找到权限节点：${code}`)
  node.click()
  await flushPromises()
}
const mountView = async () => {
  wrapper = mountWithMessage(TenantRolesView, { attachTo: document.body })
  await flushPromises()
  return wrapper
}

beforeEach(() => {
  vi.clearAllMocks()
  vi.mocked(api.listTenantRoles).mockResolvedValue({
    items: [systemRole, customRole],
    pagination,
  })
  vi.mocked(api.listTenantPermissions).mockResolvedValue(permissions)
  vi.mocked(api.listTenantRolePermissions).mockResolvedValue([permissionRead])
  vi.mocked(api.getTenantRole).mockResolvedValue(customRole)
  vi.mocked(api.createTenantRole).mockResolvedValue(customRole)
  vi.mocked(api.grantTenantRolePermissions).mockImplementation(async (_roleId, codes) =>
    permissions.filter((permission) => codes.includes(permission.code)),
  )
  vi.mocked(api.revokeTenantRolePermission).mockResolvedValue(undefined)
  vi.mocked(api.updateTenantRole).mockResolvedValue(customRole)
  vi.mocked(api.deleteTenantRole).mockResolvedValue(undefined)
})
afterEach(() => {
  wrapper?.unmount()
  wrapper = undefined
  document.body.innerHTML = ''
})

describe('租户角色管理页面', () => {
  it('列出当前租户全部角色并保持系统角色受保护', async () => {
    const view = await mountView()
    expect(api.listTenantRoles).toHaveBeenCalledWith(
      { page: 1, page_size: 20, sort: '-created_at' },
      expect.any(AbortSignal),
    )
    const rows = view.findAll('tbody tr')
    expect(rows).toHaveLength(2)
    expect(rows[0]!.text()).toContain('租户管理员')
    expect(rows[0]!.text()).toContain('系统角色受保护')
    expect(rows[0]!.findAll('button')).toHaveLength(0)
    expect(rows[1]!.text()).toContain('tenant.operator')
    expect(rows[1]!.text()).toContain('普通角色')
    expect(rows[1]!.findAll('button').map((button) => button.text())).toEqual([
      '编辑',
      '停用',
      '删除',
    ])
  })

  it('创建租户角色时展示租户权限树并批量绑定所选权限', async () => {
    await mountView()
    findTextButton('创建角色').click()
    await flushPromises()
    expect(api.listTenantPermissions).toHaveBeenCalledWith(expect.any(AbortSignal))
    expect(document.body.textContent).toContain('租户角色')
    expect(document.body.textContent).toContain('租户权限')
    expect(document.body.textContent).not.toContain('平台用户')

    findDialogButton('创建角色', '创建角色').click()
    await flushPromises()
    expect(document.getElementById('role-permission-error')?.textContent).toContain(
      '请至少选择一个权限',
    )

    setFieldValue('role-code', 'tenant.auditor')
    setFieldValue('role-name', '租户审计员')
    setFieldValue('role-description', '只读查看当前租户配置')
    await selectPermission(permissionRead.code)
    findDialogButton('创建角色', '创建角色').click()
    await flushPromises()
    expect(api.createTenantRole).toHaveBeenCalledWith(
      {
        code: 'tenant.auditor',
        name: '租户审计员',
        description: '只读查看当前租户配置',
      },
      expect.any(AbortSignal),
    )
    expect(api.grantTenantRolePermissions).toHaveBeenCalledWith(
      customRole.id,
      [permissionRead.code],
      expect.any(AbortSignal),
    )
    expect(messageText()).toContain('角色已创建并绑定 1 项权限。')
  })

  it('编辑租户角色时回填并同步租户权限差异', async () => {
    await mountView()
    findLabelButton('编辑 tenant.operator').click()
    await flushPromises()
    await flushPromises()
    expect(api.getTenantRole).toHaveBeenCalledWith(customRole.id, expect.any(AbortSignal))
    expect(api.listTenantRolePermissions).toHaveBeenCalledWith(
      customRole.id,
      expect.any(AbortSignal),
    )
    expect(document.body.textContent).toContain('已选择 1 项权限')
    expect(document.body.textContent).toContain('租户角色')

    await selectPermission(permissionRead.code)
    await selectPermission(permissionGrant.code)
    findDialogButton('编辑角色', '保存修改').click()
    await flushPromises()
    expect(api.updateTenantRole).toHaveBeenCalledWith(
      customRole.id,
      { name: customRole.name, description: customRole.description, version: 3 },
      expect.any(AbortSignal),
    )
    expect(api.grantTenantRolePermissions).toHaveBeenCalledWith(
      customRole.id,
      [permissionGrant.code],
      expect.any(AbortSignal),
    )
    expect(api.revokeTenantRolePermission).toHaveBeenCalledWith(
      customRole.id,
      permissionRead.id,
      expect.any(AbortSignal),
    )
    expect(messageText()).toContain('角色信息已更新，权限已同步。')
  })
})
