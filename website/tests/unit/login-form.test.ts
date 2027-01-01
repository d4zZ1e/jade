import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import type { VueWrapper } from '@vue/test-utils'
import { nextTick } from 'vue'
import { NForm } from 'naive-ui'
import type { FormInst } from 'naive-ui'
import LoginForm from '@/components/login/LoginForm.vue'
import * as service from '@/api/auth'
import { createPinia, setActivePinia } from 'pinia'
import { AUTH_SESSION_KEY } from '@/stores/auth'
import type { LoginResponse } from '@/types/login'
import { messageText, mountWithMessage } from './message-provider'

const tokens: LoginResponse = {
  token_type: 'Bearer',
  access_token: 'test-access',
  expires_in: 86400,
  refresh_token: 'test-refresh',
  refresh_expires_in: 1296000,
  user: { id: '9007199254740993', name: 'jade' },
  workspaces: [{ id: 'platform', scope: 'PLATFORM', name: '平台管理中心' }],
  defaultWorkspaceId: 'platform',
}
beforeEach(() => {
  sessionStorage.clear()
  setActivePinia(createPinia())
})

let wrapper: VueWrapper | undefined
const sampleSecret = '  local demo  '
const setup = async () => {
  wrapper = mountWithMessage(LoginForm, { attachTo: document.body })
  await wrapper.get('#login-username').setValue('  jade  ')
  await wrapper.get('#login-password').setValue(sampleSecret)
  return wrapper
}
const expectDisabled = (disabled: boolean) => {
  for (const control of wrapper!.findAll('input, button')) {
    expect((control.element as HTMLInputElement | HTMLButtonElement).disabled).toBe(disabled)
  }
}
const defer = <T>() => {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((done) => {
    resolve = done
  })
  return { promise, resolve }
}

afterEach(() => {
  wrapper?.unmount()
  wrapper = undefined
  document.body.innerHTML = ''
  vi.useRealTimers()
})

