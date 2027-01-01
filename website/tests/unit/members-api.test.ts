import { afterEach, describe, expect, it, vi } from 'vitest'
import { AxiosError, AxiosHeaders } from 'axios'
import { httpClient } from '@/api/client'
import {
  createMember,
  getMember,
  listMembers,
  memberErrorMessage,
  restoreMember,
  updateMember,
} from '@/api/members'
import { normalizeMemberUserId, validateMemberUserId } from '@/types/member'

const member = {
  id: '9223372036854775807',
  tenant_id: '9007199254740994',
  user_id: '9007199254740993',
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

describe('成员 API 契约', () => {
  it('保留顶层分页与字符串 ID，只发送支持的查询和取消信号', async () => {
    const adapter = respond([member], { pagination })
    const controller = new AbortController()
    await expect(
      listMembers(
        { page: 2, page_size: 20, sort: '-created_at', status: 'removed' },
        controller.signal,
      ),
    ).resolves.toEqual({ items: [member], pagination })
    expect(adapter.mock.calls[0]![0]).toMatchObject({
      method: 'get',
      url: '/api/v1/tenant/members',
      params: { page: 2, page_size: 20, sort: '-created_at', status: 'removed' },
      signal: controller.signal,
    })
  })

  it('全部状态时省略 status，空列表仍保留零总数', async () => {
    const empty = { ...pagination, page: 1, total: 0, total_pages: 0 }
    const adapter = respond([], { pagination: empty })
    await expect(listMembers({ page: 1, page_size: 20, sort: '-created_at' })).resolves.toEqual({
      items: [],
      pagination: empty,
    })
    expect(adapter.mock.calls[0]![0].params).not.toHaveProperty('status')
  })

  it('创建只提交规范化后的 user_id，不提交 tenant_id 或状态', async () => {
    const adapter = respond(member)
    await expect(createMember({ user_id: ' 9007199254740993 ' })).resolves.toEqual(member)
    expect(adapter.mock.calls[0]![0].method).toBe('post')
    expect(adapter.mock.calls[0]![0].url).toBe('/api/v1/tenant/members')
    expect(JSON.parse(adapter.mock.calls[0]![0].data)).toEqual({
      user_id: '9007199254740993',
    })
  })

  it('详情、状态更新与恢复使用作用域内成员路径，恢复不发送请求体', async () => {
    const adapter = respond(member)
    await getMember(member.id)
    await updateMember(member.id, { status: 'disabled' })
    await updateMember(member.id, { status: 'removed' })
    await restoreMember(member.id)
    expect(
      adapter.mock.calls.map(([config]) => [
        config.method,
        config.url,
        config.data === undefined ? undefined : JSON.parse(config.data),
      ]),
    ).toEqual([
      ['get', `/api/v1/tenant/members/${member.id}`, undefined],
      ['patch', `/api/v1/tenant/members/${member.id}`, { status: 'disabled' }],
      ['patch', `/api/v1/tenant/members/${member.id}`, { status: 'removed' }],
      ['post', `/api/v1/tenant/members/${member.id}/restore`, undefined],
    ])
  })

  it.each(['../x', '0', '9223372036854775808'])('非法路径 ID %s 不发送请求', async (id) => {
    const adapter = respond(member)
    await expect(getMember(id)).rejects.toThrow('ID 格式')
    await expect(updateMember(id, { status: 'active' })).rejects.toThrow('ID 格式')
    await expect(restoreMember(id)).rejects.toThrow('ID 格式')
    expect(adapter).not.toHaveBeenCalled()
  })

  it.each([
    undefined,
    null,
    { ...pagination, page_size: 101 },
    { ...pagination, total: -1 },
    { ...pagination, page: 1.5 },
  ])('拒绝缺失或损坏分页 %j', async (value) => {
    respond([member], { pagination: value })
    await expect(listMembers({ page: 1, page_size: 20, sort: '-created_at' })).rejects.toThrow(
      '响应格式异常',
    )
  })

  it.each([
    { ...member, id: 922 },
    { ...member, tenant_id: '0' },
    { ...member, user_id: '9223372036854775808' },
    { ...member, status: 'paused' },
    { ...member, created_at: 'bad' },
  ])('拒绝损坏成员 %j', async (value) => {
    respond(value)
    await expect(getMember(member.id)).rejects.toThrow('响应格式异常')
  })

  it('403 中文错误保留 request ID，不显示登录错误', async () => {
    respond(null, { code: 'AUTH.PERMISSION_DENIED' }, 403)
    const error = await listMembers({
      page: 1,
      page_size: 20,
      sort: '-created_at',
    }).catch((cause: unknown) => cause)
    expect(memberErrorMessage(error)).toContain('没有执行此操作的权限')
    expect(memberErrorMessage(error)).toContain('request-test')
  })

  it.each([
    [{ code: 'MEMBER.ALREADY_EXISTS', status: 409 }, '已是当前租户成员'],
    [{ code: 'MEMBER.USER_NOT_FOUND', status: 404 }, '用户不存在'],
    [{ code: 'MEMBER.INVALID_TRANSITION', status: 409 }, '当前成员状态不支持'],
    [{ code: 'MEMBER.NOT_FOUND', status: 404 }, '成员不存在'],
    [{ code: 'TENANT.ACCESS_DENIED', status: 403 }, '无法访问该租户'],
    [{ status: 429 }, '过于频繁'],
    [{ status: 500 }, '暂不可用'],
    [{ status: 422 }, '不符合要求'],
  ])('错误 %j 提供业务提示', (error, text) => {
    expect(memberErrorMessage(error)).toContain(text)
  })
})

describe('成员用户 ID 校验', () => {
  it('去除首尾空白并接受合法 Snowflake 字符串', () => {
    expect(normalizeMemberUserId(' 9007199254740993 ')).toBe('9007199254740993')
    expect(validateMemberUserId(' 9007199254740993 ')).toBe('')
    expect(validateMemberUserId('9223372036854775807')).toBe('')
  })

  it.each(['', '0', '0123', '-1', 'abc', '9223372036854775808', '1'.repeat(20)])(
    '拒绝非法用户 ID %s',
    (value) => expect(validateMemberUserId(value)).not.toBe(''),
  )
})
