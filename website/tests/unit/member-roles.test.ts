import { beforeEach, describe, expect, it, vi } from 'vitest'
import { effectScope, nextTick } from 'vue'
import { useMemberRoles } from '@/composables/useMemberRoles'
import * as api from '@/api/member-roles'
import type { Member } from '@/types/member'
import type { Role } from '@/types/role'

vi.mock('@/api/member-roles', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@/api/member-roles')>()),
  listMemberRoles: vi.fn(),
  listAssignableTenantRoles: vi.fn(),
  assignMemberRole: vi.fn(),
  unassignMemberRole: vi.fn(),
}))

const roleA: Role = {
  id: '5001',
  tenant_id: '1001',
  code: 'role-a',
  name: '角色 A',
  description: null,
  status: 'active',
  is_system: false,
  created_at: '2026-12-31T00:00:00Z',
  updated_at: '2026-12-31T00:00:00Z',
  version: 1,
}
const roleB: Role = { ...roleA, id: '5002', code: 'role-b', name: '角色 B' }
const roleSystem: Role = {
  ...roleA,
  id: '5003',
  code: 'role-system',
  name: '系统角色',
  is_system: true,
}
const roleDisabled: Role = {
  ...roleA,
  id: '5004',
  code: 'role-disabled',
  name: '停用角色',
  status: 'disabled',
}
const member: Member = {
  id: '4001',
  tenant_id: '1001',
  user_id: '2001',
  status: 'active',
  created_at: '2026-12-31T00:00:00Z',
  updated_at: '2026-12-31T00:00:00Z',
}
const disabledMember: Member = { ...member, status: 'disabled' }
const removedMember: Member = { ...member, status: 'removed' }
const deferred = <T>() => {
  let resolve!: (value: T) => void
  let reject!: (reason?: unknown) => void
  const promise = new Promise<T>((done, fail) => {
    resolve = done
    reject = fail
  })
  return { promise, resolve, reject }
}
const setup = () => {
  const scope = effectScope()
  const state = scope.run(useMemberRoles)!
  return { scope, state }
}
beforeEach(() => {
  vi.resetAllMocks()
  vi.mocked(api.listMemberRoles).mockResolvedValue([roleA])
  vi.mocked(api.listAssignableTenantRoles).mockResolvedValue([
    roleA,
    roleB,
    roleSystem,
    roleDisabled,
  ])
  vi.mocked(api.assignMemberRole).mockResolvedValue(undefined)
  vi.mocked(api.unassignMemberRole).mockResolvedValue(undefined)
})