describe('登录表单', () => {
  it('校验信息只显示在对应输入框下方，提交后聚焦首个无效字段', async () => {
    wrapper = mountWithMessage(LoginForm, { attachTo: document.body })
    await wrapper.get('form').trigger('submit')
    await flushPromises()
    expect(wrapper.find('.login-errors').exists()).toBe(false)
    expect(wrapper.text()).not.toContain('请检查以下')
    for (const field of ['username', 'password']) {
      const input = wrapper.get(`#login-${field}`).element
      const error = wrapper.get(`#login-${field}-error`).element
      expect(input.compareDocumentPosition(error) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
      expect(error.closest('.n-form-item-feedback-wrapper')).not.toBe(null)
      expect(input.closest('.n-form-item')?.contains(error)).toBe(true)
    }
    expect(wrapper.get('#login-username').attributes('aria-invalid')).toBe('true')
    expect(wrapper.get('#login-username').attributes('aria-describedby')).toBe(
      'login-username-error',
    )
    expect(document.activeElement).toBe(wrapper.get('#login-username').element)
  })

  it('空字段及空白标识被拦截，行内错误完整显示且表单恢复可用', async () => {
    const submit = vi.spyOn(service, 'submitLogin')
    wrapper = mountWithMessage(LoginForm, { attachTo: document.body })
    await wrapper.get('form').trigger('submit')
    await flushPromises()
    expect(submit).not.toHaveBeenCalled()
    expectDisabled(false)
    expect(wrapper.find('.login-errors').exists()).toBe(false)
    expect(wrapper.find('#login-tenant').exists()).toBe(false)
    expect(wrapper.get('#login-username-error').text()).toBe('请输入用户名。')
    expect(wrapper.get('#login-password-error').text()).toBe('请输入密码。')
    expect(document.activeElement).toBe(wrapper.get('#login-username').element)
  })

  it('失焦校验只在字段下方显示，结果区不重复错误文案', async () => {
    wrapper = mountWithMessage(LoginForm, { attachTo: document.body })
    await wrapper.get('#login-password').trigger('focus')
    await wrapper.get('#login-password').trigger('blur')
    await flushPromises()
    expect(wrapper.get('#login-password-error').text()).toBe('请输入密码。')
    expect(wrapper.get('.login-status').text()).toBe('')
    expect(wrapper.get('.sr-only').text()).toBe('密码：请输入密码。')
  })

  it('单项缺失在解除禁用后聚焦对应字段，保留其他输入', async () => {
    const view = await setup()
    await view.get('#login-username').setValue('  ')
    await view.get('form').trigger('submit')
    await flushPromises()
    expectDisabled(false)
    expect(document.activeElement).toBe(view.get('#login-username').element)
    expect(view.find('.login-errors').exists()).toBe(false)
    expect((view.get('#login-password').element as HTMLInputElement).value).toBe(sampleSecret)
  })

  it('规范化用户名，密码原样传递，成功后持久化令牌与 Workspace 模型', async () => {
    const submit = vi.spyOn(service, 'submitLogin').mockResolvedValue(tokens)
    const persist = vi.spyOn(Storage.prototype, 'setItem')
    const view = await setup()
    await view.get('form').trigger('submit')
    await flushPromises()
    expect(submit).toHaveBeenCalledExactlyOnceWith(
      { username: 'jade', password: sampleSecret },
      expect.any(AbortSignal),
    )
    expect(persist).toHaveBeenCalledTimes(1)
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).not.toContain(sampleSecret)
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toContain('workspaces')
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toContain('selectedWorkspaceId')
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toContain('platform')
    expect(view.findComponent(LoginForm).emitted('authenticated')).toHaveLength(1)
    expect(view.get('[role="status"]').text()).toBe('')
    expect(messageText()).toContain('登录成功，正在进入工作空间。')
    expectDisabled(false)
  })

  it('切换密码显示状态且不改变密码值或触发表单提交', async () => {
    const view = await setup()
    const submit = vi.spyOn(service, 'submitLogin')
    const formSubmit = vi.fn()
    view.get('form').element.addEventListener('submit', formSubmit)

    expect(view.get('#login-password').attributes('type')).toBe('password')
    expect(view.get('.password-toggle').attributes('aria-label')).toBe('显示密码')
    expect(view.get('.password-toggle').attributes('aria-pressed')).toBe('false')

    await view.get('.password-toggle').trigger('click')
    expect(view.get('#login-password').attributes('type')).toBe('text')
    expect((view.get('#login-password').element as HTMLInputElement).value).toBe(sampleSecret)
    expect(view.get('.password-toggle').attributes('aria-label')).toBe('隐藏密码')
    expect(view.get('.password-toggle').attributes('aria-pressed')).toBe('true')

    await view.get('.password-toggle').trigger('click')
    await flushPromises()
    expect(view.get('#login-password').attributes('type')).toBe('password')
    expect((view.get('#login-password').element as HTMLInputElement).value).toBe(sampleSecret)
    expect(view.get('.password-toggle').attributes('aria-label')).toBe('显示密码')
    expect(view.get('.password-toggle').attributes('aria-pressed')).toBe('false')
    expect(formSubmit).not.toHaveBeenCalled()
    expect(submit).not.toHaveBeenCalled()
  })

  it('校验等待及处理期间使用同一个锁，重复提交只处理一次', async () => {
    const view = await setup()
    const validation = defer<Awaited<ReturnType<FormInst['validate']>>>()
    const validate = vi
      .spyOn(view.getComponent(NForm).vm, 'validate')
      .mockReturnValue(validation.promise)
    const completion = defer<LoginResponse>()
    const submit = vi.spyOn(service, 'submitLogin').mockReturnValue(completion.promise)
    const dispatch = () =>
      view.get('form').element.dispatchEvent(new Event('submit', { cancelable: true }))
    dispatch()
    dispatch()
    await nextTick()
    expectDisabled(true)
    expect(view.get('.login-submit').text()).toBe('登录中')
    expect(view.get('form').attributes('aria-busy')).toBe('true')
    expect(validate).toHaveBeenCalledTimes(1)
    expect(submit).not.toHaveBeenCalled()
    validation.resolve({ warnings: undefined })
    await flushPromises()
    dispatch()
    expect(submit).toHaveBeenCalledTimes(1)
    expectDisabled(true)
    expect(view.get('[role="status"]').element.closest('[aria-busy="true"]')).toBe(null)
    completion.resolve(tokens)
    await flushPromises()
    expectDisabled(false)
    await view.get('form').trigger('submit')
    await flushPromises()
    expect(submit).toHaveBeenCalledTimes(2)
  })

  it('处理失败恢复所有控件并允许重试', async () => {
    const submit = vi
      .spyOn(service, 'submitLogin')
      .mockRejectedValueOnce(new Error('用户名或密码不正确，请检查后重试。'))
      .mockResolvedValue(tokens)
    const view = await setup()
    await view.get('form').trigger('submit')
    await flushPromises()
    expect(view.get('[role="status"]').text()).toBe('用户名或密码不正确，请检查后重试。')
    expectDisabled(false)
    expect((view.get('#login-password').element as HTMLInputElement).value).toBe(sampleSecret)
    await view.get('form').trigger('submit')
    await flushPromises()
    expect(submit).toHaveBeenCalledTimes(2)
    expect(view.get('[role="status"]').text()).toBe('')
    expect(messageText()).toContain('登录成功，正在进入工作空间。')
  })

  it('卸载时取消请求且不保存会话', async () => {
    const view = await setup()
    const submit = vi.spyOn(service, 'submitLogin').mockImplementation(
      (_credentials, signal) =>
        new Promise((_resolve, reject) => {
          signal.addEventListener('abort', () => reject(signal.reason), { once: true })
        }),
    )
    await view.get('form').trigger('submit')
    await flushPromises()
    expect(submit).toHaveBeenCalledTimes(1)
    const signal = submit.mock.calls[0]![1]
    view.unmount()
    wrapper = undefined
    await flushPromises()
    expect(signal.aborted).toBe(true)
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
    expect(document.body.textContent).not.toContain('登录成功')
  })

  it('离开后晚返回的校验不能启动请求', async () => {
    const view = await setup()
    const validation = defer<Awaited<ReturnType<FormInst['validate']>>>()
    vi.spyOn(view.getComponent(NForm).vm, 'validate').mockReturnValue(validation.promise)
    const submit = vi.spyOn(service, 'submitLogin')
    await view.get('form').trigger('submit')
    view.unmount()
    wrapper = undefined
    validation.resolve({ warnings: undefined })
    await flushPromises()
    expect(submit).not.toHaveBeenCalled()
  })

  it('忽略取消的旧处理也不能在卸载后发布结果', async () => {
    const view = await setup()
    const completion = defer<LoginResponse>()
    const submit = vi.spyOn(service, 'submitLogin').mockReturnValue(completion.promise)
    await view.get('form').trigger('submit')
    await flushPromises()
    expect(submit).toHaveBeenCalledTimes(1)
    view.unmount()
    wrapper = undefined
    completion.resolve(tokens)
    await flushPromises()
    expect(document.body.textContent).not.toContain('登录成功')
    expect(sessionStorage.getItem(AUTH_SESSION_KEY)).toBe(null)
  })
})
