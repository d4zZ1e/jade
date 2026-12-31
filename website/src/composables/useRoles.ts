import { onScopeDispose, reactive, ref, watch } from 'vue'
import axios from 'axios'
import {
  createRole,
  deleteRole,
  getRole,
  listRoles,
  roleErrorMessage,
  updateRole,
} from '@/api/roles'
import type { ApiError } from '@/api/client'
import type { Pagination, Role, RoleInput, RoleQuery, RoleStatus } from '@/types/role'

type MutationKind = 'editor' | 'status' | 'delete'

export const useRoles = () => {
  const query = reactive<RoleQuery>({ page: 1, page_size: 20, sort: '-created_at' })
  const items = ref<Role[]>([])
  const pagination = ref<Pagination | null>(null)
  const loading = ref(false)
  const error = ref('')
  const success = ref('')
  const saving = ref(false)
  const mutationError = ref('')
  const codeConflict = ref(false)
  const editorOpen = ref(false)
  const editingId = ref<string | null>(null)
  const editingRole = ref<Role | null>(null)
  const detailLoading = ref(false)
  const detailError = ref('')
  const statusTarget = ref<Role | null>(null)
  const deleteTarget = ref<Role | null>(null)
  let listController: AbortController | undefined
  let detailController: AbortController | undefined
  let mutationController: AbortController | undefined
  let disposed = false

  const load = async () => {
    listController?.abort()
    const controller = new AbortController()
    listController = controller
    loading.value = true
    error.value = ''
    items.value = []
    pagination.value = null
    try {
      const result = await listRoles({ ...query }, controller.signal)
      if (disposed || controller.signal.aborted) return
      const lastPage = Math.max(1, result.pagination.total_pages)
      if (query.page > lastPage) {
        query.page = lastPage
        return
      }
      items.value = result.items
      pagination.value = result.pagination
    } catch (cause) {
      if (!disposed && !controller.signal.aborted && !axios.isCancel(cause)) {
        error.value = roleErrorMessage(cause)
      }
    } finally {
      if (!disposed && listController === controller) loading.value = false
    }
  }
  watch(
    () => [query.page, query.page_size, query.sort, query.status],
    () => void load(),
    { immediate: true },
  )

  const setStatus = (status: RoleStatus | undefined) => {
    query.status = status
    query.page = 1
  }
  const setPageSize = (size: number) => {
    query.page_size = size
    query.page = 1
  }
  const clearMutationError = () => {
    mutationError.value = ''
    codeConflict.value = false
  }

  const loadDetail = async () => {
    if (!editingId.value) return
    detailController?.abort()
    const controller = new AbortController()
    detailController = controller
    detailLoading.value = true
    detailError.value = ''
    editingRole.value = null
    try {
      const role = await getRole(editingId.value, controller.signal)
      if (!disposed && !controller.signal.aborted) editingRole.value = role
    } catch (cause) {
      if (!disposed && !controller.signal.aborted && !axios.isCancel(cause))
        detailError.value = roleErrorMessage(cause)
    } finally {
      if (!disposed && detailController === controller) detailLoading.value = false
    }
  }
  const openEditor = (role?: Role) => {
    if (saving.value) return
    detailController?.abort()
    clearMutationError()
    editingId.value = role?.id ?? null
    editingRole.value = null
    detailError.value = ''
    detailLoading.value = false
    editorOpen.value = true
    if (role) void loadDetail()
  }
  const closeEditor = () => {
    if (saving.value) return
    detailController?.abort()
    editorOpen.value = false
  }
  const openStatus = (role: Role) => {
    if (saving.value || role.is_system) return
    clearMutationError()
    statusTarget.value = role
  }
  const closeStatus = () => {
    if (!saving.value) statusTarget.value = null
  }
  const openDelete = (role: Role) => {
    if (saving.value || role.is_system) return
    clearMutationError()
    deleteTarget.value = role
  }
  const closeDelete = () => {
    if (!saving.value) deleteTarget.value = null
  }

  const syncTargets = () => {
    const latest = (target: Role | null): Role | null =>
      target ? (items.value.find((role) => role.id === target.id) ?? target) : null
    statusTarget.value = latest(statusTarget.value)
    deleteTarget.value = latest(deleteTarget.value)
  }

  const mutate = async (
    operation: (signal: AbortSignal) => Promise<unknown>,
    message: string,
    kind: MutationKind,
    creating = false,
  ) => {
    if (saving.value || disposed) return false
    saving.value = true
    clearMutationError()
    success.value = ''
    const controller = new AbortController()
    mutationController = controller
    try {
      await operation(controller.signal)
      if (disposed || controller.signal.aborted) return false
      editorOpen.value = false
      statusTarget.value = null
      deleteTarget.value = null
      success.value = message
      // 写入成功与刷新失败分开反馈；不把已成功的写入再次作为失败提交。
      if (creating && query.page !== 1) query.page = 1
      else await load()
      return true
    } catch (cause) {
      if (!disposed && !controller.signal.aborted && !axios.isCancel(cause)) {
        const code = (cause as Partial<ApiError> | null)?.code
        codeConflict.value = kind === 'editor' && !editingId.value && code === 'ROLE.CODE_CONFLICT'
        if (code === 'ROLE.VERSION_CONFLICT') {
          mutationError.value =
            kind === 'editor'
              ? '该角色已被其他管理员修改，请关闭弹窗后重新打开编辑以加载最新内容。'
              : '该角色已被其他管理员修改，已刷新最新信息，请确认后重试。'
          await load()
          if (!disposed) syncTargets()
        } else {
          mutationError.value = roleErrorMessage(cause)
        }
      }
      return false
    } finally {
      if (!disposed) saving.value = false
    }
  }
  const saveRole = (input: RoleInput) => {
    const id = editingId.value
    if (!editorOpen.value) return Promise.resolve(false)
    if (!id)
      return mutate(
        (signal) => createRole(input, signal),
        '角色已创建，当前为启用状态。',
        'editor',
        true,
      )
    const detail = editingRole.value
    if (!detail) return Promise.resolve(false)
    const description = input.description.trim()
    return mutate(
      (signal) =>
        updateRole(
          id,
          { name: input.name, description: description || null, version: detail.version },
          signal,
        ),
      '角色信息已更新。',
      'editor',
    )
  }
  const confirmStatus = () => {
    const role = statusTarget.value
    if (!role) return Promise.resolve(false)
    const status = role.status === 'active' ? 'disabled' : 'active'
    return mutate(
      (signal) => updateRole(role.id, { status, version: role.version }, signal),
      status === 'active' ? '角色已启用。' : '角色已停用。',
      'status',
    )
  }
  const confirmDelete = () => {
    const role = deleteTarget.value
    if (!role) return Promise.resolve(false)
    return mutate((signal) => deleteRole(role.id, role.version, signal), '角色已删除。', 'delete')
  }

  onScopeDispose(() => {
    disposed = true
    listController?.abort()
    detailController?.abort()
    mutationController?.abort()
  })
  return {
    query,
    items,
    pagination,
    loading,
    error,
    success,
    saving,
    mutationError,
    codeConflict,
    editorOpen,
    editingId,
    editingRole,
    detailLoading,
    detailError,
    statusTarget,
    deleteTarget,
    load,
    setStatus,
    setPageSize,
    openEditor,
    closeEditor,
    loadDetail,
    openStatus,
    closeStatus,
    openDelete,
    closeDelete,
    saveRole,
    confirmStatus,
    confirmDelete,
  }
}
