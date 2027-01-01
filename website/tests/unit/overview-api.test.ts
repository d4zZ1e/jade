import { afterEach, describe, expect, it, vi } from 'vitest'
import { AxiosError, AxiosHeaders } from 'axios'
import { httpClient } from '@/api/client'
import { getTenantOverview, overviewErrorMessage } from '@/api/overview'
import type { TenantOverview } from '@/types/overview'

const overview: TenantOverview = {
  tenant_id: '1001',
  code: 'test-tenant',
  name: '测试租户',
  status: 'active',
  created_at: '2026-12-31T00:00:00Z',
  updated_at: '2027-01-01T08:30:00Z',
  runtime_seconds: 90061,
  member_count: 12,
  active_member_count: 9,
  disabled_member_count: 2,
  removed_member_count: 1,
  role_count: 4,
  active_role_count: 3,
  disabled_role_count: 1,
  system_role_count: 1,
  custom_role_count: 3,
  available_permission_count: 11,
  member_role_assignment_count: 7,
  role_permission_grant_count: 15,
}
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

describe('租户总览 API 契约', () => {
  it('读取当前租户总览并转发取消信号，不发送租户覆盖参数', async () => {
    const adapter = respond(overview)
    const controller = new AbortController()
    await expect(getTenantOverview(controller.signal)).resolves.toEqual(overview)
    expect(adapter.mock.calls[0]![0]).toMatchObject({
      method: 'get',
      url: '/api/v1/tenant/overview',
      signal: controller.signal,
    })
    expect(adapter.mock.calls[0]![0].params).toBeUndefined()
  })

  it.each([
    null,
    { ...overview, tenant_id: '0' },
    { ...overview, tenant_id: 1001 },
    { ...overview, code: 'Invalid_Code' },
    { ...overview, name: '   ' },
    { ...overview, name: '租'.repeat(129) },
    { ...overview, status: 'paused' },
    { ...overview, created_at: 'bad' },
    { ...overview, updated_at: undefined },
    { ...overview, runtime_seconds: -1 },
    { ...overview, member_count: 1.5 },
    { ...overview, active_role_count: '3' },
    { ...overview, role_permission_grant_count: undefined },
  ])('拒绝缺失或损坏的总览响应 %j', async (value) => {
    respond(value)
    await expect(getTenantOverview()).rejects.toThrow('响应格式异常')
  })

  it('403 中文错误保留 request ID', async () => {
    respond(null, { code: 'AUTH.PERMISSION_DENIED' }, 403)
    const error = await getTenantOverview().catch((cause: unknown) => cause)
    expect(overviewErrorMessage(error)).toContain('没有查看租户总览的权限')
    expect(overviewErrorMessage(error)).toContain('request-test')
  })

  it.each([
    [{ code: 'TENANT.NOT_FOUND', status: 404 }, '不存在或已不可用'],
    [{ code: 'TENANT.ACCESS_DENIED', status: 403 }, '无法访问该租户'],
    [{ status: 429 }, '过于频繁'],
    [{ status: 500 }, '暂不可用'],
    [{ status: 422 }, '不符合要求'],
    [{ status: 200 }, '检查网络'],
    [new Error('租户总览服务响应格式异常'), '响应格式异常'],
  ])('错误 %j 提供简短中文提示', (error, text) => {
    expect(overviewErrorMessage(error)).toContain(text)
  })
})
