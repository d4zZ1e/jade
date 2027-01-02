<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import {
  NAvatar,
  NDrawer,
  NDrawerContent,
  NDropdown,
  NInput,
  NScrollbar,
  NTooltip,
  useMessage,
} from 'naive-ui'
import { appTitle } from '@/config/env'
import AppNavigation from '@/components/AppNavigation.vue'
import AppIcon from '@/components/AppIcon.vue'
import SettingsDrawer from '@/components/SettingsDrawer.vue'
import WorkspaceSwitcher from '@/components/WorkspaceSwitcher.vue'
import { rememberWorkspaceScroll } from '@/router/scroll-state'
import { DEFAULT_WORKSPACE_SETTINGS, useWorkspaceSettingsStore } from '@/stores/settings'
import { useAuthStore } from '@/stores/auth'
import { currentLocale, setLocale, t } from '@/i18n'

const route = useRoute()
const router = useRouter()
const auth = useAuthStore()
const message = useMessage()
const accountMenuOpen = ref(false)
const accountOptions = computed(() => [{ label: t('layout.logout'), key: 'logout' }])
const accountNodeProps = () => ({ role: 'menuitem', tabindex: -1 })
const accountMenuProps = () => ({ role: 'menu', 'aria-label': t('layout.accountMenu') })
const handleAccountAction = (key: string) => {
  if (key !== 'logout') return
  auth.logout()
  message.success(t('layout.loggedOut'))
  void router.replace('/login')
}
const languageMenuOpen = ref(false)
const languageOptions = computed(() => [
  { label: t('layout.languageChinese'), key: 'zh-CN' },
  { label: t('layout.languageEnglish'), key: 'en-US' },
])
const languageNodeProps = () => ({ role: 'menuitem', tabindex: -1 })
const languageMenuProps = () => ({ role: 'menu', 'aria-label': t('layout.languageMenu') })
const currentLanguageLabel = computed(() => (currentLocale.value === 'zh-CN' ? '中文' : 'English'))
const handleLanguageAction = (key: string) => {
  if (key === 'zh-CN' || key === 'en-US') setLocale(key)
}
const settings = useWorkspaceSettingsStore()
const menuOpen = ref(false)
const menuTrigger = ref<HTMLButtonElement>()
const settingsOpen = ref(false)
const settingsTrigger = ref<HTMLButtonElement>()
const settingsFallbackTrigger = ref<HTMLButtonElement>()
const restoreTrigger = ref(true)
const SIDEBAR_COLLAPSED_KEY = 'jade-scaffold:sidebar:v1'
const headerSearchThemeOverrides = {
  borderRadius: 'var(--radius-control, 8px)',
  fontSizeMedium: '13px',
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
const isFluidContent = computed(
  () => route.meta.fullWidth === true || route.meta.workspaceScope !== undefined,
)
const routeTitle = computed(() =>
  route.meta.titleKey ? t(route.meta.titleKey) : String(route.meta.title ?? ''),
)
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
    <a class="skip-link" href="#main-content">{{ t('layout.skipToContent') }}</a>
    <aside class="sidebar" :aria-label="t('layout.sidebarAria')">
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
            </div>
          </div>
        </div>
        <WorkspaceSwitcher
          :collapsed="sidebarCollapsed"
          :show-collapsed-label="settings.sidebar.showCollapsedLabel"
        />
        <AppNavigation
          id="sidebar-navigation"
          :collapsed="sidebarCollapsed"
          :show-collapsed-label="settings.sidebar.showCollapsedLabel"
        />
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
            :aria-label="sidebarCollapsed ? t('layout.expandSidebar') : t('layout.collapseSidebar')"
            :aria-expanded="!sidebarCollapsed"
            aria-controls="sidebar-navigation"
            @click="toggleSidebar"
          >
            <AppIcon :name="sidebarCollapsed ? 'sidebarExpand' : 'sidebarCollapse'" />
            <span v-if="!sidebarCollapsed">{{ t('layout.collapseSidebar') }}</span>
          </button>
        </template>
        {{ sidebarCollapsed ? t('layout.expandSidebar') : t('layout.collapseSidebar') }}
      </NTooltip>
    </aside>
    <div class="workspace">
      <header v-if="settings.topbar.visible" class="topbar">
        <div class="topbar-left">
          <button
            ref="menuTrigger"
            class="icon-button menu-trigger control-ripple"
            :aria-label="t('layout.openNav')"
            :aria-expanded="menuOpen"
            @click="openMenu"
          >
            <AppIcon name="menu" />
          </button>
          <nav
            v-if="settings.breadcrumb.visible"
            class="breadcrumb"
            :class="{ 'has-icon': settings.breadcrumb.showIcon }"
            :aria-label="t('layout.breadcrumbAria')"
          >
            <AppIcon
              v-if="settings.breadcrumb.showIcon"
              class="breadcrumb-icon"
              name="home"
              :size="16"
            />
            <span class="breadcrumb-root">{{ t('layout.workspaceBreadcrumb') }}</span>
            <span class="breadcrumb-divider" aria-hidden="true">/</span>
            <span class="breadcrumb-current" aria-current="page">{{ routeTitle }}</span>
          </nav>
        </div>
        <div class="topbar-search control-ripple input-ripple-field">
          <NInput
            class="header-search-input"
            :placeholder="t('layout.searchPlaceholder')"
            :theme-overrides="headerSearchThemeOverrides"
            :input-props="{ 'aria-label': t('layout.searchAria'), autocomplete: 'off' }"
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
            :aria-label="t('layout.settings')"
            aria-haspopup="dialog"
            :aria-expanded="settingsOpen"
            @click="openSettings"
          >
            <AppIcon name="settings" />
          </button>
          <NDropdown
            v-model:show="languageMenuOpen"
            trigger="click"
            placement="bottom-end"
            :options="languageOptions"
            :node-props="languageNodeProps"
            :menu-props="languageMenuProps"
            @select="handleLanguageAction"
          >
            <button
              type="button"
              class="header-action language-switch control-ripple"
              :aria-label="t('layout.switchLanguage')"
              aria-haspopup="menu"
              :aria-expanded="languageMenuOpen"
            >
              <AppIcon name="language" />
              <span class="language-label">{{ currentLanguageLabel }}</span>
            </button>
          </NDropdown>
          <NDropdown
            v-if="auth.hasSession"
            v-model:show="accountMenuOpen"
            trigger="click"
            :options="accountOptions"
            :node-props="accountNodeProps"
            :menu-props="accountMenuProps"
            @select="handleAccountAction"
          >
            <button
              type="button"
              class="avatar-button control-ripple"
              :aria-label="t('layout.accountAria', { name: auth.displayName })"
              aria-haspopup="menu"
              :aria-expanded="accountMenuOpen"
            >
              <NAvatar round :size="28" class="header-avatar" aria-hidden="true">
                {{ auth.displayName.slice(0, 1).toUpperCase() }}
              </NAvatar>
            </button>
          </NDropdown>
          <button
            v-else
            type="button"
            class="avatar-button control-ripple"
            :aria-label="t('layout.accountFallback')"
          >
            <NAvatar round :size="28" class="header-avatar" aria-hidden="true">J</NAvatar>
          </button>
        </div>
      </header>
      <NScrollbar
        class="workspace-scroll"
        content-class="workspace-scroll-content"
        :x-scrollable="false"
        @scroll="handleWorkspaceScroll"
      >
        <main
          id="main-content"
          tabindex="-1"
          class="main-content"
          :aria-label="routeTitle"
          :class="{ 'main-content--fluid': isFluidContent }"
        >
          <slot />
        </main>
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
      :aria-label="t('layout.openSettings')"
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
      :auto-focus="false"
      @after-leave="afterDrawerLeave"
    >
      <NDrawerContent :closable="false" body-content-class="drawer-content">
        <template #header>
          <div class="drawer-header">
            <strong>{{ appTitle }}</strong>
            <button
              class="icon-button control-ripple"
              :aria-label="t('layout.closeNav')"
              @click="closeMenu"
            >
              <AppIcon name="close" />
            </button>
          </div>
        </template>
        <WorkspaceSwitcher @switched="closeForNavigation" />
        <AppNavigation @navigate="closeForNavigation" />
      </NDrawerContent>
    </NDrawer>
    <SettingsDrawer v-model:show="settingsOpen" @after-leave="afterSettingsLeave" />
  </div>
</template>

<style scoped>
.app-shell {
  --sidebar-width: var(--sidebar-expanded-width, 200px);
  height: 100dvh;
  overflow: hidden;
  background: var(--color-background);
}
.app-shell.sidebar-collapsed {
  --sidebar-width: var(--sidebar-collapsed-width, 56px);
}
.sidebar {
  --sidebar-inline-padding: 8px;
  width: var(--sidebar-width);
  position: fixed;
  inset: 0 auto 0 0;
  z-index: 20;
  display: flex;
  flex-direction: column;
  border-right: 1px solid var(--color-divider);
  background: var(--color-background);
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
  padding: 12px var(--sidebar-inline-padding) 8px;
}
.sidebar-header {
  display: flex;
  align-items: center;
  min-height: 44px;
  margin-bottom: 12px;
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
  width: 28px;
  height: 28px;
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
  font-size: 14px;
  font-weight: 650;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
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
  height: var(--topbar-height, 48px);
  flex: 0 0 auto;
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
  align-items: center;
  gap: 16px;
  padding: 0 12px;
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
  width: clamp(200px, 22vw, 240px);
  max-width: 100%;
  border-radius: var(--radius-control, 8px);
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
  min-width: 20px;
  height: 20px;
  padding: 0 4px;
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
  min-width: 32px;
  height: 32px;
  padding: 0 8px;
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
  background: color-mix(in srgb, var(--color-text-muted) 8%, var(--color-surface));
}
.language-label {
  white-space: nowrap;
}
.avatar-button {
  display: grid;
  place-items: center;
  width: 32px;
  height: 32px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  transition: background-color 150ms;
}
.avatar-button:hover {
  background: color-mix(in srgb, var(--color-text-muted) 8%, var(--color-surface));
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
  padding: var(--content-padding, 12px);
  margin: 0;
  flex: 1 0 auto;
  min-width: 0;
  overflow-wrap: anywhere;
}
.main-content--fluid {
  max-width: none;
  display: flex;
  flex-direction: column;
}
.main-content--fluid :deep(.motion-page) {
  display: flex;
  flex-direction: column;
  flex: 1;
}
.workspace-footer {
  width: 100%;
  flex: 0 0 auto;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 8px;
  max-width: none;
  margin: 0;
  height: var(--footer-height, 32px);
  padding: 0 12px;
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
  margin-bottom: 12px;
}
.sidebar-collapsed .brand {
  flex: 0 0 auto;
  justify-content: center;
  padding-left: 0;
}
.sidebar-collapsed .brand-copy {
  display: none;
}
.sidebar-toggle {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 10px;
  width: 100%;
  min-height: 36px;
  padding: 8px var(--sidebar-inline-padding);
  flex: 0 0 auto;
  border: 0;
  border-top: 1px solid var(--color-divider);
  border-radius: 0;
  background: var(--color-background);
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
  bottom: calc(var(--footer-height, 32px) + 20px);
}
.skip-link:focus {
  transform: translateY(0);
}
@media (min-width: 768px) and (max-width: 1023px) {
  .app-shell {
    --sidebar-width: var(--sidebar-expanded-width, 200px);
  }
  .app-shell.sidebar-collapsed {
    --sidebar-width: var(--sidebar-collapsed-width, 56px);
  }
  .sidebar {
    --sidebar-inline-padding: 12px;
  }
  .sidebar-header {
    margin-bottom: 12px;
  }
  .brand {
    gap: 8px;
    padding: 0;
  }
  .brand-copy strong {
    font-size: 14px;
  }
  .main-content,
  .topbar,
  .workspace-footer {
    padding-inline: 12px;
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
    padding: 8px 12px;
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
    padding: 8px;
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
@media (pointer: coarse) {
  .header-action,
  .avatar-button {
    min-width: 44px;
    height: 44px;
  }
  .sidebar-toggle {
    min-height: 44px;
  }
}
</style>
