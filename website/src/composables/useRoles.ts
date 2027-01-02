import { onScopeDispose, reactive, ref, watch } from 'vue'
import axios from 'axios'
import * as platformRoleApi from '@/api/roles'
import * as tenantRoleApi from '@/api/tenant-roles'
import type { ApiError } from '@/api/client'
import type {
  Pagination,
  Permission,
  PermissionBindingProgress,
  Role,
  RoleInput,
  RoleQuery,
  RoleScope,
  RoleStatus,
  RoleUpdate,
} from '@/types/role'
import { t } from '@/i18n'

type MutationKind = 'editor' | 'status' | 'delete'
interface RoleService {
  listRoles: (
    query: RoleQuery,
    signal?: AbortSignal,
  ) => Promise<{ items: Role[]; pagination: Pagination }>
  listPermissions: (signal?: AbortSignal) => Promise<Permission[]>
  getRole: (id: string, signal?: AbortSignal) => Promise<Role>
  createRole: (input: RoleInput, signal?: AbortSignal) => Promise<Role>
  grantRolePermissions: (
    id: string,
    permissionCodes: readonly string[],
    signal?: AbortSignal,
  ) => Promise<Permission[]>
  listRolePermissions: (id: string, signal?: AbortSignal) => Promise<Permission[]>
  revokeRolePermission: (id: string, permissionId: string, signal?: AbortSignal) => Promise<void>
  updateRole: (id: string, input: RoleUpdate, signal?: AbortSignal) => Promise<Role>
  deleteRole: (id: string, version: number, signal?: AbortSignal) => Promise<void>
  errorMessage: (error: unknown) => string
}
export interface UseRolesOptions {
  scope?: RoleScope
}
interface PendingPermissionBinding {
  roleId: string
  codes: string[]
}
interface PendingPermissionSync {
  roleId: string
  grantCodes: string[]
  revokePermissions: Permission[]
}

const platformRoleService: RoleService = {
  listRoles: (query, signal) => platformRoleApi.listRoles(query, signal),
  listPermissions: (signal) => platformRoleApi.listPlatformPermissions(signal),
  getRole: (id, signal) => platformRoleApi.getRole(id, signal),
  createRole: (input, signal) => platformRoleApi.createRole(input, signal),
  grantRolePermissions: (id, codes, signal) =>
    platformRoleApi.grantRolePermissions(id, codes, signal),
  listRolePermissions: (id, signal) => platformRoleApi.listRolePermissions(id, signal),
  revokeRolePermission: (id, permissionId, signal) =>
    platformRoleApi.revokeRolePermission(id, permissionId, signal),
  updateRole: (id, input, signal) => platformRoleApi.updateRole(id, input, signal),
  deleteRole: (id, version, signal) => platformRoleApi.deleteRole(id, version, signal),
  errorMessage: (error) => platformRoleApi.roleErrorMessage(error),
}

const tenantRoleService: RoleService = {
  listRoles: (query, signal) => tenantRoleApi.listTenantRoles(query, signal),
  listPermissions: (signal) => tenantRoleApi.listTenantPermissions(signal),
  getRole: (id, signal) => tenantRoleApi.getTenantRole(id, signal),
  createRole: (input, signal) => tenantRoleApi.createTenantRole(input, signal),
  grantRolePermissions: (id, codes, signal) =>
    tenantRoleApi.grantTenantRolePermissions(id, codes, signal),
  listRolePermissions: (id, signal) => tenantRoleApi.listTenantRolePermissions(id, signal),
  revokeRolePermission: (id, permissionId, signal) =>
    tenantRoleApi.revokeTenantRolePermission(id, permissionId, signal),
  updateRole: (id, input, signal) => tenantRoleApi.updateTenantRole(id, input, signal),
  deleteRole: (id, version, signal) => tenantRoleApi.deleteTenantRole(id, version, signal),
  errorMessage: (error) => tenantRoleApi.tenantRoleErrorMessage(error),
}

