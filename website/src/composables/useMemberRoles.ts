import { computed, onScopeDispose, ref } from 'vue'
import axios from 'axios'
import {
  assignMemberRole,
  listAssignableTenantRoles,
  listMemberRoles,
  memberRoleErrorMessage,
  unassignMemberRole,
} from '@/api/member-roles'
import type { Member } from '@/types/member'
import type { Role } from '@/types/role'
import { t } from '@/i18n'

const sortRoles = (roles: Role[]): Role[] =>
  roles
    .slice()
    .sort((left, right) => left.code.localeCompare(right.code) || left.id.localeCompare(right.id))

export const useMemberRoles = () => {
  const target = ref<Member | null>(null)
  const assigned = ref<Role[]>([])
  const catalog = ref<Role[]>([])
  const assignedLoading = ref(false)
  const catalogLoading = ref(false)
  const assignedError = ref('')
  const catalogError = ref('')
  const selectedRoleId = ref<string | null>(null)
  const saving = ref(false)
  const assigning = ref(false)
  const unassigningId = ref<string | null>(null)
  const success = ref('')
  const mutationError = ref('')
  const confirmingRole = ref<Role | null>(null)
  let assignedController: AbortController | undefined
  let catalogController: AbortController | undefined
  let mutationController: AbortController | undefined
  let disposed = false

  const availableRoles = computed(() => {
    const assignedIds = new Set(assigned.value.map((role) => role.id))
    return catalog.value.filter((role) => role.status === 'active' && !assignedIds.has(role.id))
  })

  const loadAssigned = async (clear = true): Promise<void> => {
    const member = target.value
    if (!member) return
    assignedController?.abort()
    const controller = new AbortController()
    assignedController = controller
    assignedLoading.value = true
    assignedError.value = ''
    if (clear) assigned.value = []
    try {
      const roles = await listMemberRoles(member.id, controller.signal)
      if (disposed || controller.signal.aborted || target.value?.id !== member.id) return
      assigned.value = roles
    } catch (cause) {
      if (
        !disposed &&
        !controller.signal.aborted &&
        !axios.isCancel(cause) &&
        target.value?.id === member.id
      ) {
        assignedError.value = memberRoleErrorMessage(cause)
      }
    } finally {
      if (!disposed && assignedController === controller) assignedLoading.value = false
    }
  }

  const loadCatalog = async (): Promise<void> => {
    const member = target.value
    if (!member) return
    catalogController?.abort()
    const controller = new AbortController()
    catalogController = controller
    catalogLoading.value = true
    catalogError.value = ''
    catalog.value = []
    try {
      const roles = await listAssignableTenantRoles(controller.signal)
      if (disposed || controller.signal.aborted || target.value?.id !== member.id) return
      catalog.value = roles
    } catch (cause) {
      if (
        !disposed &&
        !controller.signal.aborted &&
        !axios.isCancel(cause) &&
        target.value?.id === member.id
      ) {
        catalogError.value = memberRoleErrorMessage(cause)
      }
    } finally {
      if (!disposed && catalogController === controller) catalogLoading.value = false
    }
  }

  const resetFeedback = () => {
    success.value = ''
    mutationError.value = ''
    selectedRoleId.value = null
    confirmingRole.value = null
  }

  const open = (member: Member) => {
    if (saving.value || disposed) return
    assignedController?.abort()
    catalogController?.abort()
    target.value = member
    assigned.value = []
    catalog.value = []
    assignedLoading.value = false
    catalogLoading.value = false
    assignedError.value = ''
    catalogError.value = ''
    resetFeedback()
    void loadAssigned()
    void loadCatalog()
  }

  const close = () => {
    if (saving.value) return
    assignedController?.abort()
    catalogController?.abort()
    target.value = null
    assigned.value = []
    catalog.value = []
    assignedLoading.value = false
    catalogLoading.value = false
    assignedError.value = ''
    catalogError.value = ''
    resetFeedback()
  }

  const retryAssigned = () => loadAssigned(false)
  const retryCatalog = () => loadCatalog()

  const selectRole = (roleId: string | null) => {
    if (saving.value) return
    selectedRoleId.value = roleId
    mutationError.value = ''
    success.value = ''
  }

  const assign = async (): Promise<boolean> => {
    const member = target.value
    const roleId = selectedRoleId.value
    if (!member || !roleId || saving.value || disposed || member.status !== 'active') return false
    const role = catalog.value.find((item) => item.id === roleId)
    if (!role) return false
    saving.value = true
    assigning.value = true
    mutationError.value = ''
    success.value = ''
    confirmingRole.value = null
    const controller = new AbortController()
    mutationController = controller
    try {
      await assignMemberRole(member.id, role.id, controller.signal)
      if (disposed || controller.signal.aborted || target.value?.id !== member.id) return false
      selectedRoleId.value = null
      if (!assigned.value.some((item) => item.id === role.id)) {
        assigned.value = sortRoles([...assigned.value, role])
      }
      success.value = t('memberRoles.success.assigned', { name: role.name, code: role.code })
      await loadAssigned(false)
      if (disposed || controller.signal.aborted || target.value?.id !== member.id) return false
      return true
    } catch (cause) {
      if (
        !disposed &&
        !controller.signal.aborted &&
        !axios.isCancel(cause) &&
        target.value?.id === member.id
      ) {
        mutationError.value = memberRoleErrorMessage(cause)
      }
      return false
    } finally {
      if (!disposed) {
        saving.value = false
        assigning.value = false
      }
    }
  }

  const requestUnassign = (role: Role) => {
    if (saving.value || disposed) return
    mutationError.value = ''
    success.value = ''
    confirmingRole.value = role
  }

  const cancelUnassign = () => {
    if (saving.value) return
    confirmingRole.value = null
  }

  const confirmUnassign = async (): Promise<boolean> => {
    const member = target.value
    const role = confirmingRole.value
    if (!member || !role || saving.value || disposed) return false
    saving.value = true
    unassigningId.value = role.id
    mutationError.value = ''
    success.value = ''
    const controller = new AbortController()
    mutationController = controller
    try {
      await unassignMemberRole(member.id, role.id, controller.signal)
      if (disposed || controller.signal.aborted || target.value?.id !== member.id) return false
      confirmingRole.value = null
      assigned.value = assigned.value.filter((item) => item.id !== role.id)
      success.value = t('memberRoles.success.unassigned', { name: role.name, code: role.code })
      await loadAssigned(false)
      if (disposed || controller.signal.aborted || target.value?.id !== member.id) return false
      return true
    } catch (cause) {
      if (
        !disposed &&
        !controller.signal.aborted &&
        !axios.isCancel(cause) &&
        target.value?.id === member.id
      ) {
        mutationError.value = memberRoleErrorMessage(cause)
      }
      return false
    } finally {
      if (!disposed) {
        saving.value = false
        unassigningId.value = null
      }
    }
  }

  onScopeDispose(() => {
    disposed = true
    assignedController?.abort()
    catalogController?.abort()
    mutationController?.abort()
  })

  return {
    target,
    assigned,
    catalog,
    availableRoles,
    assignedLoading,
    catalogLoading,
    assignedError,
    catalogError,
    selectedRoleId,
    saving,
    assigning,
    unassigningId,
    success,
    mutationError,
    confirmingRole,
    open,
    close,
    retryAssigned,
    retryCatalog,
    selectRole,
    assign,
    requestUnassign,
    cancelUnassign,
    confirmUnassign,
  }
}
