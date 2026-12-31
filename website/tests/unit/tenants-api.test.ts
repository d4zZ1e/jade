import { afterEach, describe, expect, it, vi } from 'vitest'
import { AxiosError, AxiosHeaders } from 'axios'
import { httpClient } from '@/api/client'
import {
  createTenant,
  getTenant,
  listTenants,
  tenantErrorMessage,
  updateTenant,
} from '@/api/tenants'
import { normalizeTenantCode, validateTenantCode, validateTenantName } from '@/types/tenant'

const tenant = {
  id: '9223372036854775807',
  code: 'acme',
  name: '测试租户',
  status: 'active',
  created_at: '2026-12-31T00:00:00Z',
  updated_at: '2026-12-31T00:00:00Z',
}
const pagination = { page: 2, page_size: 20, total: 21, total_pages: 2, has_next: false }
const originalAdapter = httpClient.defaults.adapter
const respond = (data: unknown, extra: Record<string, unknown> = {}, status = 200) => {
  const adapter = vi.fn(async (config) => {
    const response = {
      data: JSON.stringify({
        code: 200,
        message: 'success',
        data,
        request_id: 'request-test',
        ...extra,
      }),
      config,
      status,
      statusText: String(status),
      headers: new AxiosHeaders(),
    }
    if (status >= 400) throw new AxiosError('failed', undefined, config, undefined, response)
    return response
  })
  httpClient.defaults.adapter = adapter
  return adapter
}
afterEach(() => {
  httpClient.defaults.adapter = originalAdapter
})

describe('租户 API 契约', () => {
  it('保留顶层分页与字符串 ID，只发送支持的查询和取消信号', async () => {
    const adapter = respond([tenant], { pagination })
    const controller = new AbortController()
    await expect(
      listTenants(
        { page: 2, page_size: 20, sort: '-created_at', status: 'active' },
        controller.signal,
      ),
    ).resolves.toEqual({ items: [tenant], pagination })
    expect(adapter.mock.calls[0]![0]).toMatchObject({
      method: 'get',
      url: '/api/v1/tenants',
      params: { page: 2, page_size: 20, sort: '-created_at', status: 'active' },
      signal: controller.signal,
    })
  })
  it('全部状态时省略 status，空列表仍保留零总数', async () => {
    const empty = { ...pagination, page: 1, total: 0, total_pages: 0 }
    const adapter = respond([], { pagination: empty })
    await expect(listTenants({ page: 1, page_size: 20, sort: 'name' })).resolves.toEqual({
      items: [],
      pagination: empty,
    })
    expect(adapter.mock.calls[0]![0].params).not.toHaveProperty('status')
  })
  it('创建只发送规范化的编码与名称', async () => {
    const adapter = respond(tenant)
    await expect(createTenant({ code: ' ACME.Team ', name: ' 测试租户 ' })).resolves.toEqual(tenant)
    const config = adapter.mock.calls[0]![0]
    expect(config.method).toBe('post')
    expect(JSON.parse(config.data)).toEqual({ code: 'acme.team', name: '测试租户' })
  })
  it('读取最新详情，编辑仅提交名称，启停仅提交状态', async () => {
    const adapter = respond(tenant)
    await getTenant(tenant.id)
    await updateTenant(tenant.id, { name: ' 新名称 ' })
    await updateTenant(tenant.id, { status: 'disabled' })
    expect(
      adapter.mock.calls.map(([config]) => [
        config.method,
        config.url,
        config.data && JSON.parse(config.data),
      ]),
    ).toEqual([
      ['get', `/api/v1/tenants/${tenant.id}`, undefined],
      ['patch', `/api/v1/tenants/${tenant.id}`, { name: '新名称' }],
      ['patch', `/api/v1/tenants/${tenant.id}`, { status: 'disabled' }],
    ])
  })
  it.each(['../x', '0', '9223372036854775808'])('非法路径 ID %s 不发送请求', async (id) => {
    const adapter = respond(tenant)
    await expect(getTenant(id)).rejects.toThrow('ID 格式')
    expect(adapter).not.toHaveBeenCalled()
  })
  it.each([
    undefined,
    null,
    { ...pagination, page_size: 101 },
    { ...pagination, total: -1 },
    { ...pagination, page: 1.5 },
  ])('拒绝缺失或损坏分页 %j', async (value) => {
    respond([tenant], { pagination: value })
    await expect(listTenants({ page: 1, page_size: 20, sort: 'name' })).rejects.toThrow(
      '响应格式异常',
    )
  })
  it.each([
    { ...tenant, id: 922 },
    { ...tenant, status: 'removed' },
    { ...tenant, created_at: 'bad' },
  ])('拒绝损坏租户 %j', async (value) => {
    respond(value)
    await expect(getTenant(tenant.id)).rejects.toThrow('响应格式异常')
  })
  it('403 中文错误保留 request ID，业务层不显示登录错误', async () => {
    respond(null, { code: 'AUTH.PERMISSION_DENIED' }, 403)
    const error = await listTenants({ page: 1, page_size: 20, sort: 'name' }).catch(
      (cause: unknown) => cause,
    )
    expect(tenantErrorMessage(error)).toContain('没有执行此操作的权限')
    expect(tenantErrorMessage(error)).toContain('request-test')
  })
  it.each([
    [404, '不存在'],
    [429, '过于频繁'],
    [500, '暂不可用'],
    [422, '不符合要求'],
  ])('HTTP %s 提供业务提示', (status, text) => {
    expect(tenantErrorMessage({ status })).toContain(text)
  })
})

describe('租户表单校验', () => {
  it('仅将 ASCII 大写转换为小写并去除首尾空白', () => {
    expect(normalizeTenantCode(' ACME.Team ')).toBe('acme.team')
    expect(validateTenantCode(' ACME.Team ')).toBe('')
  })
  it.each(['', 'ab', '_team', '租户test', 'abc def', 'a'.repeat(65)])('拒绝非法编码 %s', (value) =>
    expect(validateTenantCode(value)).not.toBe(''),
  )
  it('名称按 Unicode 字符校验，支持 128 个字符', () => {
    expect(validateTenantName('  ')).not.toBe('')
    expect(validateTenantName('名'.repeat(129))).not.toBe('')
    expect(validateTenantName('😀'.repeat(128))).toBe('')
  })
})
