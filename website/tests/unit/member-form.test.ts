import { afterEach, describe, expect, it } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import type { VueWrapper } from '@vue/test-utils'
import MemberForm from '@/components/members/MemberForm.vue'

let wrapper: VueWrapper | undefined
const mountForm = (props: Record<string, unknown> = {}) => {
  wrapper = mount(MemberForm, {
    attachTo: document.body,
    props: {
      pending: false,
      error: '',
      duplicateMember: false,
      userNotFound: false,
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

describe('成员表单', () => {
  it('空表单提交聚焦用户 ID 并关联字段错误', async () => {
    const form = mountForm()
    await form.get('form').trigger('submit')
    await flushPromises()
    expect(document.activeElement).toBe(form.get('#member-user-id').element)
    expect(form.emitted('submit')).toBeUndefined()
    expect(form.get('#member-user-id-error').text()).toContain('用户 ID')
    expect(form.get('#member-user-id').attributes('aria-invalid')).toBe('true')
    expect(form.get('#member-user-id').attributes('aria-describedby')).toBe('member-user-id-error')
  })

  it('失焦校验非法 ID，修正后清除错误', async () => {
    const form = mountForm()
    await form.get('#member-user-id').setValue('9223372036854775808')
    await form.get('#member-user-id').trigger('blur')
    await flushPromises()
    expect(form.get('#member-user-id-error').text()).toContain('不超过 9223372036854775807')
    await form.get('#member-user-id').setValue('9007199254740993')
    expect(form.find('#member-user-id-error').exists()).toBe(false)
  })

  it('有效输入提交原始值，由 API 层统一去除首尾空白', async () => {
    const form = mountForm()
    await form.get('#member-user-id').setValue(' 9007199254740993 ')
    await form.get('form').trigger('submit')
    await flushPromises()
    expect(form.emitted('submit')).toEqual([[{ user_id: ' 9007199254740993 ' }]])
  })

  it('服务端重复成员与用户不存在显示在字段并聚焦，修改后自动收起', async () => {
    const form = mountForm()
    await form.get('#member-user-id').setValue('9007199254740993')
    await form.get('form').trigger('submit')
    await flushPromises()
    await form.setProps({ duplicateMember: true })
    await flushPromises()
    expect(form.get('#member-user-id-error').text()).toBe('该用户已是当前租户成员，请勿重复添加。')
    expect(document.activeElement).toBe(form.get('#member-user-id').element)
    expect(form.find('.form-error').exists()).toBe(false)
    await form.get('#member-user-id').setValue('9007199254740994')
    expect(form.find('#member-user-id-error').exists()).toBe(false)
    await form.setProps({ duplicateMember: false })
    await form.get('#member-user-id').setValue('9007199254740993')
    await form.get('form').trigger('submit')
    await flushPromises()
    await form.setProps({ userNotFound: true })
    await flushPromises()
    expect(form.get('#member-user-id-error').text()).toBe('未找到该用户，请检查用户 ID 后重试。')
    expect(document.activeElement).toBe(form.get('#member-user-id').element)
  })

  it('服务端普通错误保留输入并在表单顶部提示', async () => {
    const form = mountForm({ error: '没有执行此操作的权限。' })
    await form.get('#member-user-id').setValue('9007199254740993')
    await flushPromises()
    expect(form.get('.form-error').text()).toContain('没有执行此操作的权限')
    expect((form.get('#member-user-id').element as HTMLInputElement).value).toBe('9007199254740993')
  })

  it('提交期间禁用输入与按钮并忽略重复提交', async () => {
    const form = mountForm({ pending: true })
    expect((form.get('#member-user-id').element as HTMLInputElement).disabled).toBe(true)
    for (const button of form.findAll('button')) {
      expect((button.element as HTMLButtonElement).disabled).toBe(true)
    }
    await form.get('form').trigger('submit')
    await flushPromises()
    expect(form.emitted('submit')).toBeUndefined()
  })
})
