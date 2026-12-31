import { afterEach, describe, expect, it } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import type { VueWrapper } from '@vue/test-utils'
import RoleForm from '@/components/roles/RoleForm.vue'
import type { Permission, Role } from '@/types/role'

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
const permissionRoleRead: Permission = {
  ...permissionRead,
  id: '9223372036854775003',
  resource_id: '9223372036854775004',
  resource_code: 'platform:role',
  code: 'platform:role:read',
  description: '查看平台角色',
}
const permissions = [permissionRead, permissionCreate, permissionRoleRead]
let wrapper: VueWrapper | undefined
const mountForm = (props: Record<string, unknown> = {}) => {
  wrapper = mount(RoleForm, {
    attachTo: document.body,
    props: {
      role: null,
      pending: false,
      error: '',
      codeConflict: false,
      permissions,
      permissionsLoading: false,
      permissionsError: '',
      boundPermissions: [],
      boundPermissionsLoading: false,
      boundPermissionsError: '',
      bindingProgress: null,
      ...props,
    },
  })
  return wrapper
}
const selectPermission = async (form: VueWrapper, code: string) => {
  const node = form.findAll('[role="treeitem"]').find((item) => item.text().includes(code))
  if (!node) throw new Error(`未找到权限节点：${code}`)
  await node.trigger('click')
  await flushPromises()
}
const submitButton = (form: VueWrapper, text = '创建角色') => {
  const button = form.findAll('button').find((item) => item.text() === text)
  if (!button) throw new Error(`未找到按钮：${text}`)
  return button
}
afterEach(() => {
  wrapper?.unmount()
  wrapper = undefined
  document.body.innerHTML = ''
})

