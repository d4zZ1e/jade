<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { appTitle } from '@/config/env'
import AppIcon from '@/components/AppIcon.vue'
import { resolveWorkspaceDestination } from '@/router/auth'
import { useAuthStore } from '@/stores/auth'
import type { Workspace, WorkspaceScope } from '@/types/login'

const route = useRoute()
const router = useRouter()
const auth = useAuthStore()
const pendingId = ref<string | null>(null)
const errorMessage = ref('')
const user = computed(() => auth.user)
const workspaces = computed(() => auth.workspaces)
const busy = computed(() => pendingId.value !== null)
const scopeLabel = (scope: WorkspaceScope): string =>
  scope === 'PLATFORM' ? '平台工作空间' : '租户工作空间'
const workspaceDescription = (workspace: Workspace): string =>
  workspace.scope === 'PLATFORM' ? '管理租户、用户与平台角色' : `租户 ID：${workspace.tenantId}`
const chooseWorkspace = async (workspace: Workspace) => {
  if (busy.value) return
  errorMessage.value = ''
  pendingId.value = workspace.id
  try {
    const switched = await auth.switchWorkspace(workspace.id)
    if (!switched) {
      errorMessage.value = '进入工作空间失败，请重试。'
      return
    }
    const current = auth.currentWorkspace
    if (!current) {
      errorMessage.value = '工作空间信息已失效，请重新登录。'
      return
    }
    await router.replace(resolveWorkspaceDestination(route.query.redirect, current, router))
  } catch (error) {
    errorMessage.value = error instanceof Error ? error.message : '进入工作空间失败，请重试。'
  } finally {
    pendingId.value = null
  }
}
const logout = () => {
  auth.logout()
  void router.replace('/login')
}
</script>

<template>
  <div class="workspaces-page">
    <a class="workspaces-skip" href="#main-content">跳转到主内容</a>
    <main id="main-content" class="workspaces-main" tabindex="-1">
      <section class="workspaces-card" aria-labelledby="workspaces-title">
        <header class="workspaces-header">
          <div class="workspaces-brand">
            <span class="workspaces-brand-mark"><AppIcon name="jade" :size="24" /></span>
            <div class="workspaces-brand-copy">
              <strong>{{ appTitle }}</strong>
              <span>WORKSPACE</span>
            </div>
          </div>
          <button type="button" class="workspaces-logout control-ripple" @click="logout">
            <AppIcon name="logout" :size="16" />
            <span>退出登录</span>
          </button>
        </header>
        <div class="workspaces-intro">
          <p class="workspaces-eyebrow">SELECT WORKSPACE</p>
          <h1 id="workspaces-title">选择工作空间</h1>
          <p v-if="workspaces.length > 0">
            你好，{{ user?.name }}。当前账号可访问多个工作空间，请选择要进入的一个。
          </p>
          <p v-else>
            你好，{{ user?.name }}。当前账号暂无可访问的工作空间，请联系管理员开通后再试。
          </p>
        </div>
        <ul v-if="workspaces.length > 0" class="workspace-list" aria-label="可选工作空间">
          <li v-for="workspace in workspaces" :key="workspace.id">
            <button
              type="button"
              class="workspace-option control-ripple"
              :class="{ 'is-pending': pendingId === workspace.id }"
              :aria-label="`进入工作空间：${workspace.name}（${scopeLabel(workspace.scope)}）`"
              :disabled="busy"
              @click="chooseWorkspace(workspace)"
            >
              <span class="workspace-option-icon">
                <AppIcon
                  :name="workspace.scope === 'PLATFORM' ? 'platform' : 'tenant'"
                  :size="20"
                />
              </span>
              <span class="workspace-option-copy">
                <span class="workspace-option-name">{{ workspace.name }}</span>
                <span class="workspace-option-meta">
                  {{ scopeLabel(workspace.scope) }} · {{ workspaceDescription(workspace) }}
                </span>
              </span>
              <span class="workspace-option-action">
                <span v-if="pendingId === workspace.id" class="workspace-option-pending">
                  进入中…
                </span>
                <AppIcon v-else name="arrow" :size="18" />
              </span>
            </button>
          </li>
        </ul>
        <div v-else class="workspace-empty">
          <span class="workspace-empty-icon"><AppIcon name="workspace" :size="26" /></span>
          <strong>暂无可访问的工作空间</strong>
          <p>请确认账号已完成租户成员配置或平台角色分配。</p>
        </div>
        <p v-if="errorMessage" class="workspaces-error" role="alert">{{ errorMessage }}</p>
        <p class="sr-only" role="status" aria-live="polite">
          {{ pendingId ? '正在进入所选工作空间。' : '' }}
        </p>
      </section>
      <p class="workspaces-caption">
        JADE WORKSPACE
        <span aria-hidden="true">/</span>
        选择你的工作空间。
      </p>
    </main>
  </div>
</template>

