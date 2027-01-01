import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import type { VueWrapper } from '@vue/test-utils'
import RolesView from '@/views/RolesView.vue'
import * as api from '@/api/roles'
import type { Permission, Role } from '@/types/role'
import { messageText, mountWithMessage } from './message-provider'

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
const customRole: Role = {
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
  ...customRole,
  id: '9223372036854775806',
  code: 'platform_admin',
  name: '平台管理员',
  description: '内置平台管理员',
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
const permissionRoleRead: Permission = {
  ...permissionRead,
  id: '9223372036854775002',
  resource_id: '9223372036854775003',
  resource_code: 'platform:role',
  code: 'platform:role:read',
  description: '查看平台角色',
}
const permissions = [permissionRead, permissionRoleRead]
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
  wrapper = mountWithMessage(RolesView, { attachTo: document.body })
  await flushPromises()
  return wrapper
}
beforeEach(() => {
  vi.clearAllMocks()
  vi.mocked(api.listRoles).mockResolvedValue({
    items: [systemRole, customRole],
    pagination,
  })
  vi.mocked(api.listPlatformPermissions).mockResolvedValue(permissions)
  vi.mocked(api.listRolePermissions).mockResolvedValue([permissionRead])
  vi.mocked(api.getRole).mockResolvedValue(customRole)
  vi.mocked(api.createRole).mockResolvedValue(customRole)
  vi.mocked(api.grantRolePermissions).mockImplementation(async (_roleId, codes) =>
    codes.map((code) => (code === permissionRoleRead.code ? permissionRoleRead : permissionRead)),
  )
  vi.mocked(api.revokeRolePermission).mockResolvedValue(undefined)
  vi.mocked(api.updateRole).mockResolvedValue(customRole)
  vi.mocked(api.deleteRole).mockResolvedValue(undefined)
})
afterEach(() => {
  wrapper?.unmount()
  wrapper = undefined
  document.body.innerHTML = ''
})

