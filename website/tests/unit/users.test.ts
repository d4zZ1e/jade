import { beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope, nextTick } from 'vue'
import { useUsers } from '@/composables/useUsers'
import * as api from '@/api/users'
import type { User } from '@/types/user'

vi.mock('@/api/users', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/api/users')>()),
  listUsers: vi.fn(),
  getUser: vi.fn(),
  createUser: vi.fn(),
  updateUser: vi.fn(),
}))
const user: User = {
  id: '9223372036854775807',
  username: 'alice.admin',
  email: 'alice@example.com',
  display_name: 'Alice',
  status: 'active',
  created_at: '2026-12-31T00:00:00Z',
  updated_at: '2026-12-31T00:00:00Z',
}
const result = (items = [user], total = 1, page = 1) => ({
  items,
  pagination: { page, page_size: 20, total, total_pages: Math.ceil(total / 20), has_next: false },
})
const deferred = <T>() => {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((done) => {
    resolve = done
  })
  return { promise, resolve }
}
const setup = () => {
  const scope = effectScope()
  const state = scope.run(useUsers)!
  return { scope, state }
}
beforeEach(() => {
  vi.clearAllMocks()
  vi.mocked(api.listUsers).mockResolvedValue(result())
  vi.mocked(api.getUser).mockResolvedValue(user)
  vi.mocked(api.createUser).mockResolvedValue(user)
  vi.mocked(api.updateUser).mockResolvedValue(user)
})

