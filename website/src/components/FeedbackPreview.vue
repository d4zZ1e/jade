<script setup lang="ts">
import { ref } from 'vue'
import { NButton, useDialog, useMessage } from 'naive-ui'

const message = useMessage()
const dialog = useDialog()
const announcement = ref('')
const showMessage = () => {
  announcement.value = '全局消息已就绪'
  message.success(announcement.value, { duration: 3500 })
}
const showDialog = () =>
  dialog.info({
    title: '全局反馈',
    content: '消息与对话框会跟随当前主题，供所有页面复用。',
    positiveText: '知道了',
  })
</script>

<template>
  <div class="button-row">
    <NButton @click="showMessage">测试消息</NButton>
    <NButton @click="showDialog">测试对话框</NButton>
  </div>
  <p class="sr-only" role="status">{{ announcement }}</p>
</template>
