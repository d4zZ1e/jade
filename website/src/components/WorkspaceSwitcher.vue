<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'
import { NDropdown, useMessage } from 'naive-ui'
import AppIcon from '@/components/AppIcon.vue'
import { workspaceHomePath } from '@/router/navigation'
import { useAuthStore } from '@/stores/auth'
import { t } from '@/i18n'
import type { Workspace, WorkspaceScope } from '@/types/login'

const props = withDefaults(defineProps<{ collapsed?: boolean; showCollapsedLabel?: boolean }>(), {
  collapsed: false,
  showCollapsedLabel: false,
})
const emit = defineEmits<{ switched: [workspace: Workspace] }>()
const auth = useAuthStore()
const router = useRouter()
const message = useMessage()
const menuOpen = ref(false)
const switchingId = ref<string | null>(null)
const switchError = ref('')
const current = computed(() => auth.currentWorkspace)
const showLabel = computed(() => !props.collapsed || props.showCollapsedLabel)
const compact = computed(() => Boolean(props.collapsed && !props.showCollapsedLabel))
const scopeLabel = (scope: WorkspaceScope): string =>
  scope === 'PLATFORM' ? t('scope.platform') : t('scope.tenant')
const workspaceIcon = computed(() => (current.value?.scope === 'PLATFORM' ? 'platform' : 'tenant'))
const triggerLabel = computed(() =>
  current.value ? t('switcher.trigger', { name: current.value.name }) : t('switcher.select'),
)
const workspaceOptions = computed(() =>
  auth.workspaces.map((workspace) => ({
    label: t('switcher.option', {
      name: workspace.name,
      scope: scopeLabel(workspace.scope),
    }),
    key: workspace.id,
    disabled: workspace.id === auth.selectedWorkspaceId || switchingId.value !== null,
  })),
)
const nodeProps = () => ({ role: 'menuitem', tabindex: -1 })
const menuProps = () => ({ role: 'menu', 'aria-label': t('switcher.menu') })
const handleSelect = async (key: string | number) => {
  const workspaceId = String(key)
  if (!current.value || workspaceId === auth.selectedWorkspaceId || switchingId.value !== null)
    return
  switchError.value = ''
  switchingId.value = workspaceId
  menuOpen.value = false
  try {
    const switched = await auth.switchWorkspace(workspaceId)
    if (!switched) {
      if (auth.hasSession) switchError.value = t('switcher.error')
      return
    }
    const next = auth.currentWorkspace
    if (!next) return
    await router.replace(workspaceHomePath(next.scope, auth.permissions))
    message.success(t('switcher.success', { name: next.name }))
    emit('switched', next)
  } catch (error) {
    switchError.value = error instanceof Error ? error.message : t('switcher.error')
  } finally {
    switchingId.value = null
  }
}
</script>

<template>
  <div
    v-if="current"
    class="workspace-switcher"
    :class="{ 'is-collapsed': collapsed, 'show-label': showLabel, 'is-compact': compact }"
  >
    <NDropdown
      v-if="auth.workspaces.length > 1"
      v-model:show="menuOpen"
      trigger="click"
      :placement="compact ? 'right-start' : 'bottom-start'"
      :options="workspaceOptions"
      :node-props="nodeProps"
      :menu-props="menuProps"
      @select="handleSelect"
    >
      <button
        type="button"
        class="workspace-trigger control-ripple"
        :aria-label="triggerLabel"
        aria-haspopup="menu"
        :aria-expanded="menuOpen"
        :title="compact ? current.name : undefined"
        :disabled="switchingId !== null"
      >
        <span class="workspace-icon">
          <AppIcon :name="workspaceIcon" :size="16" />
        </span>
        <span v-if="showLabel" class="workspace-copy">
          <span class="workspace-name">
            {{ switchingId ? t('switcher.switching') : current.name }}
          </span>
          <span class="workspace-scope">{{ scopeLabel(current.scope) }}</span>
        </span>
        <AppIcon v-if="showLabel" class="workspace-chevron" name="chevronDown" :size="14" />
      </button>
    </NDropdown>
    <div
      v-else
      class="workspace-static"
      role="group"
      :aria-label="t('switcher.current', { name: current.name })"
      :title="compact ? current.name : undefined"
    >
      <span class="workspace-icon">
        <AppIcon :name="workspaceIcon" :size="16" />
      </span>
      <span v-if="showLabel" class="workspace-copy">
        <span class="workspace-name">{{ current.name }}</span>
        <span class="workspace-scope">{{ scopeLabel(current.scope) }}</span>
      </span>
    </div>
    <p v-if="switchError" class="workspace-error" :class="{ 'sr-only': compact }" role="alert">
      {{ switchError }}
    </p>
  </div>
</template>

<style scoped>
.workspace-switcher {
  margin-bottom: 12px;
}
.workspace-trigger,
.workspace-static {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  min-height: 44px;
  padding: 6px 8px;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-control, 8px);
  background: color-mix(in srgb, var(--color-primary) 4%, var(--color-surface));
  color: var(--color-text);
  text-align: left;
  transition:
    border-color 150ms,
    background-color 150ms;
}
.workspace-trigger:hover:not(:disabled) {
  border-color: color-mix(in srgb, var(--color-primary) 35%, var(--color-divider));
  background: color-mix(in srgb, var(--color-primary) 7%, var(--color-surface));
}
.workspace-trigger:disabled {
  cursor: wait;
  opacity: 0.75;
}
.workspace-icon {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  flex: 0 0 auto;
  border-radius: calc(var(--radius-control, 8px) - 1px);
  background: color-mix(in srgb, var(--color-primary) 11%, var(--color-surface));
  color: var(--color-primary);
}
.workspace-copy {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 1px;
  min-width: 0;
  line-height: 1.25;
}
.workspace-name {
  overflow: hidden;
  font-size: 13px;
  font-weight: 600;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.workspace-scope {
  overflow: hidden;
  color: var(--color-text-muted);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.workspace-chevron {
  flex: 0 0 auto;
  color: var(--color-text-muted);
}
.workspace-error {
  margin-top: 6px;
  color: var(--color-danger);
  font-size: 12px;
  line-height: 1.4;
  overflow-wrap: anywhere;
}
.workspace-switcher.is-collapsed {
  display: flex;
  flex-direction: column;
  align-items: center;
}
.workspace-switcher.is-collapsed .workspace-trigger,
.workspace-switcher.is-collapsed .workspace-static {
  justify-content: center;
  width: 36px;
  height: 36px;
  min-height: 36px;
  padding: 0;
}
.workspace-switcher.is-collapsed.show-label .workspace-trigger,
.workspace-switcher.is-collapsed.show-label .workspace-static {
  width: 100%;
  height: auto;
  min-height: 48px;
  padding: 6px 2px;
  flex-direction: column;
  gap: 4px;
}
.workspace-switcher.is-collapsed.show-label .workspace-copy {
  align-items: center;
  width: 100%;
}
.workspace-switcher.is-collapsed.show-label .workspace-scope {
  display: none;
}
.workspace-switcher.is-collapsed.show-label .workspace-name {
  max-width: 100%;
  font-size: 11px;
  font-weight: 500;
  text-align: center;
}
@media (pointer: coarse) {
  .workspace-trigger,
  .workspace-static {
    min-height: 44px;
  }
  .workspace-switcher.is-collapsed .workspace-trigger,
  .workspace-switcher.is-collapsed .workspace-static {
    width: 44px;
    height: 44px;
    min-height: 44px;
  }
}
</style>