describe('成员角色请求生命周期', () => {
  it('打开弹窗并行加载已分配与目录，只提供未分配 active 角色', async () => {
    const { scope, state } = setup()
    state.open(member)
    await vi.waitFor(() => expect(state.assignedLoading.value).toBe(false))
    await vi.waitFor(() => expect(state.catalogLoading.value).toBe(false))
    expect(state.target.value).toEqual(member)
    expect(state.assigned.value).toEqual([roleA])
    expect(state.catalog.value).toEqual([roleA, roleB, roleSystem, roleDisabled])
    expect(state.availableRoles.value).toEqual([roleB, roleSystem])
    expect(api.listMemberRoles).toHaveBeenCalledWith(member.id, expect.any(AbortSignal))
    expect(api.listAssignableTenantRoles).toHaveBeenCalledWith(expect.any(AbortSignal))
    scope.stop()
  })

  it('已分配与目录加载失败分别提示并可独立重试', async () => {
    vi.mocked(api.listMemberRoles).mockRejectedValueOnce({
      code: 'AUTH.PERMISSION_DENIED',
      status: 403,
    })
    vi.mocked(api.listAssignableTenantRoles).mockRejectedValueOnce({ status: 500 })
    const { scope, state } = setup()
    state.open(member)
    await vi.waitFor(() => expect(state.assignedError.value).toContain('没有执行此操作的权限'))
    await vi.waitFor(() => expect(state.catalogError.value).toContain('暂不可用'))
    expect(state.assigned.value).toEqual([])
    expect(state.catalog.value).toEqual([])
    vi.mocked(api.listMemberRoles).mockResolvedValueOnce([roleA])
    vi.mocked(api.listAssignableTenantRoles).mockResolvedValueOnce([roleB, roleDisabled])
    await Promise.all([state.retryAssigned(), state.retryCatalog()])
    expect(state.assignedError.value).toBe('')
    expect(state.catalogError.value).toBe('')
    expect(state.assigned.value).toEqual([roleA])
    expect(state.availableRoles.value).toEqual([roleB])
    scope.stop()
  })

  it('关闭或切换目标时取消旧请求且迟到结果不覆盖新状态', async () => {
    const firstAssigned = deferred<Role[]>()
    const firstCatalog = deferred<Role[]>()
    vi.mocked(api.listMemberRoles)
      .mockReturnValueOnce(firstAssigned.promise)
      .mockResolvedValueOnce([roleB])
    vi.mocked(api.listAssignableTenantRoles)
      .mockReturnValueOnce(firstCatalog.promise)
      .mockResolvedValueOnce([roleB, roleSystem])
    const { scope, state } = setup()
    state.open(member)
    const firstSignal = vi.mocked(api.listMemberRoles).mock.calls[0]![1]!
    const firstCatalogSignal = vi.mocked(api.listAssignableTenantRoles).mock.calls[0]![0]!
    state.open(disabledMember)
    expect(firstSignal.aborted).toBe(true)
    expect(firstCatalogSignal.aborted).toBe(true)
    await vi.waitFor(() => expect(state.assigned.value).toEqual([roleB]))
    await vi.waitFor(() => expect(state.catalog.value).toEqual([roleB, roleSystem]))
    firstAssigned.resolve([roleA])
    firstCatalog.resolve([roleA])
    await nextTick()
    expect(state.target.value).toEqual(disabledMember)
    expect(state.assigned.value).toEqual([roleB])
    expect(state.catalog.value).toEqual([roleB, roleSystem])
    state.close()
    expect(state.target.value).toBeNull()
    scope.stop()
  })

  it('分配期间阻止重复提交并保持写互斥，成功后乐观更新并刷新', async () => {
    const pending = deferred<void>()
    vi.mocked(api.assignMemberRole).mockReturnValueOnce(pending.promise)
    const { scope, state } = setup()
    state.open(member)
    await vi.waitFor(() => expect(state.catalogLoading.value).toBe(false))
    expect(await state.assign()).toBe(false)
    expect(api.assignMemberRole).not.toHaveBeenCalled()
    state.selectRole(roleB.id)
    const task = state.assign()
    expect(state.saving.value).toBe(true)
    expect(state.assigning.value).toBe(true)
    state.close()
    expect(state.target.value).toEqual(member)
    expect(await state.assign()).toBe(false)
    expect(api.assignMemberRole).toHaveBeenCalledTimes(1)
    const signal = vi.mocked(api.assignMemberRole).mock.calls[0]![2]!
    vi.mocked(api.listMemberRoles).mockResolvedValueOnce([roleA, roleB])
    pending.resolve()
    await expect(task).resolves.toBe(true)
    expect(signal.aborted).toBe(false)
    expect(state.saving.value).toBe(false)
    expect(state.assigning.value).toBe(false)
    expect(state.selectedRoleId.value).toBeNull()
    expect(state.assigned.value).toEqual([roleA, roleB])
    expect(state.availableRoles.value).toEqual([roleSystem])
    expect(state.success.value).toContain('已分配')
    expect(api.listMemberRoles).toHaveBeenCalledTimes(2)
    state.close()
    expect(state.target.value).toBeNull()
    scope.stop()
  })

  it('停用或已移除成员不可分配新角色但可查看与取消', async () => {
    vi.mocked(api.listMemberRoles).mockResolvedValueOnce([roleA])
    const { scope, state } = setup()
    state.open(disabledMember)
    await vi.waitFor(() => expect(state.assignedLoading.value).toBe(false))
    state.selectRole(roleB.id)
    expect(await state.assign()).toBe(false)
    expect(api.assignMemberRole).not.toHaveBeenCalled()
    expect(state.assigned.value).toEqual([roleA])
    state.requestUnassign(roleA)
    expect(await state.confirmUnassign()).toBe(true)
    expect(api.unassignMemberRole).toHaveBeenCalledWith(
      disabledMember.id,
      roleA.id,
      expect.any(AbortSignal),
    )
    vi.mocked(api.listMemberRoles).mockResolvedValueOnce([])
    vi.mocked(api.unassignMemberRole).mockResolvedValueOnce(undefined)
    state.open(removedMember)
    await vi.waitFor(() => expect(state.assigned.value).toEqual([]))
    state.selectRole(roleB.id)
    expect(await state.assign()).toBe(false)
    scope.stop()
  })

  it('分配失败保留选择和错误上下文，可重试成功', async () => {
    vi.mocked(api.assignMemberRole).mockRejectedValueOnce({
      code: 'ROLE.ASSIGNMENT_TARGET_INVALID',
      status: 422,
      requestId: 'req-assign-1',
    })
    const { scope, state } = setup()
    state.open(member)
    await vi.waitFor(() => expect(state.catalogLoading.value).toBe(false))
    state.selectRole(roleB.id)
    expect(await state.assign()).toBe(false)
    expect(state.mutationError.value).toContain('仅启用中的成员')
    expect(state.mutationError.value).toContain('req-assign-1')
    expect(state.selectedRoleId.value).toBe(roleB.id)
    expect(state.assigned.value).toEqual([roleA])
    expect(state.success.value).toBe('')
    expect(state.saving.value).toBe(false)
    vi.mocked(api.listMemberRoles).mockResolvedValueOnce([roleA, roleB])
    expect(await state.assign()).toBe(true)
    expect(state.mutationError.value).toBe('')
    expect(state.assigned.value).toEqual([roleA, roleB])
    scope.stop()
  })

  it('取消分配需行内确认，取消不发请求，确认成功后移除并刷新', async () => {
    const pending = deferred<void>()
    vi.mocked(api.unassignMemberRole).mockReturnValueOnce(pending.promise)
    const { scope, state } = setup()
    state.open(member)
    await vi.waitFor(() => expect(state.assigned.value).toEqual([roleA]))
    state.requestUnassign(roleA)
    state.cancelUnassign()
    expect(state.confirmingRole.value).toBeNull()
    expect(api.unassignMemberRole).not.toHaveBeenCalled()
    state.requestUnassign(roleA)
    const task = state.confirmUnassign()
    expect(state.saving.value).toBe(true)
    expect(state.unassigningId.value).toBe(roleA.id)
    expect(await state.confirmUnassign()).toBe(false)
    expect(api.unassignMemberRole).toHaveBeenCalledTimes(1)
    vi.mocked(api.listMemberRoles).mockResolvedValueOnce([])
    pending.resolve()
    await expect(task).resolves.toBe(true)
    expect(state.confirmingRole.value).toBeNull()
    expect(state.unassigningId.value).toBeNull()
    expect(state.assigned.value).toEqual([])
    expect(state.availableRoles.value).toEqual([roleA, roleB, roleSystem])
    expect(state.success.value).toContain('取消分配')
    expect(api.listMemberRoles).toHaveBeenCalledTimes(2)
    scope.stop()
  })

  it('取消失败保留确认区与错误并支持重试', async () => {
    vi.mocked(api.unassignMemberRole).mockRejectedValueOnce({ status: 500 })
    const { scope, state } = setup()
    state.open(member)
    await vi.waitFor(() => expect(state.assigned.value).toEqual([roleA]))
    state.requestUnassign(roleA)
    expect(await state.confirmUnassign()).toBe(false)
    expect(state.confirmingRole.value).toEqual(roleA)
    expect(state.assigned.value).toEqual([roleA])
    expect(state.mutationError.value).toContain('暂不可用')
    expect(state.success.value).toBe('')
    expect(state.saving.value).toBe(false)
    vi.mocked(api.listMemberRoles).mockResolvedValueOnce([])
    expect(await state.confirmUnassign()).toBe(true)
    expect(state.confirmingRole.value).toBeNull()
    expect(state.assigned.value).toEqual([])
    scope.stop()
  })

  it('写入成功后刷新失败分开反馈，保留成功与乐观结果', async () => {
    const { scope, state } = setup()
    state.open(member)
    await vi.waitFor(() => expect(state.assigned.value).toEqual([roleA]))
    state.selectRole(roleB.id)
    vi.mocked(api.listMemberRoles).mockRejectedValueOnce({ status: 500 })
    expect(await state.assign()).toBe(true)
    expect(state.success.value).toContain('已分配')
    expect(state.mutationError.value).toBe('')
    expect(state.assigned.value).toEqual([roleA, roleB])
    expect(state.assignedError.value).toContain('暂不可用')
    vi.mocked(api.listMemberRoles).mockResolvedValueOnce([roleA, roleB])
    await state.retryAssigned()
    expect(state.assignedError.value).toBe('')
    expect(state.assigned.value).toEqual([roleA, roleB])
    scope.stop()
  })

  it('卸载取消读写请求，迟到写入不播报且不刷新列表', async () => {
    const pending = deferred<void>()
    vi.mocked(api.assignMemberRole).mockReturnValueOnce(pending.promise)
    const { scope, state } = setup()
    state.open(member)
    await vi.waitFor(() => expect(state.catalogLoading.value).toBe(false))
    state.selectRole(roleB.id)
    const task = state.assign()
    const signal = vi.mocked(api.assignMemberRole).mock.calls[0]![2]!
    scope.stop()
    expect(signal.aborted).toBe(true)
    pending.resolve()
    await expect(task).resolves.toBe(false)
    expect(state.success.value).toBe('')
    expect(state.assigned.value).toEqual([roleA])
    expect(api.listMemberRoles).toHaveBeenCalledTimes(1)
  })
})
