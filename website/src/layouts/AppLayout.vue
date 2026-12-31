<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRoute } from 'vue-router'
import { NAvatar, NDrawer, NDrawerContent, NInput, NScrollbar, NTooltip } from 'naive-ui'
import { appTitle } from '@/config/env'
import AppNavigation from '@/components/AppNavigation.vue'
import AppIcon from '@/components/AppIcon.vue'
import SettingsDrawer from '@/components/SettingsDrawer.vue'
import { rememberWorkspaceScroll } from '@/router/scroll-state'
import { DEFAULT_WORKSPACE_SETTINGS, useWorkspaceSettingsStore } from '@/stores/settings'

const route = useRoute()
const settings = useWorkspaceSettingsStore()
const menuOpen = ref(false)
const menuTrigger = ref<HTMLButtonElement>()
const settingsOpen = ref(false)
const settingsTrigger = ref<HTMLButtonElement>()
const settingsFallbackTrigger = ref<HTMLButtonElement>()
const restoreTrigger = ref(true)
const SIDEBAR_COLLAPSED_KEY = 'jade-scaffold:sidebar:v1'
const headerSearchThemeOverrides = {
  borderRadius: 'calc(var(--radius-control, 8px) + 6px)',
  fontSizeMedium: '14px',
  color: 'color-mix(in srgb, var(--color-text-muted) 5%, var(--color-surface))',
  colorHover: 'color-mix(in srgb, var(--color-text-muted) 8%, var(--color-surface))',
  colorFocus: 'var(--color-surface)',
  border: '1px solid color-mix(in srgb, var(--color-text-muted) 16%, var(--color-surface))',
  borderHover: '1px solid var(--color-primary)',
  borderFocus: '2px solid var(--color-primary)',
  boxShadowFocus: 'none',
  placeholderColor: 'var(--color-text-muted)',
}
const readSidebarCollapsed = () => {
  try {
    return window.localStorage.getItem(SIDEBAR_COLLAPSED_KEY) === 'true'
  } catch {
    return false
  }
}
const sidebarCollapsed = ref(readSidebarCollapsed())
const toggleSidebar = () => {
  sidebarCollapsed.value = !sidebarCollapsed.value
  try {
    window.localStorage.setItem(SIDEBAR_COLLAPSED_KEY, String(sidebarCollapsed.value))
  } catch {
    /* 存储受限时保留当前会话中的侧栏状态。 */
  }
}
const openMenu = () => {
  restoreTrigger.value = true
  menuOpen.value = true
}
const openSettings = () => {
  settingsOpen.value = true
}
const afterSettingsLeave = () => {
  const trigger = settingsTrigger.value ?? settingsFallbackTrigger.value
  trigger?.focus()
}
const closeMenu = () => {
  menuOpen.value = false
}
const closeForNavigation = () => {
  restoreTrigger.value = false
  closeMenu()
}
const afterDrawerLeave = () => {
  if (restoreTrigger.value) menuTrigger.value?.focus()
  else document.getElementById('main-content')?.focus({ preventScroll: true })
}
const handleWorkspaceScroll = (event: Event) => {
  const target = event.target
  if (target instanceof HTMLElement) rememberWorkspaceScroll(route.fullPath, target.scrollTop)
}
const shellStyle = computed<Record<string, string>>(() => {
  const style: Record<string, string> = {
    '--topbar-height': `${settings.topbar.height}px`,
    '--footer-height': `${settings.footer.height}px`,
  }
  if (settings.sidebar.width !== DEFAULT_WORKSPACE_SETTINGS.sidebar.width)
    style['--sidebar-expanded-width'] = `${settings.sidebar.width}px`
  if (settings.sidebar.collapsedWidth !== DEFAULT_WORKSPACE_SETTINGS.sidebar.collapsedWidth)
    style['--sidebar-collapsed-width'] = `${settings.sidebar.collapsedWidth}px`
  return style
})
</script>