describe('角色管理页面', () => {
  it('渲染双卡片列表，系统角色只显示受保护说明，普通角色提供编辑、启停与删除', async () => {
    const view = await mountView()
    expect(api.listRoles).toHaveBeenCalledWith(
      { page: 1, page_size: 20, sort: '-created_at' },
      expect.any(AbortSignal),
    )
    const rows = view.findAll('tbody tr')
    expect(rows).toHaveLength(2)
    expect(rows[0]!.text()).toContain('平台管理员')
    expect(rows[0]!.text()).toContain('系统角色')
    expect(rows[0]!.text()).toContain('系统角色受保护')
    expect(rows[0]!.findAll('button')).toHaveLength(0)
    expect(rows[1]!.text()).toContain('platform.auditor')
    expect(rows[1]!.text()).toContain('普通角色')
    expect(rows[1]!.text()).toContain('已启用')
    expect(rows[1]!.findAll('button').map((button) => button.text())).toEqual([
      '编辑',
      '停用',
      '删除',
    ])
    expect(view.text()).toContain('共 2 个角色')
    expect(view.find('#roles-filter-title').exists()).toBe(true)
    expect(view.find('#roles-list-title').text()).toBe('角色列表')
  })

  it('创建表单空提交聚焦错误摘要，填写有效内容后提交创建并播报成功', async () => {
    await mountView()
    findTextButton('创建角色').click()
    await flushPromises()
    findDialogButton('创建角色', '创建角色').click()
    await flushPromises()
    const summary = document.querySelector('[aria-label="请修正表单错误"]')
    expect(summary).not.toBeNull()
    expect(document.getElementById('role-code-error')?.textContent).toContain(
      '角色编码须为 3–64 位',
    )
    expect(document.getElementById('role-name-error')?.textContent).toContain(
      '请输入 1–128 个字符的角色名称',
    )
    expect(api.createRole).not.toHaveBeenCalled()
    setFieldValue('role-code', ' Ops.Auditor ')
    setFieldValue('role-name', '运维审计员')
    setFieldValue('role-description', ' 负责审计平台运维操作 ')
    await selectPermission(permissionRead.code)
    await flushPromises()
    findDialogButton('创建角色', '创建角色').click()
    await flushPromises()
    expect(api.createRole).toHaveBeenCalledWith(
      { code: ' Ops.Auditor ', name: '运维审计员', description: ' 负责审计平台运维操作 ' },
      expect.any(AbortSignal),
    )
    expect(api.grantRolePermissions).toHaveBeenCalledWith(
      customRole.id,
      [permissionRead.code],
      expect.any(AbortSignal),
    )
    expect(messageText()).toContain('角色已创建并绑定 1 项权限。')
  })

  it('创建编码冲突显示在编码字段并保留已填内容', async () => {
    vi.mocked(api.createRole).mockRejectedValueOnce({ code: 'ROLE.CODE_CONFLICT' })
    await mountView()
    findTextButton('创建角色').click()
    await flushPromises()
    setFieldValue('role-code', 'platform.auditor')
    setFieldValue('role-name', '新审计角色')
    await selectPermission(permissionRead.code)
    await flushPromises()
    findDialogButton('创建角色', '创建角色').click()
    await flushPromises()
    expect(document.getElementById('role-code-error')?.textContent).toBe(
      '该角色编码已存在，请使用其他编码。',
    )
    expect((document.getElementById('role-code') as HTMLInputElement).value).toBe(
      'platform.auditor',
    )
    expect((document.getElementById('role-name') as HTMLInputElement).value).toBe('新审计角色')
  })

  it('创建权限目录加载失败支持重试，重试后可将所选权限绑定到新角色', async () => {
    vi.mocked(api.listPlatformPermissions).mockRejectedValueOnce({ status: 403 })
    await mountView()
    findTextButton('创建角色').click()
    await flushPromises()
    expect(document.body.textContent).toContain('权限列表加载失败')
    expect(document.body.textContent).toContain('没有执行此操作的权限')
    expect(findDialogButton('创建角色', '创建角色').disabled).toBe(true)
    findDialogButton('创建角色', '重试加载权限').click()
    await flushPromises()
    setFieldValue('role-code', 'ops.auditor')
    setFieldValue('role-name', '运维审计员')
    await selectPermission(permissionRoleRead.code)
    findDialogButton('创建角色', '创建角色').click()
    await flushPromises()
    expect(api.grantRolePermissions).toHaveBeenCalledWith(
      customRole.id,
      [permissionRoleRead.code],
      expect.any(AbortSignal),
    )
    expect(messageText()).toContain('角色已创建并绑定 1 项权限。')
  })

  it('权限绑定失败保留创建弹窗，重试时不再重复创建角色', async () => {
    vi.mocked(api.grantRolePermissions).mockRejectedValueOnce({
      code: 'PERMISSION.NOT_ASSIGNABLE',
      status: 422,
    })
    await mountView()
    findTextButton('创建角色').click()
    await flushPromises()
    setFieldValue('role-code', 'ops.auditor')
    setFieldValue('role-name', '运维审计员')
    await selectPermission(permissionRead.code)
    findDialogButton('创建角色', '创建角色').click()
    await flushPromises()
    expect(document.body.textContent).toContain('角色已创建，但权限绑定未完成')
    expect(document.body.textContent).toContain('不可分配')
    expect(api.createRole).toHaveBeenCalledOnce()
    findDialogButton('创建角色', '重试绑定权限').click()
    await flushPromises()
    expect(api.createRole).toHaveBeenCalledOnce()
    expect(api.grantRolePermissions).toHaveBeenCalledTimes(2)
    expect(
      (document.querySelector('[role="dialog"][aria-label="创建角色"]') as HTMLElement).style
        .display,
    ).toBe('none')
  })

  it('编辑加载详情、权限目录与已绑定权限，保持权限时仅提交资料更新', async () => {
    await mountView()
    findLabelButton('编辑 platform.auditor').click()
    await flushPromises()
    await flushPromises()
    expect(api.getRole).toHaveBeenCalledWith(customRole.id, expect.any(AbortSignal))
    expect(api.listPlatformPermissions).toHaveBeenCalledWith(expect.any(AbortSignal))
    expect(api.listRolePermissions).toHaveBeenCalledWith(customRole.id, expect.any(AbortSignal))
    expect(document.body.textContent).toContain('已选择 1 项权限')
    const code = document.getElementById('role-code') as HTMLInputElement
    expect(code.value).toBe('platform.auditor')
    expect(code.disabled).toBe(true)
    expect((document.getElementById('role-name') as HTMLInputElement).value).toBe('平台审计员')
    setFieldValue('role-name', '平台审计')
    setFieldValue('role-description', '')
    await flushPromises()
    findDialogButton('编辑角色', '保存修改').click()
    await flushPromises()
    expect(api.updateRole).toHaveBeenCalledWith(
      customRole.id,
      { name: '平台审计', description: null, version: 3 },
      expect.any(AbortSignal),
    )
    expect(api.grantRolePermissions).not.toHaveBeenCalled()
    expect(api.revokeRolePermission).not.toHaveBeenCalled()
  })

  it('编辑支持调整权限树并只同步差异权限', async () => {
    await mountView()
    findLabelButton('编辑 platform.auditor').click()
    await flushPromises()
    await flushPromises()
    expect(document.body.textContent).toContain('已选择 1 项权限')
    await selectPermission(permissionRead.code)
    await selectPermission(permissionRoleRead.code)
    expect(document.body.textContent).toContain('已选择 1 项权限')
    findDialogButton('编辑角色', '保存修改').click()
    await flushPromises()
    expect(api.updateRole).toHaveBeenCalledWith(
      customRole.id,
      { name: '平台审计员', description: '只读审计平台配置', version: 3 },
      expect.any(AbortSignal),
    )
    expect(api.grantRolePermissions).toHaveBeenCalledWith(
      customRole.id,
      [permissionRoleRead.code],
      expect.any(AbortSignal),
    )
    expect(api.revokeRolePermission).toHaveBeenCalledWith(
      customRole.id,
      permissionRead.id,
      expect.any(AbortSignal),
    )
    expect(messageText()).toContain('角色信息已更新，权限已同步。')
  })

  it('编辑已绑定权限加载失败可重试，加载完成前禁用保存', async () => {
    vi.mocked(api.listRolePermissions).mockRejectedValueOnce({ status: 403 })
    await mountView()
    findLabelButton('编辑 platform.auditor').click()
    await flushPromises()
    await flushPromises()
    expect(document.body.textContent).toContain('已绑定权限加载失败')
    expect(document.body.textContent).toContain('没有执行此操作的权限')
    expect(findDialogButton('编辑角色', '保存修改').disabled).toBe(true)
    findDialogButton('编辑角色', '重试加载权限').click()
    await flushPromises()
    await flushPromises()
    expect(document.body.textContent).toContain('已选择 1 项权限')
    expect(findDialogButton('编辑角色', '保存修改').disabled).toBe(false)
  })

  it('编辑权限同步失败锁定弹窗，重试只同步剩余权限且不重复更新资料', async () => {
    vi.mocked(api.revokeRolePermission).mockRejectedValueOnce({
      code: 'PERMISSION.NOT_FOUND',
      status: 404,
    })
    await mountView()
    findLabelButton('编辑 platform.auditor').click()
    await flushPromises()
    await flushPromises()
    await selectPermission(permissionRead.code)
    await selectPermission(permissionRoleRead.code)
    findDialogButton('编辑角色', '保存修改').click()
    await flushPromises()
    expect(document.body.textContent).toContain('角色信息已更新，但权限同步未完成')
    expect(document.body.textContent).toContain('权限同步未完成')
    expect(document.body.textContent).toContain('剩余 1 项')
    expect((document.getElementById('role-name') as HTMLInputElement).disabled).toBe(true)
    expect(api.updateRole).toHaveBeenCalledOnce()
    expect(api.grantRolePermissions).toHaveBeenCalledOnce()
    findDialogButton('编辑角色', '重试同步权限').click()
    await flushPromises()
    expect(api.updateRole).toHaveBeenCalledOnce()
    expect(api.grantRolePermissions).toHaveBeenCalledOnce()
    expect(api.revokeRolePermission).toHaveBeenCalledTimes(2)
    expect(
      (document.querySelector('[role="dialog"][aria-label="编辑角色"]') as HTMLElement).style
        .display,
    ).toBe('none')
  })

  it('启停确认提交状态与读取版本，取消不发送请求', async () => {
    await mountView()
    findLabelButton('停用 platform.auditor').click()
    await flushPromises()
    expect(document.body.textContent).toContain('确认停用角色「平台审计员（platform.auditor）」？')
    findDialogButton('停用角色', '取消').click()
    await flushPromises()
    expect(api.updateRole).not.toHaveBeenCalled()
  })

  it('确认停用仅提交状态与版本并刷新列表', async () => {
    await mountView()
    findLabelButton('停用 platform.auditor').click()
    await flushPromises()
    findDialogButton('停用角色', '确认停用').click()
    await flushPromises()
    expect(api.updateRole).toHaveBeenCalledWith(
      customRole.id,
      { status: 'disabled', version: 3 },
      expect.any(AbortSignal),
    )
    expect(messageText()).toContain('角色已停用。')
    expect(api.listRoles).toHaveBeenCalledTimes(2)
  })

  it('启停版本冲突后刷新列表并把确认弹窗切换为最新状态，可重试成功', async () => {
    await mountView()
    findLabelButton('停用 platform.auditor').click()
    await flushPromises()
    vi.mocked(api.updateRole).mockRejectedValueOnce({ code: 'ROLE.VERSION_CONFLICT' })
    vi.mocked(api.listRoles).mockResolvedValueOnce({
      items: [{ ...customRole, status: 'disabled', version: 5 }],
      pagination: { ...pagination, total: 1 },
    })
    findDialogButton('停用角色', '确认停用').click()
    await flushPromises()
    expect(document.body.textContent).toContain('已被其他管理员修改')
    expect(document.body.textContent).toContain('确认启用角色「平台审计员（platform.auditor）」？')
    findDialogButton('启用角色', '确认启用').click()
    await flushPromises()
    expect(api.updateRole).toHaveBeenLastCalledWith(
      customRole.id,
      { status: 'active', version: 5 },
      expect.any(AbortSignal),
    )
  })

  it('删除确认说明影响并提交读取版本，被占用时保留弹窗并提示', async () => {
    vi.mocked(api.deleteRole).mockRejectedValueOnce({ code: 'ROLE.IN_USE' })
    await mountView()
    findLabelButton('删除 platform.auditor').click()
    await flushPromises()
    expect(document.body.textContent).toContain('不可恢复')
    findDialogButton('删除角色', '确认删除').click()
    await flushPromises()
    expect(document.body.textContent).toContain('该角色仍被分配，无法删除')
    findDialogButton('删除角色', '确认删除').click()
    await flushPromises()
    expect(api.deleteRole).toHaveBeenLastCalledWith(customRole.id, 3, expect.any(AbortSignal))
    expect(messageText()).toContain('角色已删除。')
  })

  it('列表失败显示权限提示并可重试，空列表显示空状态', async () => {
    vi.mocked(api.listRoles).mockRejectedValueOnce({ status: 403 })
    const view = await mountView()
    expect(view.text()).toContain('没有执行此操作的权限')
    expect(view.text()).not.toContain('暂无角色')
    findTextButton('重试').click()
    await flushPromises()
    expect(view.findAll('tbody tr')).toHaveLength(2)
    vi.mocked(api.listRoles).mockResolvedValueOnce({
      items: [],
      pagination: { ...pagination, total: 0, total_pages: 0 },
    })
    findTextButton('刷新列表').click()
    await flushPromises()
    expect(view.text()).toContain('暂无角色')
  })

  it('切换状态筛选回到第一页并以状态查询', async () => {
    await mountView()
    const disabled = Array.from(document.querySelectorAll('.n-radio-button')).find(
      (label) => label.textContent?.trim() === '已停用',
    )
    ;(disabled!.querySelector('input') as HTMLInputElement).click()
    await flushPromises()
    expect(api.listRoles).toHaveBeenLastCalledWith(
      { page: 1, page_size: 20, sort: '-created_at', status: 'disabled' },
      expect.any(AbortSignal),
    )
  })
})
