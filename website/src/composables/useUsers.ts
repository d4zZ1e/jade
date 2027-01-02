import { onScopeDispose, reactive, ref, watch } from 'vue'
import axios from 'axios'
import { createUser, getUser, listUsers, updateUser, userErrorMessage } from '@/api/users'
import type { ApiError } from '@/api/client'
import { t } from '@/i18n'
import type { Pagination, User, UserInput, UserQuery, UserStatus } from '@/types/user'

export const useUsers = () => {
  const query = reactive<UserQuery>({ page: 1, page_size: 20, sort: '-created_at' })
  const items = ref<User[]>([])
  const pagination = ref<Pagination | null>(null)
  const loading = ref(false)
  const error = ref('')
  const success = ref('')
  const saving = ref(false)
  const mutationError = ref('')
  const usernameConflict = ref(false)
  const emailConflict = ref(false)
  const editorOpen = ref(false)
  const editingId = ref<string | null>(null)
  const editingUser = ref<User | null>(null)
  const detailLoading = ref(false)
  const detailError = ref('')
  const statusTarget = ref<User | null>(null)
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
      const result = await listUsers({ ...query }, controller.signal)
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
        error.value = userErrorMessage(cause)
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

  const setStatus = (status: UserStatus | undefined) => {
    query.status = status
    query.page = 1
  }
  const setPageSize = (size: number) => {
    query.page_size = size
    query.page = 1
  }
  const clearMutationError = () => {
    mutationError.value = ''
    usernameConflict.value = false
    emailConflict.value = false
  }

  const loadDetail = async () => {
    if (!editingId.value) return
    detailController?.abort()
    const controller = new AbortController()
    detailController = controller
    detailLoading.value = true
    detailError.value = ''
    editingUser.value = null
    try {
      const user = await getUser(editingId.value, controller.signal)
      if (!disposed && !controller.signal.aborted) editingUser.value = user
    } catch (cause) {
      if (!disposed && !controller.signal.aborted && !axios.isCancel(cause))
        detailError.value = userErrorMessage(cause)
    } finally {
      if (!disposed && detailController === controller) detailLoading.value = false
    }
  }
  const openEditor = (user?: User) => {
    if (saving.value) return
    detailController?.abort()
    clearMutationError()
    editingId.value = user?.id ?? null
    editingUser.value = null
    detailError.value = ''
    detailLoading.value = false
    editorOpen.value = true
    if (user) void loadDetail()
  }
  const closeEditor = () => {
    if (saving.value) return
    detailController?.abort()
    editorOpen.value = false
  }
  const openStatus = (user: User) => {
    if (saving.value) return
    clearMutationError()
    statusTarget.value = user
  }
  const closeStatus = () => {
    if (!saving.value) statusTarget.value = null
  }

  const mutate = async (
    operation: (signal: AbortSignal) => Promise<User>,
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
        const code = (cause as Partial<ApiError> | null)?.code
        usernameConflict.value = code === 'USER.USERNAME_CONFLICT'
        emailConflict.value = code === 'USER.EMAIL_CONFLICT'
        mutationError.value = userErrorMessage(cause)
      }
      return false
    } finally {
      if (!disposed) saving.value = false
    }
  }
  const saveUser = (input: UserInput) => {
    const id = editingId.value
    if (!editorOpen.value || (id && !editingUser.value)) return Promise.resolve(false)
    return mutate(
      (signal) => {
        if (!id) return createUser(input, signal)
        const displayName = input.display_name.trim()
        return updateUser(
          id,
          { email: input.email, display_name: displayName ? displayName : null },
          signal,
        )
      },
      id ? t('users.success.updated') : t('users.success.created'),
      !id,
    )
  }
  const confirmStatus = () => {
    const user = statusTarget.value
    if (!user) return Promise.resolve(false)
    const status = user.status === 'active' ? 'disabled' : 'active'
    return mutate(
      (signal) => updateUser(user.id, { status }, signal),
      status === 'active' ? t('users.success.enabled') : t('users.success.disabled'),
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
    usernameConflict,
    emailConflict,
    editorOpen,
    editingId,
    editingUser,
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
    saveUser,
    confirmStatus,
  }
}
