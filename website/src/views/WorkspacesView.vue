<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useMessage } from 'naive-ui'
import AppIcon from '@/components/AppIcon.vue'
import LoginShell from '@/components/login/LoginShell.vue'
import { resolveWorkspaceDestination } from '@/router/auth'
import { useAuthStore } from '@/stores/auth'
import { t } from '@/i18n'
import type { Workspace, WorkspaceScope } from '@/types/login'

const route = useRoute()
const router = useRouter()
const auth = useAuthStore()
const message = useMessage()
const pendingId = ref<string | null>(null)
const errorMessage = ref('')
const user = computed(() => auth.user)
const workspaces = computed(() => auth.workspaces)
const busy = computed(() => pendingId.value !== null)
const description = computed(() =>
  workspaces.value.length > 0
    ? t('workspaces.description', { name: user.value?.name ?? '' })
    : t('workspaces.emptyDescription', { name: user.value?.name ?? '' }),
)
const scopeLabel = (scope: WorkspaceScope): string =>
  scope === 'PLATFORM' ? t('scope.platform') : t('scope.tenant')
const workspaceDescription = (workspace: Workspace): string =>
  workspace.scope === 'PLATFORM'
    ? t('scope.platformDescription')
    : t('scope.tenantId', { id: workspace.tenantId ?? '' })
const chooseWorkspace = async (workspace: Workspace) => {
  if (busy.value) return
  errorMessage.value = ''
  pendingId.value = workspace.id
  try {
    const switched = await auth.switchWorkspace(workspace.id)
    if (!switched) {
      errorMessage.value = t('workspaces.enterError')
      return
    }
    const current = auth.currentWorkspace
    if (!current) {
      errorMessage.value = t('workspaces.staleError')
      return
    }
    await router.replace(resolveWorkspaceDestination(route.query.redirect, current, router))
    message.success(t('workspaces.enterSuccess', { name: current.name }))
  } catch (error) {
    errorMessage.value = error instanceof Error ? error.message : t('workspaces.enterError')
  } finally {
    pendingId.value = null
  }
}
const logout = () => {
  if (busy.value) return
  auth.logout()
  message.success(t('layout.loggedOut'))
  void router.replace('/login')
}
</script>

<template>
  <LoginShell
    :eyebrow="t('workspaces.eyebrow')"
    :title="t('workspaces.title')"
    title-id="workspaces-title"
    :description="description"
    :caption="t('workspaces.caption')"
  >
    <template #heading-aside>
      <button
        type="button"
        class="workspaces-logout control-ripple"
        :disabled="busy"
        @click="logout"
      >
        <AppIcon name="logout" :size="15" />
        <span>{{ t('workspaces.logout') }}</span>
      </button>
    </template>
    <ul v-if="workspaces.length > 0" class="workspace-list" :aria-label="t('workspaces.listAria')">
      <li v-for="workspace in workspaces" :key="workspace.id">
        <button
          type="button"
          class="workspace-option control-ripple"
          :class="{ 'is-pending': pendingId === workspace.id }"
          :aria-label="
            t('workspaces.enterAria', {
              name: workspace.name,
              scope: scopeLabel(workspace.scope),
            })
          "
          :disabled="busy"
          @click="chooseWorkspace(workspace)"
        >
          <span class="workspace-option-icon">
            <AppIcon :name="workspace.scope === 'PLATFORM' ? 'platform' : 'tenant'" :size="19" />
          </span>
          <span class="workspace-option-copy">
            <span class="workspace-option-name">{{ workspace.name }}</span>
            <span class="workspace-option-meta">
              {{ scopeLabel(workspace.scope) }} · {{ workspaceDescription(workspace) }}
            </span>
          </span>
          <span class="workspace-option-action">
            <span v-if="pendingId === workspace.id" class="workspace-option-pending">
              {{ t('workspaces.entering') }}
            </span>
            <AppIcon v-else name="arrow" :size="17" />
          </span>
        </button>
      </li>
    </ul>
    <div v-else class="workspace-empty">
      <span class="workspace-empty-icon"><AppIcon name="workspace" :size="24" /></span>
      <strong>{{ t('workspaces.emptyTitle') }}</strong>
      <p>{{ t('workspaces.emptyHint') }}</p>
    </div>
    <p v-if="errorMessage" class="workspaces-error" role="alert">{{ errorMessage }}</p>
    <p class="workspace-note">{{ t('workspaces.note') }}</p>
    <p class="sr-only" role="status" aria-live="polite">
      {{ pendingId ? t('workspaces.enteringStatus') : '' }}
    </p>
  </LoginShell>
