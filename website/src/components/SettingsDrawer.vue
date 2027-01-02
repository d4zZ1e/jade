<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import type { Directive, HTMLAttributes } from 'vue'
import { storeToRefs } from 'pinia'
import { useReducedMotion } from 'motion-v'
import {
  NDrawer,
  NDrawerContent,
  NInput,
  NRadioButton,
  NRadioGroup,
  NSelect,
  NSlider,
  NSwitch,
  NTabPane,
  NTabs,
} from 'naive-ui'
import AppIcon from '@/components/AppIcon.vue'
import { useAppearanceStore } from '@/stores/appearance'
import type { ThemeMode } from '@/stores/appearance'
import {
  COPYRIGHT_MAX_LENGTH,
  FOOTER_HEIGHT_RANGE,
  RADIUS_RANGE,
  SIDEBAR_COLLAPSED_WIDTH_RANGE,
  SIDEBAR_WIDTH_RANGE,
  TOPBAR_HEIGHT_RANGE,
  useWorkspaceSettingsStore,
} from '@/stores/settings'
import type { AnimationType } from '@/stores/settings'
import { motionDistance, motionDuration, motionEasing, motionScale } from '@/theme/motion'
import { themeColorPresets } from '@/theme/tokens'
import type { ThemePalette } from '@/theme/tokens'
import { t } from '@/i18n'

const props = defineProps<{ show: boolean }>()
const emit = defineEmits<{
  'update:show': [value: boolean]
  'after-leave': []
}>()

const appearance = useAppearanceStore()
const { mode, isDark } = storeToRefs(appearance)
const settings = useWorkspaceSettingsStore()
const reducedMotion = useReducedMotion()

const modeOptions = computed<readonly { value: ThemeMode; label: string; icon: string }[]>(() => [
  { value: 'light', label: t('settings.themeMode.light'), icon: 'sun' },
  { value: 'dark', label: t('settings.themeMode.dark'), icon: 'moon' },
  { value: 'system', label: t('settings.themeMode.system'), icon: 'system' },
])
const animationOptions = computed<{ label: string; value: AnimationType }[]>(() => [
  { label: t('settings.animation.slide'), value: 'slide' },
  { label: t('settings.animation.fade'), value: 'fade' },
  { label: t('settings.animation.zoom'), value: 'zoom' },
  { label: t('settings.animation.none'), value: 'none' },
])

type SettingsTab = 'theme' | 'layout'
const activeTab = ref<SettingsTab>('theme')
const animationOpen = ref(false)
const tabsAnimated = computed(() => !reducedMotion.value && settings.animation !== 'none')
const tabsAnimationStyle = computed<Record<string, string>>(() => ({
  '--settings-tab-enter-duration': `${motionDuration.swap}s`,
  '--settings-tab-exit-duration': `${motionDuration.exit}s`,
  '--settings-tab-enter-ease': `cubic-bezier(${motionEasing.standard.join(', ')})`,
  '--settings-tab-exit-ease': `cubic-bezier(${motionEasing.exit.join(', ')})`,
  '--settings-tab-slide-offset': `${motionDistance.sm}px`,
  '--settings-tab-slide-exit': `-${motionDistance.sm / 2}px`,
  '--settings-tab-zoom': `${motionScale.zoom}`,
  '--settings-tab-zoom-exit': `${motionScale.exit}`,
}))

