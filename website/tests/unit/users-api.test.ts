import { afterEach, describe, expect, it, vi } from 'vitest'
import { AxiosError, AxiosHeaders } from 'axios'
import { httpClient } from '@/api/client'
import { createUser, getUser, listUsers, updateUser, userErrorMessage } from '@/api/users'
import {
  normalizeEmail,
  normalizeUsername,
  validateDisplayName,
  validateEmail,
  validateUsername,
} from '@/types/user'

const user = {
  id: '9223372036854775807',
  username: 'alice.admin',
  email: 'alice@example.com',
  display_name: 'Alice',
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

describe('用户 API 契约', () => {
  it('保留顶层分页与字符串 ID，只发送支持的查询和取消信号', async () => {
    const adapter = respond([user], { pagination })
    const controller = new AbortController()
    await expect(
      listUsers(
        { page: 2, page_size: 20, sort: '-created_at', status: 'active' },
        controller.signal,
      ),
    ).resolves.toEqual({ items: [user], pagination })
    expect(adapter.mock.calls[0]![0]).toMatchObject({
      method: 'get',
      url: '/api/v1/users',
      params: { page: 2, page_size: 20, sort: '-created_at', status: 'active' },
      signal: controller.signal,
    })
  })
  it('全部状态时省略 status，空列表仍保留零总数', async () => {
    const empty = { ...pagination, page: 1, total: 0, total_pages: 0 }
    const adapter = respond([], { pagination: empty })
    await expect(listUsers({ page: 1, page_size: 20, sort: '-created_at' })).resolves.toEqual({
      items: [],
      pagination: empty,
    })
    expect(adapter.mock.calls[0]![0].params).not.toHaveProperty('status')
  })
  it('创建规范化用户名与邮箱，并省略空显示名称', async () => {
    const adapter = respond(user)
    await expect(
      createUser({
        username: ' Alice.Admin ',
        email: ' Alice@Example.COM ',
        display_name: ' Alice ',
      }),
    ).resolves.toEqual(user)
    expect(adapter.mock.calls[0]![0].method).toBe('post')
    expect(adapter.mock.calls[0]![0].url).toBe('/api/v1/users')
    expect(JSON.parse(adapter.mock.calls[0]![0].data)).toEqual({
      username: 'alice.admin',
      email: 'alice@example.com',
      display_name: 'Alice',
    })
    await createUser({ username: 'bob', email: 'bob@example.com', display_name: '   ' })
    expect(JSON.parse(adapter.mock.calls[1]![0].data)).toEqual({
      username: 'bob',
      email: 'bob@example.com',
    })
  })
  it('读取最新详情，编辑仅提交资料字段，启停仅提交状态', async () => {
    const adapter = respond(user)
    await getUser(user.id)
    await updateUser(user.id, { email: ' New@Example.COM ', display_name: ' 新名称 ' })
    await updateUser(user.id, { email: 'new@example.com', display_name: null })
    await updateUser(user.id, { status: 'disabled' })
    expect(
      adapter.mock.calls.map(([config]) => [
        config.method,
        config.url,
        config.data && JSON.parse(config.data),
      ]),
    ).toEqual([
      ['get', `/api/v1/users/${user.id}`, undefined],
      ['patch', `/api/v1/users/${user.id}`, { email: 'new@example.com', display_name: '新名称' }],
      ['patch', `/api/v1/users/${user.id}`, { email: 'new@example.com', display_name: null }],
      ['patch', `/api/v1/users/${user.id}`, { status: 'disabled' }],
    ])
  })
  it.each(['../x', '0', '9223372036854775808'])('非法路径 ID %s 不发送请求', async (id) => {
    const adapter = respond(user)
    await expect(getUser(id)).rejects.toThrow('ID 格式')
    expect(adapter).not.toHaveBeenCalled()
  })
  it.each([
    undefined,
    null,
    { ...pagination, page_size: 101 },
    { ...pagination, total: -1 },
    { ...pagination, page: 1.5 },
  ])('拒绝缺失或损坏分页 %j', async (value) => {
    respond([user], { pagination: value })
    await expect(listUsers({ page: 1, page_size: 20, sort: '-created_at' })).rejects.toThrow(
      '响应格式异常',
    )
  })
  it.each([
    { ...user, id: 922 },
    { ...user, display_name: undefined },
    { ...user, status: 'removed' },
    { ...user, created_at: 'bad' },
  ])('拒绝损坏用户 %j', async (value) => {
    respond(value)
    await expect(getUser(user.id)).rejects.toThrow('响应格式异常')
  })
  it('403 中文错误保留 request ID，业务层不显示登录错误', async () => {
    respond(null, { code: 'AUTH.PERMISSION_DENIED' }, 403)
    const error = await listUsers({ page: 1, page_size: 20, sort: '-created_at' }).catch(
      (cause: unknown) => cause,
    )
    expect(userErrorMessage(error)).toContain('没有执行此操作的权限')
    expect(userErrorMessage(error)).toContain('request-test')
  })
  it.each([
    [{ code: 'USER.USERNAME_CONFLICT', status: 409 }, '用户名已存在'],
    [{ code: 'USER.EMAIL_CONFLICT', status: 409 }, '邮箱已被其他用户使用'],
    [{ status: 404 }, '不存在'],
    [{ status: 429 }, '过于频繁'],
    [{ status: 500 }, '暂不可用'],
    [{ status: 422 }, '不符合要求'],
  ])('错误 %j 提供业务提示', (error, text) => {
    expect(userErrorMessage(error)).toContain(text)
  })
})

describe('用户表单校验', () => {
  it('仅将 ASCII 大写转换为小写并去除首尾空白', () => {
    expect(normalizeUsername(' Alice.Admin ')).toBe('alice.admin')
    expect(normalizeEmail(' Alice@Example.COM ')).toBe('alice@example.com')
    expect(validateUsername(' Alice.Admin ')).toBe('')
  })
  it.each(['', 'ab', '_alice', 'bad name', 'éclair', 'a'.repeat(33)])(
    '拒绝非法用户名 %s',
    (value) => expect(validateUsername(value)).not.toBe(''),
  )
  it.each([
    '',
    'missing-at.example.com',
    'a@b',
    'bad..dots@example.com',
    'user name@example.com',
    '.user@example.com',
    'user.@example.com',
    `a${'b'.repeat(64)}@example.com`,
    'user@-example.com',
    'user@@example.com',
    'user@example.c',
    'user@example.12',
  ])('拒绝非法邮箱 %s', (value) => expect(validateEmail(value)).not.toBe(''))
  it('接受合法邮箱并在校验前规范化', () => {
    expect(validateEmail('a@b.co')).toBe('')
    expect(validateEmail(' Alice+Tag@Example.COM ')).toBe('')
  })
  it('显示名称可留空并按 Unicode 字符校验 100 个字符', () => {
    expect(validateDisplayName('  ')).toBe('')
    expect(validateDisplayName('名'.repeat(101))).not.toBe('')
    expect(validateDisplayName('😀'.repeat(100))).toBe('')
  })
})