</template>

<style scoped>
.workspaces-logout {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  min-height: 32px;
  padding: 4px 10px;
  flex: 0 0 auto;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-control, 8px);
  background: var(--color-surface);
  color: var(--color-text-muted);
  font-size: 12px;
  transition:
    border-color 150ms,
    color 150ms,
    background-color 150ms;
}
.workspaces-logout:hover:not(:disabled) {
  border-color: color-mix(in srgb, var(--color-primary) 35%, var(--color-divider));
  background: color-mix(in srgb, var(--color-primary) 6%, var(--color-surface));
  color: var(--color-primary);
}
.workspaces-logout:disabled {
  cursor: not-allowed;
  opacity: 0.55;
}
.workspace-list {
  display: grid;
  gap: 8px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.workspace-option {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  min-height: 64px;
  padding: 10px 12px;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-control, 8px);
  background: var(--color-surface);
  color: var(--color-text);
  text-align: left;
  transition:
    border-color 150ms,
    background-color 150ms;
}
.workspace-option:hover:not(:disabled) {
  border-color: color-mix(in srgb, var(--color-primary) 45%, var(--color-divider));
  background: color-mix(in srgb, var(--color-primary) 5%, var(--color-surface));
}
.workspace-option:disabled {
  cursor: default;
  opacity: 0.72;
}
.workspace-option.is-pending {
  border-color: var(--color-primary);
  opacity: 1;
}
.workspace-option-icon {
  display: grid;
  place-items: center;
  width: 36px;
  height: 36px;
  flex: 0 0 auto;
  border-radius: var(--radius-control, 8px);
  background: color-mix(in srgb, var(--color-primary) 10%, var(--color-surface));
  color: var(--color-primary);
}
.workspace-option-copy {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}
.workspace-option-name {
  overflow: hidden;
  font-size: 14px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.workspace-option-meta {
  overflow: hidden;
  color: var(--color-text-muted);
  font-size: 12px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.workspace-option-action {
  display: inline-flex;
  align-items: center;
  flex: 0 0 auto;
  color: var(--color-text-muted);
}
.workspace-option-pending {
  color: var(--color-primary);
  font-size: 12px;
  font-weight: 600;
}
.workspace-empty {
  display: grid;
  justify-items: center;
  gap: 8px;
  padding: 24px 16px;
  border: 1px dashed var(--color-divider);
  border-radius: var(--radius-control, 8px);
  text-align: center;
}
.workspace-empty-icon {
  display: grid;
  place-items: center;
  width: 44px;
  height: 44px;
  border-radius: var(--radius-control, 8px);
  background: color-mix(in srgb, var(--color-primary) 8%, var(--color-surface));
  color: var(--color-primary);
}
.workspace-empty strong {
  font-size: 14px;
}
.workspace-empty p {
  color: var(--color-text-muted);
  font-size: 12px;
  line-height: 1.6;
}
.workspaces-error {
  margin-top: 12px;
  padding: 10px 12px;
  border: 1px solid color-mix(in srgb, var(--color-danger) 35%, var(--color-divider));
  border-radius: var(--radius-control, 8px);
  background: color-mix(in srgb, var(--color-danger) 6%, var(--color-surface));
  color: var(--color-danger);
  font-size: 13px;
  overflow-wrap: anywhere;
}
.workspace-note {
  margin-top: 20px;
  padding-top: 16px;
  border-top: 1px solid var(--color-divider);
  color: var(--color-text-muted);
  font-size: 12px;
  line-height: 1.6;
}
@media (max-width: 767px) {
  .workspace-option {
    padding: 8px 10px;
  }
}
@media (pointer: coarse) {
  .workspaces-logout {
    min-height: 44px;
  }
}
@media (prefers-reduced-motion: reduce) {
  .workspace-option,
  .workspaces-logout {
    transition: none;
  }
}
</style>
