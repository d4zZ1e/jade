import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import type { VueWrapper } from '@vue/test-utils'
import { AxiosHeaders } from 'axios'
import type { AxiosAdapter, AxiosResponse, InternalAxiosRequestConfig } from 'axios'
import { httpClient } from '@/api/client'
import { tenantErrorMessage } from '@/api/tenants'
import TenantForm from '@/components/tenants/TenantForm.vue'
import {
  DEFAULT_LOCALE,
  LOCALE_STORAGE_KEY,
  SUPPORTED_LOCALES,
  currentLocale,
  documentTitleFor,
  formatDate,
  formatDateTime,
  formatNumber,
  initializeLocale,
  intlLocale,
  isAppLocale,
  locale,
  parseLocale,
  setLocale,
  t,
} from '@/i18n'
import { enUS } from '@/i18n/locales/en-US'
import { zhCN } from '@/i18n/locales/zh-CN'

const originalAdapter = httpClient.defaults.adapter
let wrapper: VueWrapper | undefined

const descriptionMeta = () => {
  let meta = document.querySelector<HTMLMetaElement>('meta[name="description"]')
  if (!meta) {
    meta = document.createElement('meta')
    meta.name = 'description'
    document.head.appendChild(meta)
  }
  return meta
}

beforeEach(() => {
  setLocale(DEFAULT_LOCALE)
  window.localStorage.clear()
  descriptionMeta().content = ''
})

afterEach(() => {
  wrapper?.unmount()
  wrapper = undefined
  document.body.innerHTML = ''
  setLocale(DEFAULT_LOCALE)
  window.localStorage.clear()
  httpClient.defaults.adapter = originalAdapter
})