<template>
  <div
    class="app-shell"
    :class="{
      'sidebar-collapsed': sidebarCollapsed,
      'has-fixed-footer': settings.footer.visible && settings.footer.fixed,
    }"
    :style="shellStyle"
  >
    <a class="skip-link" href="#main-content">跳转到主内容</a>
    <aside class="sidebar" aria-label="工作空间侧栏">
      <NScrollbar
        class="sidebar-scroll"
        content-class="sidebar-scroll-content"
        :x-scrollable="false"
      >
        <div class="sidebar-header">
          <div class="brand">
            <span class="brand-mark"><AppIcon name="jade" :size="24" /></span>
            <div class="brand-copy">
              <strong>{{ appTitle }}</strong>
              <span>你的下一个开发起点</span>
            </div>
          </div>
        </div>
        <div class="navigation-heading">工作空间</div>
        <AppNavigation
          id="sidebar-navigation"
          :collapsed="sidebarCollapsed"
          :show-collapsed-label="settings.sidebar.showCollapsedLabel"
        />
        <div class="sidebar-note">
          <span class="sidebar-note-line"></span>
          <p>
            清晰的结构，
            <br />
            自由的扩展。
          </p>
          <span>BUILT FOR YOUR NEXT IDEA</span>
        </div>
        <div class="sidebar-footer">
          <span class="status-dot" aria-hidden="true"></span>
          <span>Jade · v0.1.0</span>
        </div>
      </NScrollbar>
      <NTooltip
        placement="right"
        trigger="hover"
        :disabled="!sidebarCollapsed || settings.sidebar.showCollapsedLabel"
        :delay="100"
      >
        <template #trigger>
          <button
            class="sidebar-toggle control-ripple"
            :aria-label="sidebarCollapsed ? '展开侧边栏' : '收起侧边栏'"
            :aria-expanded="!sidebarCollapsed"
            aria-controls="sidebar-navigation"
            @click="toggleSidebar"
          >
            <AppIcon :name="sidebarCollapsed ? 'sidebarExpand' : 'sidebarCollapse'" />
            <span v-if="!sidebarCollapsed">收起侧边栏</span>
          </button>
        </template>
        {{ sidebarCollapsed ? '展开侧边栏' : '收起侧边栏' }}
      </NTooltip>
    </aside>
    <div class="workspace">
      <header v-if="settings.topbar.visible" class="topbar">
        <div class="topbar-left">
          <button
            ref="menuTrigger"
            class="icon-button menu-trigger control-ripple"
            aria-label="打开导航"
            :aria-expanded="menuOpen"
            @click="openMenu"
          >
            <AppIcon name="menu" />
          </button>
          <nav
            v-if="settings.breadcrumb.visible"
            class="breadcrumb"
            :class="{ 'has-icon': settings.breadcrumb.showIcon }"
            aria-label="面包屑"
          >
            <AppIcon
              v-if="settings.breadcrumb.showIcon"
              class="breadcrumb-icon"
              name="home"
              :size="16"
            />
            <span class="breadcrumb-root">工作空间</span>
            <span class="breadcrumb-divider" aria-hidden="true">/</span>
            <span class="breadcrumb-current" aria-current="page">{{ route.meta.title }}</span>
          </nav>
        </div>
        <div class="topbar-search control-ripple input-ripple-field">
          <NInput
            class="header-search-input"
            placeholder="搜索"
            :theme-overrides="headerSearchThemeOverrides"
            :input-props="{ 'aria-label': '全局搜索（暂未开放）', autocomplete: 'off' }"
          >
            <template #prefix>
              <AppIcon name="search" :size="18" />
            </template>
            <template #suffix>
              <span class="search-shortcuts" aria-hidden="true">
                <kbd class="search-key">⌘</kbd>
                <kbd class="search-key">K</kbd>
              </span>
            </template>
          </NInput>
        </div>
        <div class="topbar-actions">
          <button
            ref="settingsTrigger"
            type="button"
            class="header-action control-ripple"
            aria-label="设置"
            aria-haspopup="dialog"
            :aria-expanded="settingsOpen"
            @click="openSettings"
          >
            <AppIcon name="settings" />
          </button>
          <button
            type="button"
            class="header-action language-switch control-ripple"
            aria-label="切换语言"
          >
            <AppIcon name="language" />
            <span class="language-label">中文</span>
          </button>
          <button type="button" class="avatar-button control-ripple" aria-label="账户：Jade">
            <NAvatar round :size="36" class="header-avatar" aria-hidden="true">J</NAvatar>
          </button>
        </div>
      </header>
      <NScrollbar
        class="workspace-scroll"
        content-class="workspace-scroll-content"
        :x-scrollable="false"
        @scroll="handleWorkspaceScroll"
      >
        <main id="main-content" tabindex="-1" class="main-content"><slot /></main>
        <footer v-if="settings.footer.visible && !settings.footer.fixed" class="workspace-footer">
          <span class="footer-copyright">{{ settings.footer.copyright }}</span>
          <span class="footer-signature">{{ appTitle }}</span>
        </footer>
      </NScrollbar>
      <footer
        v-if="settings.footer.visible && settings.footer.fixed"
        class="workspace-footer workspace-footer--fixed"
      >
        <span class="footer-copyright">{{ settings.footer.copyright }}</span>
        <span class="footer-signature">{{ appTitle }}</span>
      </footer>
    </div>
    <button
      v-if="!settings.topbar.visible"
      ref="settingsFallbackTrigger"
      type="button"
      class="settings-fab control-ripple"
      aria-label="打开设置"
      aria-haspopup="dialog"
      @click="openSettings"
    >
      <AppIcon name="settings" />
    </button>
    <NDrawer
      v-model:show="menuOpen"
      :width="280"
      placement="left"
      :trap-focus="true"
      :auto-focus="true"
      @after-leave="afterDrawerLeave"
    >
      <NDrawerContent :closable="false" body-content-class="drawer-content">
        <template #header>
          <div class="drawer-header">
            <strong>{{ appTitle }}</strong>
            <button class="icon-button control-ripple" aria-label="关闭导航" @click="closeMenu">
              <AppIcon name="close" />
            </button>
          </div>
        </template>
        <AppNavigation @navigate="closeForNavigation" />
      </NDrawerContent>
    </NDrawer>
    <SettingsDrawer v-model:show="settingsOpen" @after-leave="afterSettingsLeave" />
  </div>
