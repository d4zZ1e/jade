<script setup lang="ts">
import { computed, watchEffect } from 'vue'
import {
  NConfigProvider,
  NDialogProvider,
  NGlobalStyle,
  NMessageProvider,
  darkTheme,
  dateZhCN,
  zhCN,
} from 'naive-ui'
import { LazyMotion, MotionConfig, domAnimation } from 'motion-v'
import { applyDocumentTheme, getThemeOverrides } from '@/theme/tokens'
import type { ThemeVariant } from '@/theme/tokens'

const props = withDefaults(defineProps<{ dark?: boolean; variant?: ThemeVariant }>(), {
  variant: 'workspace',
})
const theme = computed(() => (props.dark && props.variant !== 'login' ? 'dark' : 'light'))
const overrides = computed(() => getThemeOverrides(theme.value, props.variant))

watchEffect(() => applyDocumentTheme(theme.value, props.variant))
</script>

<template>
  <NConfigProvider
    :theme="theme === 'dark' ? darkTheme : null"
    :theme-overrides="overrides"
    :locale="zhCN"
    :date-locale="dateZhCN"
  >
    <MotionConfig reduced-motion="user">
      <LazyMotion :features="domAnimation" strict>
        <NGlobalStyle />
        <NMessageProvider>
          <NDialogProvider>
            <slot />
          </NDialogProvider>
        </NMessageProvider>
      </LazyMotion>
    </MotionConfig>
  </NConfigProvider>
</template>
