import { beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope, nextTick } from 'vue'
import { useMembers } from '@/composables/useMembers'
import * as api from '@/api/members'
import type { Member } from '@/types/member'

vi.mock('@/api/members', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/api/members')>()),
  listMembers: vi.fn(),
  createMember: vi.fn(),
  updateMember: vi.fn(),
  restoreMember: vi.fn(),
}))
const member: Member = {
  id: '9223372036854775807',
  tenant_id: '9007199254740994',
  user_id: '9007199254740993',
  status: 'active',
  created_at: '2026-12-31T00:00:00Z',
  updated_at: '2026-12-31T00:00:00Z',
}
const result = (items = [member], total = 1, page = 1) => ({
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
  const state = scope.run(useMembers)!
  return { scope, state }
}
beforeEach(() => {
  vi.clearAllMocks()
  vi.mocked(api.listMembers).mockResolvedValue(result())
  vi.mocked(api.createMember).mockResolvedValue(member)
  vi.mocked(api.updateMember).mockResolvedValue(member)
  vi.mocked(api.restoreMember).mockResolvedValue(member)
})

describe('成员请求生命周期', () => {
  it('旧请求被取消且延迟结果不覆盖最新筛选', async () => {
    const first = deferred<ReturnType<typeof result>>()
    vi.mocked(api.listMembers).mockReturnValueOnce(first.promise)
    const { scope, state } = setup()
    const signal = vi.mocked(api.listMembers).mock.calls[0]![1]!
    state.setStatus('removed')
    await vi.waitFor(() => expect(state.items.value).toEqual([member]))
    expect(signal.aborted).toBe(true)
    first.resolve(result([{ ...member, status: 'disabled' }]))
    await nextTick()
    expect(state.items.value[0]?.status).toBe('active')
    scope.stop()
  })

  it('状态与每页数变化回到首页并合并为一次查询，保留默认排序', async () => {
    const { scope, state } = setup()
    await vi.waitFor(() => expect(state.loading.value).toBe(false))
    state.query.page = 3
    state.setPageSize(50)
    state.setStatus('removed')
    await vi.waitFor(() => expect(api.listMembers).toHaveBeenCalledTimes(2))
    expect(vi.mocked(api.listMembers).mock.calls[1]![0]).toEqual({
      page: 1,
      page_size: 50,
      sort: '-created_at',
      status: 'removed',
    })
    scope.stop()
  })

  it('页码越界回退至有效页', async () => {
    const { scope, state } = setup()
    await nextTick()
    vi.mocked(api.listMembers)
      .mockResolvedValueOnce(result([], 21, 3))
      .mockResolvedValueOnce(result([member], 21, 2))
    state.query.page = 3
    await vi.waitFor(() => expect(state.query.page).toBe(2))
    await vi.waitFor(() => expect(state.items.value).toEqual([member]))
    expect(vi.mocked(api.listMembers).mock.calls.at(-1)![0].page).toBe(2)
    scope.stop()
  })

  it('列表失败与空数据不同，重试可恢复', async () => {
    vi.mocked(api.listMembers).mockRejectedValueOnce({ status: 403 })
    const { scope, state } = setup()
    await vi.waitFor(() => expect(state.error.value).toContain('权限'))
    expect(state.pagination.value).toBeNull()
    await state.load()
    expect(state.error.value).toBe('')
    expect(state.items.value).toEqual([member])
    scope.stop()
  })

  it('添加冲突与用户不存在映射为字段状态，可修正后重试', async () => {
    vi.mocked(api.createMember)
      .mockRejectedValueOnce({ code: 'MEMBER.ALREADY_EXISTS', status: 409 })
      .mockRejectedValueOnce({ code: 'MEMBER.USER_NOT_FOUND', status: 404 })
    const { scope, state } = setup()
    state.openEditor()
    expect(await state.saveMember({ user_id: member.user_id })).toBe(false)
    expect(state.duplicateMember.value).toBe(true)
    expect(state.userNotFound.value).toBe(false)
    expect(state.editorOpen.value).toBe(true)
    expect(await state.saveMember({ user_id: '9007199254740995' })).toBe(false)
    expect(state.duplicateMember.value).toBe(false)
    expect(state.userNotFound.value).toBe(true)
    expect(state.editorOpen.value).toBe(true)
    expect(await state.saveMember({ user_id: '9007199254740996' })).toBe(true)
    expect(state.editorOpen.value).toBe(false)
    expect(state.success.value).toContain('已添加')
    expect(api.createMember).toHaveBeenCalledTimes(3)
    scope.stop()
  })

  it('第一页之外的创建成功后回到第一页并刷新', async () => {
    const { scope, state } = setup()
    await vi.waitFor(() => expect(state.loading.value).toBe(false))
    vi.mocked(api.listMembers).mockResolvedValue(result([member], 21))
    state.query.page = 2
    await vi.waitFor(() => expect(api.listMembers).toHaveBeenCalledTimes(2))
    state.openEditor()
    expect(await state.saveMember({ user_id: member.user_id })).toBe(true)
    await vi.waitFor(() => expect(state.query.page).toBe(1))
    await vi.waitFor(() => expect(api.listMembers).toHaveBeenCalledTimes(3))
    expect(vi.mocked(api.listMembers).mock.calls.at(-1)![0].page).toBe(1)
    scope.stop()
  })

  it('启停、移除与恢复只提交目标状态并分别调用对应接口', async () => {
    const { scope, state } = setup()
    state.openStatus(member)
    expect(state.action.value?.kind).toBe('disable')
    state.closeAction()
    expect(await state.confirmAction()).toBe(false)
    state.openStatus(member)
    expect(await state.confirmAction()).toBe(true)
    expect(api.updateMember).toHaveBeenLastCalledWith(
      member.id,
      { status: 'disabled' },
      expect.any(AbortSignal),
    )
    state.openStatus({ ...member, status: 'disabled' })
    expect(await state.confirmAction()).toBe(true)
    expect(api.updateMember).toHaveBeenLastCalledWith(
      member.id,
      { status: 'active' },
      expect.any(AbortSignal),
    )
    state.openRemove(member)
    expect(await state.confirmAction()).toBe(true)
    expect(api.updateMember).toHaveBeenLastCalledWith(
      member.id,
      { status: 'removed' },
      expect.any(AbortSignal),
    )
    const removed = { ...member, status: 'removed' as const }
    state.openRemove(removed)
    state.openStatus(removed)
    state.openRestore(member)
    expect(state.action.value).toBeNull()
    state.openRestore(removed)
    expect(state.action.value?.kind).toBe('restore')
    expect(await state.confirmAction()).toBe(true)
    expect(api.restoreMember).toHaveBeenCalledWith(member.id, expect.any(AbortSignal))
    scope.stop()
  })

  it('状态操作失败保留弹窗和错误，不关闭操作上下文', async () => {
    vi.mocked(api.updateMember).mockRejectedValueOnce({
      code: 'MEMBER.INVALID_TRANSITION',
      status: 409,
    })
    const { scope, state } = setup()
    state.openRemove(member)
    expect(await state.confirmAction()).toBe(false)
    expect(state.action.value?.kind).toBe('remove')
    expect(state.mutationError.value).toContain('当前成员状态不支持')
    expect(state.success.value).toBe('')
    scope.stop()
  })

  it('写入成功后列表刷新失败不被显示为写入失败', async () => {
    const { scope, state } = setup()
    await nextTick()
    state.openEditor()
    vi.mocked(api.listMembers).mockRejectedValueOnce({ status: 500 })
    expect(await state.saveMember({ user_id: member.user_id })).toBe(true)
    expect(state.success.value).toContain('已添加')
    expect(state.error.value).toContain('暂不可用')
    expect(state.mutationError.value).toBe('')
    scope.stop()
  })

  it('卸载取消请求，延迟写入没有通知或刷新副作用', async () => {
    const pending = deferred<Member>()
    vi.mocked(api.createMember).mockReturnValueOnce(pending.promise)
    const { scope, state } = setup()
    state.openEditor()
    const task = state.saveMember({ user_id: member.user_id })
    const signal = vi.mocked(api.createMember).mock.calls[0]![1]!
    scope.stop()
    expect(signal.aborted).toBe(true)
    pending.resolve(member)
    expect(await task).toBe(false)
    expect(state.success.value).toBe('')
    expect(api.listMembers).toHaveBeenCalledOnce()
  })
})