const handleTabChange = (value: string | number) => {
  if (value === 'theme' || value === 'layout') activeTab.value = value
}
const focusTab = (name: SettingsTab) => {
  void nextTick(() => document.getElementById(`settings-tab-${name}`)?.focus())
}
const handleTabKeydown = (event: KeyboardEvent, current: SettingsTab) => {
  let next: SettingsTab | undefined
  if (event.key === 'ArrowRight') next = current === 'theme' ? 'layout' : 'theme'
  else if (event.key === 'ArrowLeft') next = current === 'layout' ? 'theme' : 'layout'
  else if (event.key === 'Home') next = 'theme'
  else if (event.key === 'End') next = 'layout'
  else if (event.key === 'Enter' || event.key === ' ') {
    event.preventDefault()
    activeTab.value = current
    return
  }
  if (!next) return
  event.preventDefault()
  activeTab.value = next
  focusTab(next)
}
const tabPropsFor = (name: SettingsTab): HTMLAttributes => ({
  id: `settings-tab-${name}`,
  role: 'tab',
  tabindex: activeTab.value === name ? 0 : -1,
  'aria-selected': activeTab.value === name,
  'aria-controls': `settings-panel-${name}`,
  onKeydown: (event: KeyboardEvent) => handleTabKeydown(event, name),
})
const syncSliderLabel = (element: HTMLElement, label: string) => {
  element
    .querySelectorAll<HTMLElement>('[role="slider"]')
    .forEach((handle) => handle.setAttribute('aria-label', label))
}
const vSliderLabel: Directive<HTMLElement, string> = {
  mounted: (element, binding) => syncSliderLabel(element, binding.value),
  updated: (element, binding) => syncSliderLabel(element, binding.value),
}
type SelectA11yState = { label: string; expanded: boolean }
const syncSelectA11y = (element: HTMLElement, state: SelectA11yState) => {
  const trigger = element.querySelector<HTMLElement>('.n-base-selection-label')
  if (!trigger) return
  trigger.setAttribute('role', 'combobox')
  trigger.setAttribute('aria-label', state.label)
  trigger.setAttribute('aria-haspopup', 'listbox')
  trigger.setAttribute('aria-expanded', String(state.expanded))
}
const vSelectA11y: Directive<HTMLElement, SelectA11yState> = {
  mounted: (element, binding) => syncSelectA11y(element, binding.value),
  updated: (element, binding) => syncSelectA11y(element, binding.value),
}

const setThemeMode = (value: string | number) => {
  if (value === 'light' || value === 'dark' || value === 'system') appearance.setMode(value)
}
const setShow = (value: boolean) => emit('update:show', value)
const selectPalette = (value: ThemePalette) => settings.setPalette(value)
const setRadius = (value: number | [number, number]) => {
  if (typeof value === 'number') settings.setRadius(value)
}
const setTopbarVisible = (value: boolean) => settings.updateTopbar({ visible: value })
const setTopbarHeight = (value: number | [number, number]) => {
  if (typeof value === 'number') settings.updateTopbar({ height: value })
}
const setBreadcrumbVisible = (value: boolean) => settings.updateBreadcrumb({ visible: value })
const setBreadcrumbIcon = (value: boolean) => settings.updateBreadcrumb({ showIcon: value })
const setSidebarWidth = (value: number | [number, number]) => {
  if (typeof value === 'number') settings.updateSidebar({ width: value })
}
const setSidebarCollapsedWidth = (value: number | [number, number]) => {
  if (typeof value === 'number') settings.updateSidebar({ collapsedWidth: value })
}
const setCollapsedLabel = (value: boolean) => settings.updateSidebar({ showCollapsedLabel: value })
const setFooterVisible = (value: boolean) => settings.updateFooter({ visible: value })
const setFooterFixed = (value: boolean) => settings.updateFooter({ fixed: value })
const setFooterHeight = (value: number | [number, number]) => {
  if (typeof value === 'number') settings.updateFooter({ height: value })
}
const setCopyright = (value: string) => settings.updateFooter({ copyright: value })
const setAnimation = (value: string | number | null) => {
  if (value === 'slide' || value === 'fade' || value === 'zoom' || value === 'none')
    settings.setAnimation(value)
}
const setAnimationOpen = (value: boolean) => {
  animationOpen.value = value
}
</script>

