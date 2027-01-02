import { onScopeDispose, reactive, ref, watch } from 'vue'
import axios from 'axios'
import {
  createTenant,
  getTenant,
  listTenants,
  tenantErrorMessage,
  updateTenant,
} from '@/api/tenants'
import type { ApiError } from '@/api/client'
import { t } from '@/i18n'
import type { Pagination, Tenant, TenantInput, TenantQuery, TenantStatus } from '@/types/tenant'

export const useTenants = () => {
  const query = reactive<TenantQuery>({ page: 1, page_size: 20, sort: '-created_at' })
  const items = ref<Tenant[]>([])
  const pagination = ref<Pagination | null>(null)
  const loading = ref(false)
  const error = ref('')
  const success = ref('')
  const saving = ref(false)
  const mutationError = ref('')
  const codeConflict = ref(false)
  const editorOpen = ref(false)
  const editingId = ref<string | null>(null)
  const editingTenant = ref<Tenant | null>(null)
  const detailLoading = ref(false)
  const detailError = ref('')
  const statusTarget = ref<Tenant | null>(null)
  let listController: AbortController | undefined
  let detailController: AbortController | undefined
  let mutationController: AbortController | undefined
  let disposed = false

  const load = async (): Promise<boolean> => {
    listController?.abort()
    const controller = new AbortController()
    listController = controller
    loading.value = true
    error.value = ''
    try {
      const result = await listTenants({ ...query }, controller.signal)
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
        error.value = tenantErrorMessage(cause)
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

  const setStatus = (status: TenantStatus | undefined) => {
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
    editingTenant.value = null
    try {
      const tenant = await getTenant(editingId.value, controller.signal)
      if (!disposed && !controller.signal.aborted) editingTenant.value = tenant
    } catch (cause) {
      if (!disposed && !controller.signal.aborted && !axios.isCancel(cause))
        detailError.value = tenantErrorMessage(cause)
    } finally {
      if (!disposed && detailController === controller) detailLoading.value = false
    }
  }
  const openEditor = (tenant?: Tenant) => {
    if (saving.value) return
    detailController?.abort()
    clearMutationError()
    editingId.value = tenant?.id ?? null
    editingTenant.value = null
    detailError.value = ''
    detailLoading.value = false
    editorOpen.value = true
    if (tenant) void loadDetail()
  }
  const closeEditor = () => {
    if (saving.value) return
    detailController?.abort()
    editorOpen.value = false
  }
  const openStatus = (tenant: Tenant) => {
    if (saving.value) return
    clearMutationError()
    statusTarget.value = tenant
  }
  const closeStatus = () => {
    if (!saving.value) statusTarget.value = null
  }

  const mutate = async (
    operation: (signal: AbortSignal) => Promise<Tenant>,
    message: string,
    creating: boolean,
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
      success.value = message
      // 写入成功与刷新失败分开反馈；不把已成功的写入再次作为失败提交。
      if (creating && query.page !== 1) query.page = 1
      else await load()
      return true
    } catch (cause) {
      if (!disposed && !controller.signal.aborted && !axios.isCancel(cause)) {
        codeConflict.value = (cause as Partial<ApiError> | null)?.code === 'TENANT.CODE_CONFLICT'
        mutationError.value = tenantErrorMessage(cause)
      }
      return false
    } finally {
      if (!disposed) saving.value = false
    }
  }
  const saveTenant = (input: TenantInput) => {
    const id = editingId.value
    if (!editorOpen.value || (id && !editingTenant.value)) return Promise.resolve(false)
    return mutate(
      (signal) =>
        id ? updateTenant(id, { name: input.name }, signal) : createTenant(input, signal),
      id ? t('tenants.success.updated') : t('tenants.success.created'),
      !id,
    )
  }
  const confirmStatus = () => {
    const tenant = statusTarget.value
    if (!tenant) return Promise.resolve(false)
    const status = tenant.status === 'active' ? 'disabled' : 'active'
    return mutate(
      (signal) => updateTenant(tenant.id, { status }, signal),
      status === 'active' ? t('tenants.success.enabled') : t('tenants.success.disabled'),
      false,
    )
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
    editingTenant,
    detailLoading,
    detailError,
    statusTarget,
    load,
    setStatus,
    setPageSize,
    openEditor,
    closeEditor,
    loadDetail,
    openStatus,
    closeStatus,
    saveTenant,
    confirmStatus,
  }
}
