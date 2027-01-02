<script setup lang="ts">
import { computed, watchEffect } from 'vue'
import { useMediaQuery } from '@vueuse/core'
import {
  NConfigProvider,
  NGlobalStyle,
  NMessageProvider,
  darkTheme,
  dateEnUS,
  dateZhCN,
  enUS,
  zhCN,
} from 'naive-ui'
import { LazyMotion, MotionConfig, domAnimation } from 'motion-v'
import { applyDocumentTheme, getThemeOverrides } from '@/theme/tokens'
import type { ThemePalette, ThemeVariant } from '@/theme/tokens'
import { currentLocale } from '@/i18n'

const props = withDefaults(
  defineProps<{
    dark?: boolean
    variant?: ThemeVariant
    palette?: ThemePalette
    radius?: number
  }>(),
  {
    variant: 'workspace',
    palette: 'jade',
    radius: 8,
  },
)
const theme = computed(() => (props.dark ? 'dark' : 'light'))
const naiveLocale = computed(() => (currentLocale.value === 'en-US' ? enUS : zhCN))
const naiveDateLocale = computed(() => (currentLocale.value === 'en-US' ? dateEnUS : dateZhCN))
const coarsePointer = useMediaQuery('(pointer: coarse)')
const overrides = computed(() =>
  getThemeOverrides(theme.value, props.variant, props.palette, props.radius, coarsePointer.value),
)

watchEffect(() => applyDocumentTheme(theme.value, props.variant, props.palette, props.radius))
</script>

<template>
  <NConfigProvider
    :theme="theme === 'dark' ? darkTheme : null"
    :theme-overrides="overrides"
    :locale="naiveLocale"
    :date-locale="naiveDateLocale"
  >
    <NMessageProvider :max="3" placement="top">
      <MotionConfig reduced-motion="user">
        <LazyMotion :features="domAnimation" strict>
          <NGlobalStyle />
          <slot />
        </LazyMotion>
      </MotionConfig>
    </NMessageProvider>
  </NConfigProvider>
</template>