<template>
  <NDrawer
    class="settings-drawer"
    :show="props.show"
    placement="right"
    width="min(460px, 100vw)"
    :trap-focus="true"
    :auto-focus="false"
    @update:show="setShow"
    @after-leave="emit('after-leave')"
  >
    <NDrawerContent :closable="false" body-content-class="settings-drawer-body">
      <template #header>
        <div class="settings-drawer-header">
          <div class="settings-title">
            <span class="settings-title-icon" aria-hidden="true">
              <AppIcon name="settings" :size="20" />
            </span>
            <div>
              <span class="settings-eyebrow">{{ t('settings.eyebrow') }}</span>
              <strong>{{ t('settings.title') }}</strong>
            </div>
          </div>
          <button
            type="button"
            class="settings-close-button control-ripple"
            :aria-label="t('settings.close')"
            @click="setShow(false)"
          >
            <AppIcon name="close" />
          </button>
        </div>
      </template>

      <NTabs
        class="settings-tabs"
        :class="`settings-animation-${settings.animation}`"
        :style="tabsAnimationStyle"
        type="line"
        size="large"
        justify-content="space-evenly"
        :animated="tabsAnimated"
        :value="activeTab"
        @update:value="handleTabChange"
      >
        <NTabPane
          id="settings-panel-theme"
          key="settings-theme-pane"
          name="theme"
          :tab="t('settings.tabTheme')"
          role="tabpanel"
          aria-labelledby="settings-tab-theme"
          :tab-props="tabPropsFor('theme')"
        >
          <div class="settings-sections">
            <section class="settings-card" aria-labelledby="settings-theme-mode-title">
              <div class="section-heading">
                <span class="section-icon" aria-hidden="true">
                  <AppIcon name="sun" :size="18" />
                </span>
                <div>
                  <h3 id="settings-theme-mode-title">{{ t('settings.themeMode.title') }}</h3>
                  <p>{{ t('settings.themeMode.description') }}</p>
                </div>
              </div>
              <NRadioGroup
                class="theme-mode-tabs"
                name="drawer-theme-mode"
                :aria-label="t('settings.themeMode.title')"
                :value="mode"
                @update:value="setThemeMode"
              >
                <NRadioButton
                  v-for="option in modeOptions"
                  :key="option.value"
                  :value="option.value"
                >
                  <span class="mode-option" :title="option.label">
                    <AppIcon :name="option.icon" :size="20" />
                    <span class="sr-only">{{ option.label }}</span>
                  </span>
                </NRadioButton>
              </NRadioGroup>
            </section>

            <section class="settings-card" aria-labelledby="settings-palette-title">
              <div class="section-heading">
                <span class="section-icon" aria-hidden="true">
                  <AppIcon name="palette" :size="18" />
                </span>
                <div>
                  <h3 id="settings-palette-title">{{ t('settings.palette.title') }}</h3>
                  <p>{{ t('settings.palette.description') }}</p>
                </div>
              </div>
              <div class="palette-grid" role="group" :aria-label="t('settings.palette.title')">
                <button
                  v-for="preset in themeColorPresets"
                  :key="preset.value"
                  type="button"
                  class="palette-card control-ripple"
                  :aria-label="
                    t('settings.palette.use', {
                      label: t(preset.labelKey),
                    })
                  "
                  :aria-pressed="settings.palette === preset.value"
                  @click="selectPalette(preset.value)"
                >
                  <span class="palette-preview" aria-hidden="true">
                    <span
                      class="palette-main"
                      :style="{
                        backgroundColor: (isDark ? preset.swatches.dark : preset.swatches.light)[0],
                      }"
                    ></span>
                    <span class="palette-minis">
                      <span
                        v-for="color in (isDark
                          ? preset.swatches.dark
                          : preset.swatches.light
                        ).slice(1, 5)"
                        :key="color"
                        :style="{ backgroundColor: color }"
                      ></span>
                    </span>
                  </span>
                  <span class="palette-copy">
                    <strong>{{ t(preset.labelKey) }}</strong>
                    <small>{{ t(preset.descriptionKey) }}</small>
                  </span>
                  <span v-if="settings.palette === preset.value" class="palette-check">
                    <AppIcon name="check" :size="13" />
                  </span>
                </button>
              </div>
            </section>

            <section class="settings-card" aria-labelledby="settings-radius-title">
              <div class="section-heading">
                <span class="section-icon" aria-hidden="true">
                  <AppIcon name="radius" :size="18" />
                </span>
                <div>
                  <h3 id="settings-radius-title">{{ t('settings.radius.title') }}</h3>
                  <p>{{ t('settings.radius.description') }}</p>
                </div>
              </div>
              <div class="radius-preview" aria-hidden="true">
                <span
                  class="radius-sample radius-sample-control"
                  :style="{ borderRadius: `${settings.radius}px` }"
                >
                  {{ t('settings.radius.sampleControl') }}
                </span>
                <span
                  class="radius-sample radius-sample-card"
                  :style="{ borderRadius: `${settings.radius}px` }"
                >
                  {{ t('settings.radius.sampleCard') }}
                </span>
              </div>
              <div class="slider-setting">
                <div class="slider-meta">
                  <span class="setting-label">{{ t('settings.radius.size') }}</span>
                  <output class="value-pill">{{ settings.radius }}px</output>
                </div>
                <NSlider
                  key="radius-slider"
                  v-slider-label="t('settings.radius.size')"
                  :value="settings.radius"
                  :min="RADIUS_RANGE.min"
                  :max="RADIUS_RANGE.max"
                  :step="RADIUS_RANGE.step"
                  :tooltip="false"
                  :aria-label="t('settings.radius.size')"
                  @update:value="setRadius"
                />
              </div>
            </section>
          </div>
        </NTabPane>

        <NTabPane
          id="settings-panel-layout"
          key="settings-layout-pane"
          name="layout"
          :tab="t('settings.tabLayout')"
          role="tabpanel"
          aria-labelledby="settings-tab-layout"
          :tab-props="tabPropsFor('layout')"
        >
          <div class="settings-sections">
            <section class="settings-card" aria-labelledby="settings-topbar-title">
              <div class="section-heading">
                <span class="section-icon" aria-hidden="true">
                  <AppIcon name="topbar" :size="18" />
                </span>
                <div>
                  <h3 id="settings-topbar-title">{{ t('settings.topbar.title') }}</h3>
                  <p>{{ t('settings.topbar.description') }}</p>
                </div>
              </div>
              <div class="slider-setting">
                <div class="slider-meta">
                  <span class="setting-label">{{ t('settings.topbar.height') }}</span>
                  <output class="value-pill">{{ settings.topbar.height }}px</output>
                </div>
                <NSlider
                  key="topbar-height-slider"
                  v-slider-label="t('settings.topbar.height')"
                  :value="settings.topbar.height"
                  :min="TOPBAR_HEIGHT_RANGE.min"
                  :max="TOPBAR_HEIGHT_RANGE.max"
                  :step="TOPBAR_HEIGHT_RANGE.step"
                  :tooltip="false"
                  :aria-label="t('settings.topbar.height')"
                  @update:value="setTopbarHeight"
                />
              </div>
              <div class="setting-row">
                <span class="setting-label">{{ t('settings.topbar.visible') }}</span>
                <NSwitch
                  :value="settings.topbar.visible"
                  :aria-label="t('settings.topbar.visible')"
                  @update:value="setTopbarVisible"
                />
              </div>
            </section>

            <section class="settings-card" aria-labelledby="settings-breadcrumb-title">
              <div class="section-heading">
                <span class="section-icon" aria-hidden="true">
                  <AppIcon name="breadcrumb" :size="18" />
                </span>
                <div>
                  <h3 id="settings-breadcrumb-title">{{ t('settings.breadcrumb.title') }}</h3>
                  <p>{{ t('settings.breadcrumb.description') }}</p>
                </div>
              </div>
              <div class="setting-row">
                <span class="setting-label">{{ t('settings.breadcrumb.visible') }}</span>
                <NSwitch
                  :value="settings.breadcrumb.visible"
                  :aria-label="t('settings.breadcrumb.visible')"
                  @update:value="setBreadcrumbVisible"
                />
              </div>
              <div class="setting-row">
                <span class="setting-label">{{ t('settings.breadcrumb.showIcon') }}</span>
                <NSwitch
                  :value="settings.breadcrumb.showIcon"
                  :aria-label="t('settings.breadcrumb.showIcon')"
                  @update:value="setBreadcrumbIcon"
                />
              </div>
            </section>

            <section class="settings-card" aria-labelledby="settings-sidebar-title">
              <div class="section-heading">
                <span class="section-icon" aria-hidden="true">
                  <AppIcon name="sidebar" :size="18" />
                </span>
                <div>
                  <h3 id="settings-sidebar-title">{{ t('settings.sidebar.title') }}</h3>
                  <p>{{ t('settings.sidebar.description') }}</p>
                </div>
              </div>
              <div class="slider-setting">
                <div class="slider-meta">
                  <span class="setting-label">{{ t('settings.sidebar.width') }}</span>
                  <output class="value-pill">{{ settings.sidebar.width }}px</output>
                </div>
                <NSlider
                  key="sidebar-width-slider"
                  v-slider-label="t('settings.sidebar.width')"
                  :value="settings.sidebar.width"
                  :min="SIDEBAR_WIDTH_RANGE.min"
                  :max="SIDEBAR_WIDTH_RANGE.max"
                  :step="SIDEBAR_WIDTH_RANGE.step"
                  :tooltip="false"
                  :aria-label="t('settings.sidebar.width')"
                  @update:value="setSidebarWidth"
                />
              </div>
              <div class="slider-setting">
                <div class="slider-meta">
                  <span class="setting-label">{{ t('settings.sidebar.collapsedWidth') }}</span>
                  <output class="value-pill">{{ settings.sidebar.collapsedWidth }}px</output>
                </div>
                <NSlider
                  key="sidebar-collapsed-width-slider"
                  v-slider-label="t('settings.sidebar.collapsedWidth')"
                  :value="settings.sidebar.collapsedWidth"
                  :min="SIDEBAR_COLLAPSED_WIDTH_RANGE.min"
                  :max="SIDEBAR_COLLAPSED_WIDTH_RANGE.max"
                  :step="SIDEBAR_COLLAPSED_WIDTH_RANGE.step"
                  :tooltip="false"
                  :aria-label="t('settings.sidebar.collapsedWidth')"
                  @update:value="setSidebarCollapsedWidth"
                />
              </div>
              <div class="setting-row">
                <span class="setting-label">{{ t('settings.sidebar.showCollapsedLabel') }}</span>
                <NSwitch
                  :value="settings.sidebar.showCollapsedLabel"
                  :aria-label="t('settings.sidebar.showCollapsedLabel')"
                  @update:value="setCollapsedLabel"
                />
              </div>
            </section>

            <section class="settings-card" aria-labelledby="settings-footer-title">
              <div class="section-heading">
                <span class="section-icon" aria-hidden="true">
                  <AppIcon name="footer" :size="18" />
                </span>
                <div>
                  <h3 id="settings-footer-title">{{ t('settings.footer.title') }}</h3>
                  <p>{{ t('settings.footer.description') }}</p>
                </div>
              </div>
              <div class="setting-row">
                <span class="setting-label">{{ t('settings.footer.visible') }}</span>
                <NSwitch
                  :value="settings.footer.visible"
                  :aria-label="t('settings.footer.visible')"
                  @update:value="setFooterVisible"
                />
              </div>
              <div class="setting-row">
                <span class="setting-label">{{ t('settings.footer.fixed') }}</span>
                <NSwitch
                  :value="settings.footer.fixed"
                  :disabled="!settings.footer.visible"
                  :aria-label="t('settings.footer.fixed')"
                  @update:value="setFooterFixed"
                />
              </div>
              <div class="slider-setting">
                <div class="slider-meta">
                  <span class="setting-label">{{ t('settings.footer.height') }}</span>
                  <output class="value-pill">{{ settings.footer.height }}px</output>
                </div>
                <NSlider
                  key="footer-height-slider"
                  v-slider-label="t('settings.footer.height')"
                  :value="settings.footer.height"
                  :min="FOOTER_HEIGHT_RANGE.min"
                  :max="FOOTER_HEIGHT_RANGE.max"
                  :step="FOOTER_HEIGHT_RANGE.step"
                  :tooltip="false"
                  :aria-label="t('settings.footer.height')"
                  @update:value="setFooterHeight"
                />
              </div>
              <div class="text-setting">
                <span class="setting-label">{{ t('settings.footer.copyright') }}</span>
                <NInput
                  :value="settings.footer.copyright"
                  :maxlength="COPYRIGHT_MAX_LENGTH"
                  :placeholder="t('settings.footer.copyrightPlaceholder')"
                  :input-props="{
                    'aria-label': t('settings.footer.copyright'),
                    autocomplete: 'off',
                    maxlength: COPYRIGHT_MAX_LENGTH,
                  }"
                  @update:value="setCopyright"
                />
              </div>
            </section>

            <section class="settings-card" aria-labelledby="settings-animation-title">
              <div class="section-heading">
                <span class="section-icon" aria-hidden="true">
                  <AppIcon name="animation" :size="18" />
                </span>
                <div>
                  <h3 id="settings-animation-title">{{ t('settings.animation.title') }}</h3>
                  <p>{{ t('settings.animation.description') }}</p>
                </div>
              </div>
              <div class="text-setting">
                <span class="setting-label">{{ t('settings.animation.type') }}</span>
                <NSelect
                  v-select-a11y="{ label: t('settings.animation.type'), expanded: animationOpen }"
                  :value="settings.animation"
                  :options="animationOptions"
                  :show="animationOpen"
                  :input-props="{ 'aria-label': t('settings.animation.type') }"
                  @update:value="setAnimation"
                  @update:show="setAnimationOpen"
                />
              </div>
            </section>
          </div>
        </NTabPane>
      </NTabs>
    </NDrawerContent>
  </NDrawer>