<style scoped>
.workspaces-page {
  min-height: 100dvh;
  background:
    radial-gradient(
      ellipse at 0% 0%,
      color-mix(in srgb, var(--color-primary) 5%, transparent),
      transparent 55%
    ),
    radial-gradient(
      ellipse at 100% 100%,
      color-mix(in srgb, var(--color-primary) 4%, transparent),
      transparent 50%
    ),
    var(--color-background);
  color: var(--color-text);
}
.workspaces-main {
  min-height: 100dvh;
  padding: 48px 24px;
  display: grid;
  place-content: center;
  justify-items: center;
  gap: 20px;
  outline-offset: -4px;
}
.workspaces-card {
  width: min(680px, calc(100vw - 32px));
  padding: 28px 32px 32px;
  border-radius: 20px;
  background: var(--color-surface);
  box-shadow:
    0 2px 4px color-mix(in srgb, var(--color-primary) 5%, transparent),
    0 18px 48px -18px color-mix(in srgb, var(--color-primary) 24%, transparent);
}
.workspaces-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  padding-bottom: 20px;
  border-bottom: 1px solid var(--color-divider);
}
.workspaces-brand {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}
.workspaces-brand-mark {
  display: grid;
  place-items: center;
  width: 38px;
  height: 38px;
  flex: 0 0 auto;
  border-radius: 11px;
  background: var(--color-primary);
  color: var(--color-on-primary);
}
.workspaces-brand-copy {
  min-width: 0;
}
.workspaces-brand-copy strong {
  display: block;
  font-size: 16px;
  line-height: 1.3;
  overflow-wrap: anywhere;
}
.workspaces-brand-copy span {
  display: block;
  margin-top: 2px;
  color: var(--color-text-muted);
  font-size: 10px;
  letter-spacing: 0.12em;
}
.workspaces-logout {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 36px;
  padding: 6px 12px;
  flex: 0 0 auto;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-control, 8px);
  background: var(--color-surface);
  color: var(--color-text-muted);
  font-size: 13px;
  transition:
    border-color 150ms,
    color 150ms,
    background-color 150ms;
}
.workspaces-logout:hover {
  border-color: color-mix(in srgb, var(--color-primary) 35%, var(--color-divider));
  background: color-mix(in srgb, var(--color-primary) 6%, var(--color-surface));
  color: var(--color-primary);
}
.workspaces-intro {
  padding: 24px 0 18px;
}
.workspaces-eyebrow {
  margin-bottom: 8px;
  color: var(--color-primary);
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.18em;
}
.workspaces-intro h1 {
  margin-bottom: 10px;
  font-size: 28px;
}
.workspaces-intro p:last-child {
  color: var(--color-text-muted);
  font-size: 14px;
  line-height: 1.7;
}
.workspace-list {
  display: grid;
  gap: 10px;
  margin: 0;
  padding: 0;
  list-style: none;
}
.workspace-option {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  min-height: 68px;
  padding: 12px 14px;
  border: 1px solid var(--color-divider);
  border-radius: 12px;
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
  width: 40px;
  height: 40px;
  flex: 0 0 auto;
  border-radius: 10px;
  background: color-mix(in srgb, var(--color-primary) 10%, var(--color-surface));
  color: var(--color-primary);
}
.workspace-option-copy {
  display: flex;
  flex: 1;
  flex-direction: column;
  gap: 3px;
  min-width: 0;
}
.workspace-option-name {
  overflow: hidden;
  font-size: 15px;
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
  padding: 28px 16px;
  border: 1px dashed var(--color-divider);
  border-radius: 12px;
  text-align: center;
}
.workspace-empty-icon {
  display: grid;
  place-items: center;
  width: 48px;
  height: 48px;
  border-radius: 12px;
  background: color-mix(in srgb, var(--color-primary) 8%, var(--color-surface));
  color: var(--color-primary);
}
.workspace-empty strong {
  font-size: 15px;
}
.workspace-empty p {
  color: var(--color-text-muted);
  font-size: 13px;
}
.workspaces-error {
  margin-top: 14px;
  padding: 10px 12px;
  border: 1px solid color-mix(in srgb, var(--color-danger) 35%, var(--color-divider));
  border-radius: var(--radius-control, 8px);
  background: color-mix(in srgb, var(--color-danger) 6%, var(--color-surface));
  color: var(--color-danger);
  font-size: 13px;
  overflow-wrap: anywhere;
}
.workspaces-caption {
  color: var(--color-text-muted);
  font-size: 11px;
  letter-spacing: 0.04em;
  text-align: center;
}
.workspaces-caption span {
  padding: 0 10px;
  color: var(--color-control-border);
}
.workspaces-skip {
  position: fixed;
  top: 8px;
  left: 8px;
  z-index: 100;
  padding: 12px 16px;
  border-radius: var(--radius-control, 8px);
  background: var(--color-primary);
  color: var(--color-on-primary);
  transform: translateY(-180%);
}
.workspaces-skip:focus {
  transform: none;
}
@media (max-width: 767px) {
  .workspaces-main {
    padding: 20px 12px;
    gap: 16px;
  }
  .workspaces-card {
    padding: 20px;
    border-radius: 16px;
  }
  .workspaces-header {
    gap: 10px;
    padding-bottom: 16px;
  }
  .workspaces-brand-copy span {
    display: none;
  }
  .workspaces-logout {
    min-height: 44px;
  }
  .workspaces-intro {
    padding: 20px 0 14px;
  }
  .workspaces-intro h1 {
    font-size: 24px;
  }
  .workspace-option {
    min-height: 64px;
    padding: 10px 12px;
  }
}
@media (pointer: coarse) {
  .workspaces-logout,
  .workspace-option {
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