describe('角色表单', () => {
  it('空表单提交聚焦错误摘要并关联字段错误', async () => {
    const form = mountForm()
    await form.get('form').trigger('submit')
    await flushPromises()
    const summary = form.get('[aria-label="请修正表单错误"]')
    expect(document.activeElement).toBe(summary.element)
    expect(form.emitted('submit')).toBeUndefined()
    expect(form.get('#role-code-error').text()).toContain('角色编码须为 3–64 位')
    expect(form.get('#role-name-error').text()).toContain('请输入 1–128 个字符的角色名称')
    expect(form.get('#role-permission-error').text()).toContain('请至少选择一个权限')
    expect(form.get('#role-code').attributes('aria-invalid')).toBe('true')
    expect(form.get('#role-code').attributes('aria-describedby')).toBe('role-code-error')
    expect(form.get('#role-name').attributes('aria-describedby')).toBe('role-name-error')
  })

  it('失焦校验单项错误，提交后聚焦对应字段', async () => {
    const form = mountForm()
    await selectPermission(form, permissionRead.code)
    await form.get('#role-code').setValue('platform.auditor')
    await form.get('#role-name').setValue('平台审计员')
    await form.get('#role-description').setValue('述'.repeat(513))
    await form.get('#role-description').trigger('blur')
    await flushPromises()
    expect(form.get('#role-description-error').text()).toContain('角色描述最多 512 个字符')
    await form.get('form').trigger('submit')
    await flushPromises()
    expect(document.activeElement).toBe(form.get('#role-description').element)
    expect(form.emitted('submit')).toBeUndefined()
  })

  it('有效输入提交原始表单值，由 API 层统一规范化', async () => {
    const form = mountForm()
    await selectPermission(form, permissionRead.code)
    await selectPermission(form, permissionRoleRead.code)
    await form.get('#role-code').setValue(' Platform.Auditor ')
    await form.get('#role-name').setValue(' 平台审计员 ')
    await form.get('#role-description').setValue(' 只读审计平台配置 ')
    await form.get('form').trigger('submit')
    await flushPromises()
    expect(form.emitted('submit')).toEqual([
      [
        {
          code: ' Platform.Auditor ',
          name: ' 平台审计员 ',
          description: ' 只读审计平台配置 ',
          permissionCodes: [permissionRead.code, permissionRoleRead.code],
        },
      ],
    ])
  })

  it('权限以资源树展示，勾选资源分组会级联选择其下全部权限', async () => {
    const form = mountForm()
    expect(form.find('[role="tree"]').exists()).toBe(true)
    expect(form.text()).toContain('平台用户')
    expect(form.text()).toContain('platform:user:read')
    const group = form
      .findAll('[role="treeitem"]')
      .find((item) => item.attributes('aria-label') === '平台用户，2 项权限')
    if (!group) throw new Error('未找到平台用户权限分组')
    await group.trigger('click')
    await flushPromises()
    expect(form.text()).toContain('已选择 2 项权限')
    await form.get('#role-code').setValue('platform.auditor')
    await form.get('#role-name').setValue('平台审计员')
    await form.get('form').trigger('submit')
    await flushPromises()
    expect(form.emitted('submit')).toEqual([
      [
        {
          code: 'platform.auditor',
          name: '平台审计员',
          description: '',
          permissionCodes: [permissionRead.code, permissionCreate.code],
        },
      ],
    ])
  })

  it('创建时至少选择一个权限，未选择时聚焦权限区域', async () => {
    const form = mountForm()
    await form.get('#role-code').setValue('platform.auditor')
    await form.get('#role-name').setValue('平台审计员')
    await form.get('form').trigger('submit')
    await flushPromises()
    expect(form.emitted('submit')).toBeUndefined()
    expect(form.get('#role-permission-error').text()).toBe('请至少选择一个权限。')
    expect(document.activeElement).toBe(form.get('#role-permission').element)
  })

  it('编辑时编码不可修改，描述可清空', async () => {
    const form = mountForm({ role, boundPermissions: [permissionRead] })
    await flushPromises()
    expect(form.find('.permission-field').exists()).toBe(true)
    expect(form.text()).toContain('角色权限')
    expect(form.text()).toContain('已选择 1 项权限')
    expect((form.get('#role-code').element as HTMLInputElement).disabled).toBe(true)
    expect((form.get('#role-code').element as HTMLInputElement).value).toBe('platform.auditor')
    expect((form.get('#role-description').element as HTMLTextAreaElement).value).toBe(
      '只读审计平台配置',
    )
    await form.get('#role-name').setValue('平台审计员（更新）')
    await form.get('#role-description').setValue('')
    await form.get('form').trigger('submit')
    await flushPromises()
    expect(form.emitted('submit')).toEqual([
      [
        {
          code: 'platform.auditor',
          name: '平台审计员（更新）',
          description: '',
          permissionCodes: [permissionRead.code],
        },
      ],
    ])
  })

  it('编辑回填当前已绑定权限，支持增删并提交最终权限集合', async () => {
    const form = mountForm({
      role,
      boundPermissions: [permissionRead, permissionCreate],
    })
    await flushPromises()
    expect(form.text()).toContain('已选择 2 项权限')
    const readNode = form
      .findAll('[role="treeitem"]')
      .find((item) => item.text().includes(permissionRead.code))
    expect(readNode?.attributes('aria-checked')).toBe('true')
    await selectPermission(form, permissionCreate.code)
    expect(form.text()).toContain('已选择 1 项权限')
    await selectPermission(form, permissionRoleRead.code)
    expect(form.text()).toContain('已选择 2 项权限')
    await form.get('form').trigger('submit')
    await flushPromises()
    expect(form.emitted('submit')).toEqual([
      [
        {
          code: 'platform.auditor',
          name: '平台审计员',
          description: '只读审计平台配置',
          permissionCodes: [permissionRead.code, permissionRoleRead.code],
        },
      ],
    ])
  })

  it('编辑允许清空全部权限并提交空数组', async () => {
    const form = mountForm({ role, boundPermissions: [permissionRead] })
    await flushPromises()
    await selectPermission(form, permissionRead.code)
    expect(form.text()).toContain('已选择 0 项权限')
    await form.get('form').trigger('submit')
    await flushPromises()
    expect(form.emitted('submit')).toEqual([
      [
        {
          code: 'platform.auditor',
          name: '平台审计员',
          description: '只读审计平台配置',
          permissionCodes: [],
        },
      ],
    ])
    expect(form.find('#role-permission-error').exists()).toBe(false)
  })

  it('编辑时权限目录加载中、失败或为空均禁用保存并可重试', async () => {
    const loading = mountForm({ role, permissions: [], permissionsLoading: true })
    expect(loading.text()).toContain('正在加载权限数据')
    expect((submitButton(loading, '保存修改').element as HTMLButtonElement).disabled).toBe(true)
    loading.unmount()
    const failed = mountForm({
      role,
      permissions: [],
      permissionsError: '没有执行此操作的权限，请联系平台管理员。',
    })
    expect(failed.text()).toContain('权限列表加载失败')
    expect(failed.text()).toContain('没有执行此操作的权限')
    expect((submitButton(failed, '保存修改').element as HTMLButtonElement).disabled).toBe(true)
    await submitButton(failed, '重试加载权限').trigger('click')
    expect(failed.emitted('retryPermissions')).toHaveLength(1)
    await failed.setProps({ permissionsError: '', permissions })
    expect((submitButton(failed, '保存修改').element as HTMLButtonElement).disabled).toBe(false)
    await failed.setProps({ permissions: [] })
    expect(failed.text()).toContain('暂无可分配权限')
    expect((submitButton(failed, '保存修改').element as HTMLButtonElement).disabled).toBe(true)
  })

  it('编辑时已绑定权限加载中或失败禁用保存，重试加载后回填勾选', async () => {
    const loading = mountForm({ role, boundPermissionsLoading: true })
    expect(loading.text()).toContain('正在加载权限数据')
    expect((submitButton(loading, '保存修改').element as HTMLButtonElement).disabled).toBe(true)
    loading.unmount()
    const failed = mountForm({
      role,
      boundPermissionsError: '没有执行此操作的权限，请联系平台管理员。',
    })
    expect(failed.text()).toContain('已绑定权限加载失败')
    expect(failed.text()).toContain('没有执行此操作的权限')
    expect((submitButton(failed, '保存修改').element as HTMLButtonElement).disabled).toBe(true)
    await submitButton(failed, '重试加载权限').trigger('click')
    expect(failed.emitted('retryPermissions')).toHaveLength(1)
    await failed.setProps({ boundPermissionsError: '', boundPermissions: [permissionRead] })
    await flushPromises()
    expect(failed.text()).toContain('已选择 1 项权限')
    expect((submitButton(failed, '保存修改').element as HTMLButtonElement).disabled).toBe(false)
  })

  it('编辑权限同步中断后锁定表单并允许直接重试同步', async () => {
    const form = mountForm({
      role,
      boundPermissions: [permissionRead],
      bindingProgress: { total: 2 },
      error: '角色信息已更新，但权限同步未完成（剩余 2 项）。请重试。',
    })
    await flushPromises()
    expect((form.get('#role-name').element as HTMLInputElement).disabled).toBe(true)
    expect((form.get('#role-description').element as HTMLTextAreaElement).disabled).toBe(true)
    expect(form.text()).toContain('权限同步未完成')
    expect(form.text()).toContain('2 项权限尚未完成同步')
    expect(submitButton(form, '重试同步权限').attributes('disabled')).toBeUndefined()
    await submitButton(form, '重试同步权限').trigger('click')
    await flushPromises()
    expect(form.emitted('submit')).toEqual([
      [
        {
          code: 'platform.auditor',
          name: '平台审计员',
          description: '只读审计平台配置',
          permissionCodes: [permissionRead.code],
        },
      ],
    ])
  })

  it('服务端编码冲突显示在对应字段并聚焦，修改后自动收起', async () => {
    const form = mountForm()
    await selectPermission(form, permissionRead.code)
    await form.get('#role-code').setValue('platform.auditor')
    await form.get('#role-name').setValue('平台审计员')
    await form.get('form').trigger('submit')
    await flushPromises()
    await form.setProps({ codeConflict: true })
    await flushPromises()
    expect(form.get('#role-code-error').text()).toBe('该角色编码已存在，请使用其他编码。')
    expect(document.activeElement).toBe(form.get('#role-code').element)
    expect(form.find('.form-error').exists()).toBe(false)
    await form.get('#role-code').setValue('platform.audit')
    expect(form.find('#role-code-error').exists()).toBe(false)
  })

  it('服务端普通错误保留输入并在表单顶部提示', async () => {
    const form = mountForm({ error: '没有执行此操作的权限，请联系平台管理员。' })
    await form.get('#role-code').setValue('platform.auditor')
    await form.get('#role-name').setValue('平台审计员')
    await flushPromises()
    expect(form.get('.form-error').text()).toContain('没有执行此操作的权限')
    expect((form.get('#role-code').element as HTMLInputElement).value).toBe('platform.auditor')
  })

  it('提交期间禁用输入与按钮并忽略重复提交', async () => {
    const form = mountForm({ pending: true })
    for (const selector of ['#role-code', '#role-name', '#role-description']) {
      expect((form.get(selector).element as HTMLInputElement).disabled).toBe(true)
    }
    for (const button of form.findAll('button')) {
      expect((button.element as HTMLButtonElement).disabled).toBe(true)
    }
    await form.get('form').trigger('submit')
    await flushPromises()
    expect(form.emitted('submit')).toBeUndefined()
  })

  it('权限目录加载中禁用创建并显示加载状态', () => {
    const form = mountForm({ permissions: [], permissionsLoading: true })
    expect(form.text()).toContain('正在加载可分配权限')
    expect((submitButton(form).element as HTMLButtonElement).disabled).toBe(true)
  })

  it('权限目录加载失败展示错误与重试入口，空权限展示空状态', async () => {
    const form = mountForm({
      permissions: [],
      permissionsError: '没有执行此操作的权限，请联系平台管理员。',
    })
    expect(form.text()).toContain('权限列表加载失败')
    expect(form.text()).toContain('没有执行此操作的权限')
    expect((submitButton(form).element as HTMLButtonElement).disabled).toBe(true)
    await submitButton(form, '重试加载权限').trigger('click')
    expect(form.emitted('retryPermissions')).toHaveLength(1)
    await form.setProps({ permissionsError: '' })
    expect(form.text()).toContain('暂无可绑定权限')
    await submitButton(form, '重新加载权限').trigger('click')
    expect(form.emitted('retryPermissions')).toHaveLength(2)
  })

  it('角色创建后权限绑定失败会锁定表单并允许直接重试绑定', async () => {
    const form = mountForm()
    await form.get('#role-code').setValue('platform.auditor')
    await form.get('#role-name').setValue('平台审计员')
    await selectPermission(form, permissionRead.code)
    await form.setProps({
      bindingProgress: { total: 2 },
      error: '角色已创建，但权限绑定未完成（共 2 项）。请重试。',
    })
    await flushPromises()
    expect((form.get('#role-code').element as HTMLInputElement).disabled).toBe(true)
    expect((form.get('#role-name').element as HTMLInputElement).disabled).toBe(true)
    expect(form.text()).toContain('权限绑定未完成')
    expect(form.text()).toContain('共 2 项')
    expect(form.text()).toContain('2 项权限尚未完成绑定')
    expect(submitButton(form, '重试绑定权限').attributes('disabled')).toBeUndefined()
    await submitButton(form, '重试绑定权限').trigger('click')
    await flushPromises()
    expect(form.emitted('submit')).toEqual([
      [
        {
          code: 'platform.auditor',
          name: '平台审计员',
          description: '',
          permissionCodes: [permissionRead.code],
        },
      ],
    ])
  })
})