export const useRoles = (options: UseRolesOptions = {}) => {
  const service = options.scope === 'tenant' ? tenantRoleService : platformRoleService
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
  const permissions = ref<Permission[]>([])
  const permissionsLoading = ref(false)
  const permissionsError = ref('')
  const boundPermissions = ref<Permission[]>([])
  const boundPermissionsLoading = ref(false)
  const boundPermissionsError = ref('')
  const permissionProgress = ref<PermissionBindingProgress | null>(null)
  const statusTarget = ref<Role | null>(null)
  const deleteTarget = ref<Role | null>(null)
  let listController: AbortController | undefined
  let detailController: AbortController | undefined
  let permissionsController: AbortController | undefined
  let boundPermissionsController: AbortController | undefined
  let mutationController: AbortController | undefined
  let pendingPermissionBinding: PendingPermissionBinding | null = null
  let pendingPermissionSync: PendingPermissionSync | null = null
  let disposed = false

  const load = async (): Promise<boolean> => {
    listController?.abort()
    const controller = new AbortController()
    listController = controller
    loading.value = true
    error.value = ''
    try {
      const result = await service.listRoles({ ...query }, controller.signal)
      if (disposed || controller.signal.aborted) return false
      const lastPage = Math.max(1, result.pagination.total_pages)
      if (query.page > lastPage) {
        query.page = lastPage
        return false
      }
      items.value = result.items
      pagination.value = result.pagination
      return true
    } catch (cause) {
      if (!disposed && !controller.signal.aborted && !axios.isCancel(cause)) {
        error.value = service.errorMessage(cause)
      }
      return false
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
  const pendingSyncTotal = (pending: PendingPermissionSync) =>
    pending.grantCodes.length + pending.revokePermissions.length
  const setPermissionProgress = (total: number) => {
    permissionProgress.value = total > 0 ? { total } : null
  }
  const clearPendingPermissions = () => {
    pendingPermissionBinding = null
    pendingPermissionSync = null
    permissionProgress.value = null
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
      const role = await service.getRole(editingId.value, controller.signal)
      if (!disposed && !controller.signal.aborted) editingRole.value = role
    } catch (cause) {
      if (!disposed && !controller.signal.aborted && !axios.isCancel(cause))
        detailError.value = service.errorMessage(cause)
    } finally {
      if (!disposed && detailController === controller) detailLoading.value = false
    }
  }
  const loadPermissions = async () => {
    permissionsController?.abort()
    const controller = new AbortController()
    permissionsController = controller
    permissionsLoading.value = true
    permissionsError.value = ''
    permissions.value = []
    try {
      const result = await service.listPermissions(controller.signal)
      if (disposed || controller.signal.aborted) return
      permissions.value = result
    } catch (cause) {
      if (!disposed && !controller.signal.aborted && !axios.isCancel(cause)) {
        permissionsError.value = service.errorMessage(cause)
      }
    } finally {
      if (!disposed && permissionsController === controller) permissionsLoading.value = false
    }
  }
  const loadBoundPermissions = async () => {
    const id = editingId.value
    if (!id) {
      boundPermissionsController?.abort()
      boundPermissions.value = []
      boundPermissionsError.value = ''
      boundPermissionsLoading.value = false
      return
    }
    boundPermissionsController?.abort()
    const controller = new AbortController()
    boundPermissionsController = controller
    boundPermissionsLoading.value = true
    boundPermissionsError.value = ''
    boundPermissions.value = []
    try {
      const result = await service.listRolePermissions(id, controller.signal)
      if (!disposed && !controller.signal.aborted && editingId.value === id) {
        boundPermissions.value = result
      }
    } catch (cause) {
      if (!disposed && !controller.signal.aborted && !axios.isCancel(cause)) {
        boundPermissionsError.value = service.errorMessage(cause)
      }
    } finally {
      if (!disposed && boundPermissionsController === controller) {
        boundPermissionsLoading.value = false
      }
    }
  }
  const loadEditorPermissions = async () => {
    if (editingId.value) await Promise.all([loadPermissions(), loadBoundPermissions()])
    else await loadPermissions()
  }
  const openEditor = (role?: Role) => {
    if (saving.value) return
    detailController?.abort()
    permissionsController?.abort()
    boundPermissionsController?.abort()
    clearMutationError()
    clearPendingPermissions()
    editingId.value = role?.id ?? null
    editingRole.value = null
    detailError.value = ''
    detailLoading.value = false
    permissions.value = []
    permissionsError.value = ''
    permissionsLoading.value = false
    boundPermissions.value = []
    boundPermissionsError.value = ''
    boundPermissionsLoading.value = false
    editorOpen.value = true
    if (role) {
      void loadDetail()
      void loadEditorPermissions()
    } else {
      void loadPermissions()
    }
  }
  const closeEditor = () => {
    if (saving.value) return
    detailController?.abort()
    permissionsController?.abort()
    boundPermissionsController?.abort()
    const incompleteBinding = pendingPermissionBinding !== null
    const incompleteSync = pendingPermissionSync !== null
    clearPendingPermissions()
    editorOpen.value = false
    permissionsLoading.value = false
    boundPermissionsLoading.value = false
    if (incompleteBinding) {
      success.value = t('roleForm.success.closedIncompleteBinding')
      void load()
    } else if (incompleteSync) {
      success.value = t('roleForm.success.closedIncompleteSync')
      void load()
    }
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
    describeError?: (cause: unknown) => string,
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
        const pendingPermissionChange =
          pendingPermissionBinding !== null || pendingPermissionSync !== null
        codeConflict.value =
          kind === 'editor' && creating && !pendingPermissionChange && code === 'ROLE.CODE_CONFLICT'
        if (code === 'ROLE.VERSION_CONFLICT' && !pendingPermissionChange) {
          mutationError.value =
            kind === 'editor'
              ? t('roleForm.error.versionConflictEdit')
              : t('roleForm.error.versionConflictStatus')
          await load()
          if (!disposed) syncTargets()
        } else {
          mutationError.value = describeError?.(cause) ?? service.errorMessage(cause)
        }
      }
      return false
    } finally {
      if (!disposed) saving.value = false
    }
  }
  const createRoleWithPermissions = (input: RoleInput) => {
    if (saving.value || disposed) return Promise.resolve(false)
    const existing = pendingPermissionBinding
    let codes: string[]
    if (existing) {
      codes = existing.codes
    } else {
      if (permissionsLoading.value) {
        mutationError.value = t('roleForm.permissionLoadingError')
        return Promise.resolve(false)
      }
      if (permissionsError.value) {
        mutationError.value = permissionsError.value
        return Promise.resolve(false)
      }
      if (!permissions.value.length) {
        mutationError.value = t('roleForm.error.noPermissionsRetry')
        return Promise.resolve(false)
      }
      codes = [...new Set(input.permissionCodes ?? [])]
      if (!codes.length) {
        mutationError.value = t('roleForm.selectPermissionError')
        return Promise.resolve(false)
      }
      const available = new Set(permissions.value.map((permission) => permission.code))
      if (codes.some((code) => !available.has(code))) {
        mutationError.value = t('roleForm.error.permissionExpired')
        return Promise.resolve(false)
      }
    }
    const total = existing?.codes.length ?? codes.length
    return mutate(
      async (signal) => {
        let binding = pendingPermissionBinding
        if (!binding) {
          const created = await service.createRole(
            { code: input.code, name: input.name, description: input.description },
            signal,
          )
          if (signal.aborted) return
          binding = { roleId: created.id, codes }
          pendingPermissionBinding = binding
          setPermissionProgress(total)
        }
        const activeBinding = binding
        await service.grantRolePermissions(activeBinding.roleId, activeBinding.codes, signal)
        if (signal.aborted) return
        clearPendingPermissions()
      },
      t('roleForm.success.createdWithPermissions', { count: total }),
      'editor',
      true,
      (cause) => {
        if (!pendingPermissionBinding) return service.errorMessage(cause)
        const total = permissionProgress.value?.total
        const progress = total ? t('roleForm.error.bindingProgress', { count: total }) : ''
        return t('roleForm.error.bindingIncomplete', {
          progress,
          error: service.errorMessage(cause),
        })
      },
    )
  }
  const synchronizePendingPermissions = async (
    pending: PendingPermissionSync,
    signal: AbortSignal,
  ) => {
    let current = pending
    if (current.grantCodes.length) {
      await service.grantRolePermissions(current.roleId, current.grantCodes, signal)
      if (signal.aborted) return
      current = { ...current, grantCodes: [] }
      pendingPermissionSync = current
      setPermissionProgress(pendingSyncTotal(current))
    }
    for (const permission of pending.revokePermissions) {
      await service.revokeRolePermission(current.roleId, permission.id, signal)
      if (signal.aborted) return
      current = {
        ...current,
        revokePermissions: current.revokePermissions.filter((item) => item.id !== permission.id),
      }
      pendingPermissionSync = current
      setPermissionProgress(pendingSyncTotal(current))
    }
    pendingPermissionSync = null
    permissionProgress.value = null
  }
  const saveRoleEdit = (id: string, input: RoleInput) => {
    if (saving.value || disposed) return Promise.resolve(false)
    const existing = pendingPermissionSync
    let nextSync: PendingPermissionSync | null = null
    if (!existing) {
      if (!editingRole.value) return Promise.resolve(false)
      if (permissionsLoading.value) {
        mutationError.value = t('roleForm.permissionLoadingError')
        return Promise.resolve(false)
      }
      if (permissionsError.value) {
        mutationError.value = permissionsError.value
        return Promise.resolve(false)
      }
      if (boundPermissionsLoading.value) {
        mutationError.value = t('roleForm.boundPermissionLoadingError')
        return Promise.resolve(false)
      }
      if (boundPermissionsError.value) {
        mutationError.value = boundPermissionsError.value
        return Promise.resolve(false)
      }
      if (!permissions.value.length) {
        mutationError.value = t('roleForm.error.noPermissionsRetry')
        return Promise.resolve(false)
      }
      if (input.permissionCodes !== undefined) {
        const selectedCodes = [...new Set(input.permissionCodes)]
        const available = new Set(permissions.value.map((permission) => permission.code))
        if (selectedCodes.some((code) => !available.has(code))) {
          mutationError.value = t('roleForm.error.permissionExpired')
          return Promise.resolve(false)
        }
        const boundCodes = new Set(boundPermissions.value.map((permission) => permission.code))
        const selectedSet = new Set(selectedCodes)
        const grantCodes = selectedCodes.filter((code) => !boundCodes.has(code))
        const revokePermissions = boundPermissions.value.filter(
          (permission) => !selectedSet.has(permission.code),
        )
        if (grantCodes.length || revokePermissions.length) {
          nextSync = { roleId: id, grantCodes, revokePermissions }
        }
      }
    }
    const synchronize = existing ?? nextSync
    const message = synchronize
      ? t('roleForm.success.updatedWithSync')
      : t('roleForm.success.updated')
    return mutate(
      async (signal) => {
        if (!existing) {
          const detail = editingRole.value
          if (!detail) return
          await service.updateRole(
            id,
            {
              name: input.name,
              description: input.description.trim() || null,
              version: detail.version,
            },
            signal,
          )
          if (signal.aborted) return
        }
        if (!synchronize) return
        pendingPermissionSync = synchronize
        setPermissionProgress(pendingSyncTotal(synchronize))
        await synchronizePendingPermissions(synchronize, signal)
      },
      message,
      'editor',
      false,
      (cause) => {
        const pending = pendingPermissionSync
        if (!pending) return service.errorMessage(cause)
        return t('roleForm.error.syncIncomplete', {
          count: pendingSyncTotal(pending),
          error: service.errorMessage(cause),
        })
      },
    )
  }
  const saveRole = (input: RoleInput) => {
    if (saving.value || disposed) return Promise.resolve(false)
    if (!editorOpen.value) return Promise.resolve(false)
    const id = editingId.value
    if (!id) return createRoleWithPermissions(input)
    return saveRoleEdit(id, input)
  }
  const confirmStatus = () => {
    const role = statusTarget.value
    if (!role) return Promise.resolve(false)
    const status = role.status === 'active' ? 'disabled' : 'active'
    return mutate(
      (signal) => service.updateRole(role.id, { status, version: role.version }, signal),
      status === 'active' ? t('roleForm.success.enabled') : t('roleForm.success.disabled'),
      'status',
    )
  }
  const confirmDelete = () => {
    const role = deleteTarget.value
    if (!role) return Promise.resolve(false)
    return mutate(
      (signal) => service.deleteRole(role.id, role.version, signal),
      t('roleForm.success.deleted'),
      'delete',
    )
  }

  onScopeDispose(() => {
    disposed = true
    listController?.abort()
    detailController?.abort()
    mutationController?.abort()
    permissionsController?.abort()
    boundPermissionsController?.abort()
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
    permissions,
    permissionsLoading,
    permissionsError,
    boundPermissions,
    boundPermissionsLoading,
    boundPermissionsError,
    permissionProgress,
    statusTarget,
    deleteTarget,
    load,
    setStatus,
    setPageSize,
    openEditor,
    closeEditor,
    loadDetail,
    loadPermissions,
    loadBoundPermissions,
    loadEditorPermissions,
    openStatus,
    closeStatus,
    openDelete,
    closeDelete,
    saveRole,
    confirmStatus,
    confirmDelete,
  }
}
