import { onScopeDispose, reactive, ref, watch } from 'vue'
import axios from 'axios'
import {
  createMember,
  listMembers,
  memberErrorMessage,
  restoreMember,
  updateMember,
} from '@/api/members'
import type { ApiError } from '@/api/client'
import { t } from '@/i18n'
import type { Member, MemberInput, MemberQuery, MemberStatus, Pagination } from '@/types/member'

export type MemberActionKind = 'disable' | 'enable' | 'remove' | 'restore'

export interface MemberAction {
  kind: MemberActionKind
  member: Member
}

export const useMembers = () => {
  const query = reactive<MemberQuery>({ page: 1, page_size: 20, sort: '-created_at' })
  const items = ref<Member[]>([])
  const pagination = ref<Pagination | null>(null)
  const loading = ref(false)
  const error = ref('')
  const success = ref('')
  const saving = ref(false)
  const mutationError = ref('')
  const duplicateMember = ref(false)
  const userNotFound = ref(false)
  const editorOpen = ref(false)
  const action = ref<MemberAction | null>(null)
  let listController: AbortController | undefined
  let mutationController: AbortController | undefined
  let disposed = false

  const load = async (): Promise<boolean> => {
    listController?.abort()
    const controller = new AbortController()
    listController = controller
    loading.value = true
    error.value = ''
    try {
      const result = await listMembers({ ...query }, controller.signal)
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
        error.value = memberErrorMessage(cause)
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

  const setStatus = (status: MemberStatus | undefined) => {
    query.status = status
    query.page = 1
  }
  const setPageSize = (size: number) => {
    query.page_size = size
    query.page = 1
  }
  const clearMutationError = () => {
    mutationError.value = ''
    duplicateMember.value = false
    userNotFound.value = false
  }

  const openEditor = () => {
    if (saving.value) return
    clearMutationError()
    editorOpen.value = true
  }
  const closeEditor = () => {
    if (!saving.value) editorOpen.value = false
  }
  const openStatus = (member: Member) => {
    if (saving.value || member.status === 'removed') return
    clearMutationError()
    action.value = {
      kind: member.status === 'active' ? 'disable' : 'enable',
      member,
    }
  }
  const openRemove = (member: Member) => {
    if (saving.value || member.status === 'removed') return
    clearMutationError()
    action.value = { kind: 'remove', member }
  }
  const openRestore = (member: Member) => {
    if (saving.value || member.status !== 'removed') return
    clearMutationError()
    action.value = { kind: 'restore', member }
  }
  const closeAction = () => {
    if (!saving.value) action.value = null
  }

  const mutate = async (
    operation: (signal: AbortSignal) => Promise<Member>,
    message: string,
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
      action.value = null
      success.value = message
      if (creating && query.page !== 1) query.page = 1
      else await load()
      return true
    } catch (cause) {
      if (!disposed && !controller.signal.aborted && !axios.isCancel(cause)) {
        const code = (cause as Partial<ApiError> | null)?.code
        duplicateMember.value = code === 'MEMBER.ALREADY_EXISTS'
        userNotFound.value = code === 'MEMBER.USER_NOT_FOUND'
        mutationError.value = memberErrorMessage(cause)
      }
      return false
    } finally {
      if (!disposed) saving.value = false
    }
  }

  const saveMember = (input: MemberInput) => {
    if (!editorOpen.value || saving.value) return Promise.resolve(false)
    return mutate((signal) => createMember(input, signal), t('members.success.added'), true)
  }
  const confirmAction = () => {
    const current = action.value
    if (!current || saving.value) return Promise.resolve(false)
    switch (current.kind) {
      case 'disable':
        return mutate(
          (signal) => updateMember(current.member.id, { status: 'disabled' }, signal),
          t('members.success.disabled'),
        )
      case 'enable':
        return mutate(
          (signal) => updateMember(current.member.id, { status: 'active' }, signal),
          t('members.success.enabled'),
        )
      case 'remove':
        return mutate(
          (signal) => updateMember(current.member.id, { status: 'removed' }, signal),
          t('members.success.removed'),
        )
      case 'restore':
        return mutate(
          (signal) => restoreMember(current.member.id, signal),
          t('members.success.restored'),
        )
    }
  }

  onScopeDispose(() => {
    disposed = true
    listController?.abort()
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
    duplicateMember,
    userNotFound,
    editorOpen,
    action,
    load,
    setStatus,
    setPageSize,
    openEditor,
    closeEditor,
    openStatus,
    openRemove,
    openRestore,
    closeAction,
    saveMember,
    confirmAction,
  }
}
