import { afterEach, describe, expect, it } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import type { VueWrapper } from '@vue/test-utils'
import UserForm from '@/components/users/UserForm.vue'
import type { User } from '@/types/user'

const user: User = {
  id: '9223372036854775807',
  username: 'alice.admin',
  email: 'alice@example.com',
  display_name: 'Alice',
  status: 'active',
  created_at: '2026-12-31T00:00:00Z',
  updated_at: '2026-12-31T00:00:00Z',
}
let wrapper: VueWrapper | undefined
const mountForm = (props: Record<string, unknown> = {}) => {
  wrapper = mount(UserForm, {
    attachTo: document.body,
    props: {
      user: null,
      pending: false,
      error: '',
      usernameConflict: false,
      emailConflict: false,
      ...props,
    },
  })
  return wrapper
}
afterEach(() => {
  wrapper?.unmount()
  wrapper = undefined
  document.body.innerHTML = ''
})

describe('用户表单', () => {
  it('空表单提交聚焦错误摘要并关联字段错误', async () => {
    const form = mountForm()
    await form.get('form').trigger('submit')
    await flushPromises()
    const summary = form.get('[aria-label="请修正表单错误"]')
    expect(document.activeElement).toBe(summary.element)
    expect(form.emitted('submit')).toBeUndefined()
    expect(form.get('#user-username-error').text()).toContain('用户名须为 3–32 位')
    expect(form.get('#user-email-error').text()).toContain('有效的邮箱地址')
    expect(form.get('#user-username').attributes('aria-invalid')).toBe('true')
    expect(form.get('#user-username').attributes('aria-describedby')).toBe('user-username-error')
    expect(form.get('#user-email').attributes('aria-describedby')).toBe('user-email-error')
  })

  it('失焦校验单项错误，提交后聚焦对应字段', async () => {
    const form = mountForm()
    await form.get('#user-username').setValue('alice.admin')
    await form.get('#user-email').setValue('bad')
    await form.get('#user-email').trigger('blur')
    await flushPromises()
    expect(form.get('#user-email-error').text()).toContain('有效的邮箱地址')
    await form.get('form').trigger('submit')
    await flushPromises()
    expect(document.activeElement).toBe(form.get('#user-email').element)
    expect(form.emitted('submit')).toBeUndefined()
  })

  it('有效输入提交原始表单值，由 API 层统一规范化', async () => {
    const form = mountForm()
    await form.get('#user-username').setValue(' New.User ')
    await form.get('#user-email').setValue(' New.User@Example.COM ')
    await form.get('#user-display-name').setValue(' 新用户 ')
    await form.get('form').trigger('submit')
    await flushPromises()
    expect(form.emitted('submit')).toEqual([
      [{ username: ' New.User ', email: ' New.User@Example.COM ', display_name: ' 新用户 ' }],
    ])
  })

  it('编辑时用户名不可修改，显示名称可清空', async () => {
    const form = mountForm({ user })
    expect((form.get('#user-username').element as HTMLInputElement).disabled).toBe(true)
    expect((form.get('#user-username').element as HTMLInputElement).value).toBe('alice.admin')
    await form.get('#user-email').setValue('new@example.com')
    await form.get('#user-display-name').setValue('')
    await form.get('form').trigger('submit')
    await flushPromises()
    expect(form.emitted('submit')).toEqual([
      [{ username: 'alice.admin', email: 'new@example.com', display_name: '' }],
    ])
  })

  it('服务端冲突显示在对应字段并聚焦，修改后自动收起', async () => {
    const form = mountForm()
    await form.get('#user-username').setValue('alice.admin')
    await form.get('#user-email').setValue('alice@example.com')
    await form.get('form').trigger('submit')
    await flushPromises()
    await form.setProps({ usernameConflict: true })
    await flushPromises()
    expect(form.get('#user-username-error').text()).toBe('该用户名已存在，请使用其他用户名。')
    expect(document.activeElement).toBe(form.get('#user-username').element)
    expect(form.find('.form-error').exists()).toBe(false)
    await form.get('#user-username').setValue('other.user')
    expect(form.find('#user-username-error').exists()).toBe(false)
    await form.setProps({ usernameConflict: false, emailConflict: true })
    await flushPromises()
    expect(form.get('#user-email-error').text()).toBe('该邮箱已被其他用户使用，请更换邮箱。')
    expect(document.activeElement).toBe(form.get('#user-email').element)
    await form.get('#user-email').setValue('other@example.com')
    expect(form.find('#user-email-error').exists()).toBe(false)
  })

  it('服务端普通错误保留输入并在表单顶部提示', async () => {
    const form = mountForm({ error: '没有执行此操作的权限。' })
    await form.get('#user-username').setValue('alice.admin')
    await form.get('#user-email').setValue('alice@example.com')
    await flushPromises()
    expect(form.get('.form-error').text()).toContain('没有执行此操作的权限')
    expect((form.get('#user-username').element as HTMLInputElement).value).toBe('alice.admin')
  })

  it('提交期间禁用输入与按钮并忽略重复提交', async () => {
    const form = mountForm({ pending: true })
    for (const selector of ['#user-username', '#user-email', '#user-display-name']) {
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