describe('i18n 核心', () => {
  it('仅支持简体中文与 English，两种词典键完全一致', () => {
    expect(SUPPORTED_LOCALES).toEqual(['zh-CN', 'en-US'])
    expect(DEFAULT_LOCALE).toBe('zh-CN')
    expect(Object.keys(enUS).sort()).toEqual(Object.keys(zhCN).sort())
    expect(isAppLocale('zh-CN')).toBe(true)
    expect(isAppLocale('en-US')).toBe(true)
    expect(isAppLocale('zh-TW')).toBe(false)
    expect(isAppLocale('en')).toBe(false)
  })

  it('默认简体中文，切换英语后文案与占位参数同步变化', () => {
    expect(currentLocale.value).toBe('zh-CN')
    expect(intlLocale.value).toBe('zh-CN')
    expect(t('nav.tenants')).toBe('租户管理')
    expect(t('tenants.total', { count: 3 })).toBe('共 3 个租户')
    expect(t('common.requestId', { id: 'req-1' })).toBe('（请求 ID：req-1）')

    expect(setLocale('en-US')).toBe(true)
    expect(locale.value).toBe('en-US')
    expect(currentLocale.value).toBe('en-US')
    expect(intlLocale.value).toBe('en-US')
    expect(t('nav.tenants')).toBe('Tenant Management')
    expect(t('tenants.total', { count: 3 })).toBe('Total: 3 tenants')
    expect(t('common.requestId', { id: 'req-1' })).toBe(' (Request ID: req-1)')
    expect(t('common.nameWithDetail', { name: 'Acme', detail: 'acme' })).toBe('Acme (acme)')

    expect(setLocale('fr-FR')).toBe(false)
    expect(currentLocale.value).toBe('en-US')
  })

  it('解析合法偏好，损坏或不支持的值回退为简体中文', () => {
    expect(parseLocale(null)).toBe('zh-CN')
    expect(parseLocale('en-US')).toBe('en-US')
    expect(parseLocale(JSON.stringify({ locale: 'en-US' }))).toBe('en-US')
    expect(parseLocale(JSON.stringify({ locale: 'zh-CN' }))).toBe('zh-CN')
    expect(parseLocale('fr-FR')).toBe('zh-CN')
    expect(parseLocale(JSON.stringify({ locale: 'ja-JP' }))).toBe('zh-CN')
    expect(parseLocale('{broken')).toBe('zh-CN')
  })

  it('选择语言后持久化，初始化时恢复并同步文档语言与描述', () => {
    setLocale('en-US')
    expect(JSON.parse(window.localStorage.getItem(LOCALE_STORAGE_KEY)!)).toEqual({
      locale: 'en-US',
    })
    expect(document.documentElement.lang).toBe('en-US')
    expect(descriptionMeta().content).toBe('Jade Scaffold · Tenant Management Workspace')

    setLocale('zh-CN')
    expect(document.documentElement.lang).toBe('zh-CN')
    expect(descriptionMeta().content).toBe('Jade Scaffold · 租户管理工作台')

    window.localStorage.setItem(LOCALE_STORAGE_KEY, JSON.stringify({ locale: 'en-US' }))
    expect(initializeLocale()).toBe('en-US')
    expect(currentLocale.value).toBe('en-US')
    expect(document.documentElement.lang).toBe('en-US')

    window.localStorage.setItem(LOCALE_STORAGE_KEY, '{broken')
    expect(initializeLocale()).toBe('zh-CN')
    expect(document.documentElement.lang).toBe('zh-CN')
  })

  it('文档标题跟随翻译后的页面标题并保留应用名', () => {
    expect(documentTitleFor(t('nav.tenants'))).toBe('租户管理 · Jade Scaffold')
    setLocale('en-US')
    expect(documentTitleFor(t('nav.tenants'))).toBe('Tenant Management · Jade Scaffold')
    expect(documentTitleFor('')).toBe('Jade Scaffold')
  })

  it('日期、时间与数字按当前语言格式化', () => {
    const date = new Date(2026, 11, 31, 13, 5, 0)
    const dateOptions: Intl.DateTimeFormatOptions = {
      year: 'numeric',
      month: '2-digit',
      day: '2-digit',
    }
    const dateTimeOptions: Intl.DateTimeFormatOptions = {
      ...dateOptions,
      hour: '2-digit',
      minute: '2-digit',
      hour12: false,
    }
    const zhDate = new Intl.DateTimeFormat('zh-CN', dateOptions).format(date)
    const enDate = new Intl.DateTimeFormat('en-US', dateOptions).format(date)

    expect(formatDate(date)).toBe(zhDate)
    expect(formatDateTime(date)).toBe(
      new Intl.DateTimeFormat('zh-CN', dateTimeOptions).format(date),
    )
    expect(formatNumber(1234567.89)).toBe(new Intl.NumberFormat('zh-CN').format(1234567.89))

    setLocale('en-US')
    expect(formatDate(date)).toBe(enDate)
    expect(formatDate(date)).not.toBe(zhDate)
    expect(formatDateTime(date)).toBe(
      new Intl.DateTimeFormat('en-US', dateTimeOptions).format(date),
    )
    expect(formatNumber(1234567.89)).toBe(new Intl.NumberFormat('en-US').format(1234567.89))
  })

  it('HTTP 请求动态携带 Accept-Language，业务错误提示跟随语言切换', async () => {
    const adapter = vi.fn(async (config: InternalAxiosRequestConfig): Promise<AxiosResponse> => ({
      config,
      status: 200,
      statusText: 'OK',
      headers: new AxiosHeaders(),
      data: JSON.stringify({ code: 200, message: 'success', data: null }),
    })) as unknown as AxiosAdapter
    const spy = vi.fn(adapter)
    httpClient.defaults.adapter = spy

    await httpClient.get('/api/v1/tenants')
    expect(spy.mock.calls[0]![0].headers.get('Accept-Language')).toBe('zh-CN')
    expect(tenantErrorMessage({ status: 403 })).toContain('没有执行此操作的权限')

    setLocale('en-US')
    await httpClient.get('/api/v1/tenants')
    expect(spy.mock.calls[1]![0].headers.get('Accept-Language')).toBe('en-US')
    expect(tenantErrorMessage({ status: 403 })).toContain('You do not have permission')
  })

  it('表单校验与冲突提示在切换语言后即时更新', async () => {
    wrapper = mount(TenantForm, {
      attachTo: document.body,
      props: {
        tenant: null,
        pending: false,
        error: '',
        codeConflict: false,
      },
    })
    await wrapper.get('form').trigger('submit')
    await flushPromises()
    expect(wrapper.get('#tenant-code-error').text()).toBe(zhCN['validation.tenantCode'])
    expect(wrapper.get('#tenant-name-error').text()).toBe(zhCN['validation.tenantName'])
    expect(wrapper.find('[aria-label="请修正表单错误"]').exists()).toBe(true)

    setLocale('en-US')
    await flushPromises()
    expect(wrapper.get('#tenant-code-error').text()).toBe(enUS['validation.tenantCode'])
    expect(wrapper.get('#tenant-name-error').text()).toBe(enUS['validation.tenantName'])
    expect(wrapper.find('[aria-label="Please fix the form errors"]').exists()).toBe(true)
    expect(wrapper.get('button[type="submit"]').text()).toBe('Create tenant')

    setLocale('zh-CN')
    await wrapper.get('#tenant-code').setValue('acme')
    await wrapper.get('#tenant-name').setValue('Acme')
    await wrapper.get('form').trigger('submit')
    await flushPromises()
    await wrapper.setProps({ codeConflict: true })
    await flushPromises()
    expect(wrapper.get('#tenant-code-error').text()).toBe(zhCN['tenantForm.codeConflict'])

    setLocale('en-US')
    await flushPromises()
    expect(wrapper.get('#tenant-code-error').text()).toBe(enUS['tenantForm.codeConflict'])
  })
})