</template>

<style scoped>
.app-shell {
  --sidebar-width: var(--sidebar-expanded-width, 232px);
  height: 100dvh;
  overflow: hidden;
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
}
.app-shell.sidebar-collapsed {
  --sidebar-width: var(--sidebar-collapsed-width, 72px);
}
.sidebar {
  --sidebar-inline-padding: 16px;
  width: var(--sidebar-width);
  position: fixed;
  inset: 0 auto 0 0;
  z-index: 20;
  display: flex;
  flex-direction: column;
  border-right: 1px solid var(--color-divider);
  background: var(--color-intro-surface);
  overflow: hidden;
  transition: width 200ms cubic-bezier(0.22, 1, 0.36, 1);
}
.sidebar-scroll {
  flex: 1;
  min-height: 0;
}
.sidebar :deep(.sidebar-scroll-content) {
  display: flex;
  flex-direction: column;
  min-height: 100%;
  padding: 20px var(--sidebar-inline-padding) 12px;
}
.sidebar-header {
  display: flex;
  align-items: center;
  min-height: 44px;
  margin-bottom: 32px;
}
.brand {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
  padding-left: 4px;
}
.brand-mark {
  display: grid;
  place-items: center;
  width: 40px;
  height: 40px;
  flex: 0 0 auto;
  border-radius: calc(var(--radius-control, 8px) + 2px);
  background: var(--color-primary);
  color: var(--color-on-primary);
}
.brand-copy {
  flex: 1;
  min-width: 0;
}
.brand-copy strong {
  display: block;
  font-size: 16px;
  font-weight: 650;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.brand-copy > span {
  display: block;
  font-size: 12px;
  color: var(--color-text-muted);
  margin-top: 4px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.navigation-heading {
  padding: 0 16px;
  margin-bottom: 12px;
  color: var(--color-text-muted);
  font-size: 12px;
}
.sidebar-note {
  margin-top: auto;
  padding: 40px 12px 24px;
}
.sidebar-note-line {
  display: block;
  width: 24px;
  height: 2px;
  background: var(--color-primary);
  margin-bottom: 16px;
}
.sidebar-note p {
  font-size: 18px;
  font-weight: 500;
  line-height: 1.7;
}
.sidebar-note > span:last-child {
  display: block;
  font-size: 10px;
  letter-spacing: 0.08em;
  margin-top: 12px;
  color: var(--color-text-muted);
}
.sidebar-footer {
  display: flex;
  gap: 8px;
  align-items: center;
  border-top: 1px solid var(--color-divider);
  padding: 16px 12px 0;
  font-size: 12px;
  color: var(--color-text-muted);
}
.status-dot {
  height: 6px;
  width: 6px;
  border-radius: 50%;
  background: var(--color-primary);
}
.workspace {
  margin-left: var(--sidebar-width);
  height: 100dvh;
  min-width: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  transition: margin-left 200ms cubic-bezier(0.22, 1, 0.36, 1);
}
.workspace-scroll {
  flex: 1;
  min-height: 0;
}
.workspace :deep(.workspace-scroll-content) {
  display: flex;
  flex-direction: column;
  min-height: 100%;
}
.topbar {
  height: var(--topbar-height, 72px);
  flex: 0 0 auto;
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
  align-items: center;
  gap: 16px;
  padding: 0 24px;
  background: var(--color-surface);
  border-bottom: 1px solid var(--color-divider);
}
.topbar-left {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}
.breadcrumb-icon {
  flex: 0 0 auto;
  color: var(--color-text-muted);
}
.breadcrumb {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
  font-size: 14px;
}
.breadcrumb-root,
.breadcrumb-divider {
  color: var(--color-text-muted);
  white-space: nowrap;
}
.breadcrumb-current {
  color: var(--color-text);
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.topbar-search {
  width: clamp(220px, 24vw, 280px);
  max-width: 100%;
  border-radius: calc(var(--radius-control, 8px) + 6px);
}
.header-search-input {
  width: 100%;
}
.topbar-search :deep(.n-input__prefix) {
  color: var(--color-text-muted);
  margin-right: 10px;
}
.topbar-search :deep(.n-input__suffix) {
  margin-left: 8px;
}
.search-shortcuts {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
.search-key {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 26px;
  height: 26px;
  padding: 0 7px;
  border: 1px solid color-mix(in srgb, var(--color-text-muted) 14%, var(--color-surface));
  border-radius: calc(var(--radius-control, 8px) - 1px);
  background: var(--color-surface);
  color: var(--color-text-muted);
  font-family: inherit;
  font-size: 13px;
  font-weight: 500;
  line-height: 1;
}
.topbar-actions {
  display: flex;
  align-items: center;
  justify-self: end;
  gap: 4px;
  min-width: 0;
}
.header-action {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  min-width: 44px;
  height: 44px;
  padding: 0 12px;
  border: 0;
  border-radius: var(--radius-control, 8px);
  background: transparent;
  color: var(--color-text-muted);
  font-size: 13px;
  transition:
    background-color 150ms,
    color 150ms;
}
.header-action:hover {
  color: var(--color-text);
  background: var(--color-background);
}
.language-label {
  white-space: nowrap;
}
.avatar-button {
  display: grid;
  place-items: center;
  width: 44px;
  height: 44px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  transition: background-color 150ms;
}
.avatar-button:hover {
  background: var(--color-background);
}
.header-avatar {
  background: var(--color-primary);
  color: var(--color-on-primary);
  font-size: 14px;
  font-weight: 650;
}
.main-content {
  width: 100%;
  max-width: 1200px;
  padding: 24px;
  margin: 0;
  flex: 1 0 auto;
  min-width: 0;
  overflow-wrap: anywhere;
}
.workspace-footer {
  width: 100%;
  flex: 0 0 auto;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 8px;
  max-width: 1200px;
  margin: 0;
  height: var(--footer-height, 64px);
  padding: 0 24px;
  font-size: 12px;
  color: var(--color-text-muted);
}
.workspace-footer::before {
  content: '';
  flex: 1 1 0;
}
.workspace-footer--fixed {
  max-width: none;
  border-top: 1px solid var(--color-divider);
  background: var(--color-surface);
}
.footer-copyright,
.footer-signature {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.footer-copyright {
  flex: 0 1 auto;
  text-align: center;
}
.footer-signature {
  flex: 1 1 0;
  text-align: right;
}
.icon-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 44px;
  width: 44px;
  padding: 0;
  flex: 0 0 auto;
  border: 1px solid var(--color-control-border);
  border-radius: var(--radius-control, 8px);
  background: var(--color-surface);
  color: var(--color-text);
  transition: background-color 150ms;
}
.icon-button:hover {
  color: var(--color-primary);
  border-color: color-mix(in srgb, var(--color-primary) 30%, var(--color-divider));
  background: color-mix(in srgb, var(--color-primary) 6%, var(--color-surface));
}
.menu-trigger {
  display: none;
}
.sidebar-collapsed .sidebar-header {
  justify-content: center;
  margin-bottom: 32px;
}
.sidebar-collapsed .brand {
  flex: 0 0 auto;
  justify-content: center;
  padding-left: 0;
}
.sidebar-collapsed .brand-copy,
.sidebar-collapsed .navigation-heading,
.sidebar-collapsed .sidebar-note {
  display: none;
}
.sidebar-collapsed .sidebar-footer {
  justify-content: center;
  margin-top: auto;
  padding-inline: 0;
}
.sidebar-collapsed .sidebar-footer > span:not(.status-dot) {
  display: none;
}
.sidebar-toggle {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 10px;
  width: 100%;
  min-height: 52px;
  padding: 12px var(--sidebar-inline-padding);
  flex: 0 0 auto;
  border: 0;
  border-top: 1px solid var(--color-divider);
  border-radius: 0;
  background: var(--color-intro-surface);
  color: var(--color-text-muted);
  font-size: 14px;
  font-weight: 600;
  transition:
    background-color 150ms,
    color 150ms;
}
.sidebar-toggle:hover {
  color: var(--color-primary);
  background: color-mix(in srgb, var(--color-primary) 6%, var(--color-surface));
}
.sidebar-collapsed .sidebar {
  --sidebar-inline-padding: 12px;
}
.sidebar-collapsed .sidebar-toggle {
  gap: 0;
  padding-inline: 0;
}
.drawer-header {
  display: flex;
  justify-content: space-between;
  gap: 16px;
  align-items: center;
  width: 100%;
}
.drawer-header strong {
  overflow-wrap: anywhere;
}
.skip-link {
  position: fixed;
  top: 8px;
  left: 8px;
  z-index: 10000;
  padding: 12px 16px;
  background: var(--color-primary);
  color: var(--color-on-primary);
  border-radius: var(--radius-control, 8px);
  transform: translateY(-180%);
}
.settings-fab {
  position: fixed;
  right: 24px;
  bottom: 24px;
  z-index: 30;
  display: grid;
  place-items: center;
  width: 46px;
  height: 46px;
  padding: 0;
  border: 1px solid var(--color-control-border);
  border-radius: var(--radius-control, 8px);
  background: var(--color-surface);
  color: var(--color-primary);
  box-shadow: 0 8px 24px color-mix(in srgb, var(--color-text) 12%, transparent);
}
.settings-fab:hover {
  border-color: var(--color-primary);
  background: color-mix(in srgb, var(--color-primary) 7%, var(--color-surface));
}
.app-shell.has-fixed-footer .settings-fab {
  bottom: calc(var(--footer-height, 64px) + 20px);
}
.skip-link:focus {
  transform: translateY(0);
}
@media (min-width: 768px) and (max-width: 1023px) {
  .app-shell {
    --sidebar-width: var(--sidebar-expanded-width, 200px);
  }
  .app-shell.sidebar-collapsed {
    --sidebar-width: var(--sidebar-collapsed-width, 72px);
  }
  .sidebar {
    --sidebar-inline-padding: 12px;
  }
  .sidebar-header {
    margin-bottom: 32px;
  }
  .brand {
    gap: 8px;
    padding: 0;
  }
  .brand-copy strong {
    font-size: 14px;
  }
  .brand-copy > span {
    display: none;
  }
  .main-content,
  .topbar,
  .workspace-footer {
    padding-inline: 20px;
  }
  .topbar {
    grid-template-columns: minmax(0, 1fr) auto auto;
    gap: 12px;
  }
  .topbar-search {
    width: clamp(180px, 24vw, 220px);
  }
  .breadcrumb-root,
  .breadcrumb-divider,
  .language-label {
    display: none;
  }
  .breadcrumb.has-icon .breadcrumb-icon {
    display: block;
  }
  .language-switch {
    width: 44px;
    padding: 0;
  }
}
@media (max-width: 767px) {
  .sidebar {
    display: none;
  }
  .workspace {
    margin-left: 0;
  }
  .menu-trigger {
    display: inline-flex;
  }
  .topbar {
    grid-template-columns: minmax(0, 1fr) auto;
    grid-template-areas:
      'left actions'
      'search search';
    gap: 12px 8px;
    height: auto;
    min-height: 0;
    padding: 12px 16px;
  }
  .topbar-left {
    grid-area: left;
    gap: 8px;
  }
  .topbar-search {
    grid-area: search;
    width: 100%;
  }
  .topbar-actions {
    grid-area: actions;
    gap: 2px;
  }
  .main-content {
    padding: 24px 16px;
  }
  .workspace-footer {
    padding: 0 16px;
  }
  .breadcrumb-root,
  .breadcrumb-divider,
  .language-label {
    display: none;
  }
  .breadcrumb.has-icon .breadcrumb-icon {
    display: block;
  }
  .language-switch {
    width: 44px;
    padding: 0;
  }
  .footer-signature {
    display: none;
  }
  .workspace-footer::before {
    display: none;
  }
  .footer-copyright {
    flex: 1 1 auto;
  }
}
</style>