describe('用户请求生命周期', () => {
  it('旧请求被取消且延迟结果不覆盖最新筛选', async () => {
    const first = deferred<ReturnType<typeof result>>()
    vi.mocked(api.listUsers).mockReturnValueOnce(first.promise)
    const { scope, state } = setup()
    const signal = vi.mocked(api.listUsers).mock.calls[0]![1]!
    state.setStatus('disabled')
    await vi.waitFor(() => expect(state.items.value).toEqual([user]))
    expect(signal.aborted).toBe(true)
    first.resolve(result([{ ...user, display_name: '过期结果' }]))
    await nextTick()
    expect(state.items.value[0]?.display_name).toBe('Alice')
    scope.stop()
  })
  it('状态与每页数变化回到首页并合并为一次查询，保留默认排序', async () => {
    const { scope, state } = setup()
    await vi.waitFor(() => expect(state.loading.value).toBe(false))
    state.query.page = 3
    state.setPageSize(50)
    state.setStatus('active')
    await vi.waitFor(() => expect(api.listUsers).toHaveBeenCalledTimes(2))
    expect(vi.mocked(api.listUsers).mock.calls[1]![0]).toEqual({
      page: 1,
      page_size: 50,
      sort: '-created_at',
      status: 'active',
    })
    scope.stop()
  })
  it('页码越界回退至有效页', async () => {
    const { scope, state } = setup()
    await nextTick()
    vi.mocked(api.listUsers)
      .mockResolvedValueOnce(result([], 21, 3))
      .mockResolvedValueOnce(result([user], 21, 2))
    state.query.page = 3
    await vi.waitFor(() => expect(state.query.page).toBe(2))
    await vi.waitFor(() => expect(state.items.value).toEqual([user]))
    expect(vi.mocked(api.listUsers).mock.calls.at(-1)![0].page).toBe(2)
    scope.stop()
  })
  it('列表失败与空数据不同，重试可恢复', async () => {
    vi.mocked(api.listUsers).mockRejectedValueOnce({ status: 403 })
    const { scope, state } = setup()
    await vi.waitFor(() => expect(state.error.value).toContain('权限'))
    expect(state.pagination.value).toBeNull()
    await state.load()
    expect(state.error.value).toBe('')
    expect(state.items.value).toEqual([user])
    scope.stop()
  })
  it('详情关闭或切换后旧结果不得回写', async () => {
    const detail = deferred<User>()
    vi.mocked(api.getUser).mockReturnValueOnce(detail.promise)
    const { scope, state } = setup()
    state.openEditor(user)
    state.closeEditor()
    state.openEditor()
    detail.resolve(user)
    await nextTick()
    expect(state.editingUser.value).toBeNull()
    expect(state.editingId.value).toBeNull()
    scope.stop()
  })
  it('详情失败允许重试，未加载完成不能提交', async () => {
    vi.mocked(api.getUser).mockRejectedValueOnce({ status: 404 })
    const { scope, state } = setup()
    state.openEditor(user)
    expect(await state.saveUser({ username: 'x', email: 'x@example.com', display_name: '' })).toBe(
      false,
    )
    await vi.waitFor(() => expect(state.detailError.value).toContain('不存在'))
    await state.loadDetail()
    expect(state.editingUser.value).toEqual(user)
    scope.stop()
  })
  it('提交互斥，冲突字段可区分并可在修正后重试', async () => {
    const pending = deferred<User>()
    vi.mocked(api.createUser).mockReturnValueOnce(pending.promise)
    const { scope, state } = setup()
    state.openEditor()
    const input = { username: 'alice', email: 'alice@example.com', display_name: 'Alice' }
    const first = state.saveUser(input)
    expect(await state.saveUser(input)).toBe(false)
    state.closeEditor()
    expect(state.editorOpen.value).toBe(true)
    pending.resolve(user)
    expect(await first).toBe(true)
    expect(api.createUser).toHaveBeenCalledOnce()
    expect(state.editorOpen.value).toBe(false)
    state.openEditor()
    vi.mocked(api.createUser).mockRejectedValueOnce({ code: 'USER.USERNAME_CONFLICT' })
    expect(await state.saveUser(input)).toBe(false)
    expect(state.usernameConflict.value).toBe(true)
    expect(state.emailConflict.value).toBe(false)
    expect(state.editorOpen.value).toBe(true)
    vi.mocked(api.createUser).mockRejectedValueOnce({ code: 'USER.EMAIL_CONFLICT' })
    expect(await state.saveUser(input)).toBe(false)
    expect(state.usernameConflict.value).toBe(false)
    expect(state.emailConflict.value).toBe(true)
    expect(await state.saveUser({ ...input, email: 'other@example.com' })).toBe(true)
    scope.stop()
  })
  it('写入成功后列表失败不能被显示为提交失败', async () => {
    const { scope, state } = setup()
    await nextTick()
    state.openEditor()
    vi.mocked(api.listUsers).mockRejectedValueOnce({ status: 500 })
    expect(
      await state.saveUser({ username: 'alice', email: 'alice@example.com', display_name: '' }),
    ).toBe(true)
    expect(state.success.value).toContain('已创建')
    expect(state.error.value).toContain('暂不可用')
    expect(state.mutationError.value).toBe('')
    scope.stop()
  })
  it('编辑仅更新邮箱与显示名称，清空显示名称提交 null，启停仅发送状态', async () => {
    const { scope, state } = setup()
    state.openEditor(user)
    await vi.waitFor(() => expect(state.editingUser.value).toEqual(user))
    await state.saveUser({ username: 'not-writable', email: 'new@example.com', display_name: '  ' })
    expect(api.updateUser).toHaveBeenLastCalledWith(
      user.id,
      { email: 'new@example.com', display_name: null },
      expect.any(AbortSignal),
    )
    state.openStatus(user)
    state.closeStatus()
    expect(await state.confirmStatus()).toBe(false)
    state.openStatus(user)
    await state.confirmStatus()
    expect(api.updateUser).toHaveBeenLastCalledWith(
      user.id,
      { status: 'disabled' },
      expect.any(AbortSignal),
    )
    scope.stop()
  })
  it('卸载取消所有请求，延迟写入没有通知或刷新副作用', async () => {
    const pending = deferred<User>()
    vi.mocked(api.createUser).mockReturnValueOnce(pending.promise)
    const { scope, state } = setup()
    state.openEditor()
    const task = state.saveUser({
      username: 'alice',
      email: 'alice@example.com',
      display_name: '',
    })
    const signal = vi.mocked(api.createUser).mock.calls[0]![1]!
    scope.stop()
    expect(signal.aborted).toBe(true)
    pending.resolve(user)
    expect(await task).toBe(false)
    expect(state.success.value).toBe('')
    expect(api.listUsers).toHaveBeenCalledOnce()
  })
})
