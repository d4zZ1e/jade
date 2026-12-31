import { afterEach, describe, expect, it } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import type { VueWrapper } from '@vue/test-utils'
import RoleForm from '@/components/roles/RoleForm.vue'
import type { Role } from '@/types/role'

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
let wrapper: VueWrapper | undefined
const mountForm = (props: Record<string, unknown> = {}) => {
  wrapper = mount(RoleForm, {
    attachTo: document.body,
    props: { role: null, pending: false, error: '', codeConflict: false, ...props },
  })
  return wrapper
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
    expect(form.get('#role-code').attributes('aria-invalid')).toBe('true')
    expect(form.get('#role-code').attributes('aria-describedby')).toBe('role-code-error')
    expect(form.get('#role-name').attributes('aria-describedby')).toBe('role-name-error')
  })

  it('失焦校验单项错误，提交后聚焦对应字段', async () => {
    const form = mountForm()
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
        },
      ],
    ])
  })

  it('编辑时编码不可修改，描述可清空', async () => {
    const form = mountForm({ role })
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
      [{ code: 'platform.auditor', name: '平台审计员（更新）', description: '' }],
    ])
  })

  it('服务端编码冲突显示在对应字段并聚焦，修改后自动收起', async () => {
    const form = mountForm()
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
})