</template>

<style scoped>
.settings-drawer :deep(.n-drawer-header) {
  padding: 20px 24px 14px;
  border-bottom: 1px solid var(--color-divider);
}
.settings-drawer-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  width: 100%;
}
.settings-close-button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  padding: 0;
  flex: 0 0 auto;
  border: 0;
  border-radius: var(--radius-control, 8px);
  background: transparent;
  color: var(--color-text);
  transition: color 150ms;
}
.settings-close-button:hover {
  color: var(--color-primary);
}
.settings-title {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}
.settings-title-icon {
  display: grid;
  place-items: center;
  width: 38px;
  height: 38px;
  flex: 0 0 auto;
  border-radius: var(--radius-control, 8px);
  background: color-mix(in srgb, var(--color-primary) 11%, var(--color-surface));
  color: var(--color-primary);
}
.settings-eyebrow {
  display: block;
  color: var(--color-text-muted);
  font-size: 10px;
  font-weight: 650;
  line-height: 1.2;
  letter-spacing: 0.14em;
}
.settings-title strong {
  display: block;
  margin-top: 2px;
  color: var(--color-text);
  font-size: 20px;
  line-height: 1.25;
}
.settings-tabs :deep(.n-tabs-nav) {
  position: sticky;
  top: 0;
  z-index: 2;
  padding: 0 24px;
  background: var(--color-surface);
}
.settings-tabs :deep(.n-tabs-tab) {
  padding: 12px 8px 14px;
  font-size: 15px;
  font-weight: 600;
}
.settings-tabs :deep(.n-tabs-pane-wrapper) {
  padding-top: 0;
  transition-duration: var(--settings-tab-enter-duration);
  transition-timing-function: var(--settings-tab-enter-ease);
}
.settings-tabs :deep(.n-tab-pane.next-transition-enter-active),
.settings-tabs :deep(.n-tab-pane.prev-transition-enter-active) {
  transition-duration: var(--settings-tab-enter-duration);
  transition-timing-function: var(--settings-tab-enter-ease);
}
.settings-tabs :deep(.n-tab-pane.next-transition-leave-active),
.settings-tabs :deep(.n-tab-pane.prev-transition-leave-active) {
  transition-duration: var(--settings-tab-exit-duration);
  transition-timing-function: var(--settings-tab-exit-ease);
}
.settings-tabs.settings-animation-slide :deep(.n-tab-pane.next-transition-enter-from),
.settings-tabs.settings-animation-slide :deep(.n-tab-pane.prev-transition-enter-from) {
  opacity: 0;
  transform: translateY(var(--settings-tab-slide-offset));
}
.settings-tabs.settings-animation-slide :deep(.n-tab-pane.next-transition-leave-to),
.settings-tabs.settings-animation-slide :deep(.n-tab-pane.prev-transition-leave-to) {
  opacity: 0;
  transform: translateY(var(--settings-tab-slide-exit));
}
.settings-tabs.settings-animation-fade :deep(.n-tab-pane.next-transition-enter-from),
.settings-tabs.settings-animation-fade :deep(.n-tab-pane.prev-transition-enter-from),
.settings-tabs.settings-animation-fade :deep(.n-tab-pane.next-transition-leave-to),
.settings-tabs.settings-animation-fade :deep(.n-tab-pane.prev-transition-leave-to) {
  opacity: 0;
  transform: none;
}
.settings-tabs.settings-animation-zoom :deep(.n-tab-pane.next-transition-enter-from),
.settings-tabs.settings-animation-zoom :deep(.n-tab-pane.prev-transition-enter-from) {
  opacity: 0;
  transform: scale(var(--settings-tab-zoom));
}
.settings-tabs.settings-animation-zoom :deep(.n-tab-pane.next-transition-leave-to),
.settings-tabs.settings-animation-zoom :deep(.n-tab-pane.prev-transition-leave-to) {
  opacity: 0;
  transform: scale(var(--settings-tab-zoom-exit));
}
.settings-drawer :deep(.n-drawer-body-content-wrapper) {
  padding: 0 24px 24px;
}
.settings-sections {
  display: grid;
  gap: 14px;
  padding-top: 18px;
  padding-bottom: 4px;
}
.settings-card {
  padding: 18px;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-card, 8px);
  background: color-mix(in srgb, var(--color-primary) 3%, var(--color-surface));
}
.section-heading {
  display: flex;
  align-items: center;
  gap: 11px;
  margin-bottom: 16px;
}
.section-icon {
  display: grid;
  place-items: center;
  width: 32px;
  height: 32px;
  flex: 0 0 auto;
  border-radius: var(--radius-control, 8px);
  background: color-mix(in srgb, var(--color-primary) 9%, var(--color-surface));
  color: var(--color-primary);
}
.section-heading h3 {
  color: var(--color-text);
  font-size: 15px;
  line-height: 1.35;
}
.section-heading p {
  margin-top: 2px;
  color: var(--color-text-muted);
  font-size: 12px;
  line-height: 1.5;
}
.theme-mode-tabs {
  display: flex;
  width: 100%;
}
.theme-mode-tabs :deep(.n-radio-button) {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex: 1 1 0;
  width: auto;
  min-width: 0;
  padding-inline: 0;
}
.theme-mode-tabs :deep(.n-radio__label) {
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.theme-mode-tabs :deep(.n-radio-group__splitor) {
  flex: 0 0 1px;
}
.mode-option {
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.palette-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}
.palette-card {
  position: relative;
  display: grid;
  grid-template-columns: 56px minmax(0, 1fr);
  align-items: center;
  gap: 10px;
  min-width: 0;
  padding: 9px;
  border: 1px solid var(--color-divider);
  border-radius: var(--radius-control, 8px);
  background: var(--color-surface);
  color: var(--color-text);
  text-align: left;
  transition:
    border-color 150ms,
    background-color 150ms,
    box-shadow 150ms;
}
.palette-card:hover {
  border-color: color-mix(in srgb, var(--color-primary) 56%, var(--color-divider));
}
.palette-card[aria-pressed='true'] {
  border-color: var(--color-primary);
  background: color-mix(in srgb, var(--color-primary) 6%, var(--color-surface));
  box-shadow: inset 0 0 0 1px var(--color-primary);
}
.palette-preview {
  display: grid;
  grid-template-columns: 1.2fr 1fr;
  gap: 2px;
  width: 56px;
  height: 42px;
  padding: 2px;
  overflow: hidden;
  border: 1px solid color-mix(in srgb, var(--color-text-muted) 15%, transparent);
  border-radius: calc(var(--radius-control, 8px) - 2px);
  background: var(--color-surface);
}
.palette-main {
  min-height: 0;
  border-radius: calc(var(--radius-control, 8px) - 4px);
}
.palette-minis {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  grid-template-rows: repeat(2, minmax(0, 1fr));
  gap: 2px;
  min-height: 0;
}
.palette-minis span {
  border-radius: calc(var(--radius-control, 8px) - 5px);
}
.palette-copy {
  display: grid;
  gap: 2px;
  min-width: 0;
}
.palette-copy strong {
  overflow: hidden;
  font-size: 13px;
  font-weight: 650;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.palette-copy small {
  overflow: hidden;
  color: var(--color-text-muted);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.palette-check {
  position: absolute;
  top: 6px;
  right: 6px;
  display: grid;
  place-items: center;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: var(--color-primary);
  color: var(--color-on-primary);
}
.radius-preview {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 18px;
}
.radius-sample {
  display: grid;
  place-items: center;
  border: 1px solid color-mix(in srgb, var(--color-primary) 38%, var(--color-divider));
  background: color-mix(in srgb, var(--color-primary) 7%, var(--color-surface));
  color: var(--color-text);
  font-size: 12px;
  transition: border-radius 150ms;
}
.radius-sample-control {
  width: 96px;
  height: 40px;
}
.radius-sample-card {
  flex: 1;
  height: 56px;
}
.slider-setting + .slider-setting,
.slider-setting + .setting-row,
.setting-row + .slider-setting,
.setting-row + .setting-row,
.slider-setting + .text-setting,
.setting-row + .text-setting {
  margin-top: 14px;
  padding-top: 14px;
  border-top: 1px solid color-mix(in srgb, var(--color-divider) 74%, transparent);
}
.slider-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 8px;
}
.setting-label {
  color: var(--color-text);
  font-size: 14px;
  line-height: 1.5;
}
.value-pill {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 50px;
  padding: 2px 8px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--color-primary) 9%, var(--color-surface));
  color: var(--color-primary);
  font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
  font-size: 12px;
  line-height: 1.5;
}
.setting-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  min-height: 30px;
}
.text-setting {
  display: grid;
  gap: 8px;
}
@media (max-width: 420px) {
  .settings-drawer :deep(.n-drawer-header) {
    padding-inline: 16px;
  }
  .settings-tabs :deep(.n-tabs-nav) {
    padding-inline: 16px;
  }
  .settings-drawer :deep(.n-drawer-body-content-wrapper) {
    padding-inline: 16px;
  }
  .settings-card {
    padding: 14px;
  }
  .palette-grid {
    grid-template-columns: 1fr;
  }
}
@media (pointer: coarse) {
  .settings-close-button {
    width: 44px;
    height: 44px;
  }
}
</style>
