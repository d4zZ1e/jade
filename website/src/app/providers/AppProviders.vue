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
import { applyDocumentTheme, getThemeOverrides } from '@/theme/tokens'

const props = defineProps<{ dark?: boolean }>()
const theme = computed(() => (props.dark ? 'dark' : 'light'))
const overrides = computed(() => getThemeOverrides(theme.value))

watchEffect(() => applyDocumentTheme(theme.value))
</script>

<template>
  <NConfigProvider
    :theme="dark ? darkTheme : null"
    :theme-overrides="overrides"
    :locale="zhCN"
    :date-locale="dateZhCN"
  >
    <NGlobalStyle />
    <NMessageProvider>
      <NDialogProvider>
        <slot />
      </NDialogProvider>
    </NMessageProvider>
  </NConfigProvider>
</template>
