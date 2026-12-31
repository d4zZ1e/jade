<script setup lang="ts">
import AppIcon from '@/components/AppIcon.vue'
import LoginForm from '@/components/login/LoginForm.vue'
import { useRoute, useRouter } from 'vue-router'
import { appTitle } from '@/config/env'
import { resolveLoginRedirect, resolveWorkspaceDestination } from '@/router/auth'
import { WORKSPACE_SELECTION_PATH } from '@/router/navigation'
import { useAuthStore } from '@/stores/auth'

const router = useRouter()
const route = useRoute()
const auth = useAuthStore()
const enterWorkspace = () => {
  const current = auth.currentWorkspace
  if (current) {
    void router.replace(resolveWorkspaceDestination(route.query.redirect, current, router))
    return
  }
  void router.replace({
    path: WORKSPACE_SELECTION_PATH,
    query: { redirect: resolveLoginRedirect(route.query.redirect, router) },
  })
}
</script>

<template>
  <div class="login-page">
    <a class="login-skip" href="#main-content">跳转到主内容</a>
    <main id="main-content" class="login-main" tabindex="-1">
      <div class="login-card">
        <section class="login-intro" aria-labelledby="intro-title">
          <div class="login-brand">
            <span class="login-brand-mark"><AppIcon name="jade" :size="26" /></span>
            <div>
              <strong>{{ appTitle }}</strong>
              <span>YOUR CONNECTED WORKSPACE</span>
            </div>
          </div>
          <div class="intro-copy">
            <p class="intro-eyebrow">
              <span></span>
              每一个新的开始
            </p>
            <h2 id="intro-title">
              从这里开始，
              <br />
              <span>连接更多可能。</span>
            </h2>
            <p class="intro-description">
              让想法有处安放，让工作有序展开。
              <br />
              进入你的空间，继续下一步。
            </p>
          </div>
          <div class="login-illustration" aria-hidden="true">
            <svg viewBox="0 0 400 250" fill="none" focusable="false">
              <path class="illustration-link" d="M57 78h72m142 94h65M201 43v32m0 114v32" />
              <circle class="illustration-orbit" cx="200" cy="130" r="96" />
              <circle class="illustration-orbit" cx="200" cy="130" r="67" />
              <rect
                class="illustration-back"
                x="103"
                y="47"
                width="196"
                height="162"
                rx="20"
                transform="rotate(-10 201 128)"
              />
              <rect class="illustration-panel" x="113" y="44" width="178" height="162" rx="16" />
              <path class="illustration-divider" d="M113 78h178" />
              <circle class="illustration-dot" cx="132" cy="62" r="3" />
              <circle class="illustration-dot" cx="143" cy="62" r="3" />
              <circle class="illustration-dot" cx="154" cy="62" r="3" />
              <rect class="illustration-tile" x="177" y="102" width="48" height="48" rx="13" />
              <path class="illustration-gem" d="M187 114h28l-14 26-14-26Zm0 0 14 10 14-10" />
              <rect class="illustration-line" x="164" y="165" width="76" height="5" rx="2.5" />
              <rect class="illustration-line faint" x="177" y="179" width="50" height="4" rx="2" />
              <rect class="illustration-panel" x="41" y="63" width="46" height="46" rx="12" />
              <path class="illustration-symbol" d="M54 86h20m-10-10v20" />
              <rect class="illustration-panel" x="311" y="147" width="46" height="46" rx="12" />
              <path class="illustration-symbol" d="m324 170 7 7 13-14" />
              <circle class="illustration-dot" cx="319" cy="69" r="4" />
              <circle class="illustration-dot" cx="79" cy="184" r="3" />
              <path class="illustration-spark" d="M332 101h10m-5-5v10M102 28h8m-4-4v8" />
            </svg>
          </div>
          <div class="intro-footer">
            <span class="intro-rule"></span>
            简单连接，从容开始。
          </div>
        </section>
        <section class="login-form-panel" aria-labelledby="login-title">
          <div class="login-form-content">
            <header class="login-heading">
              <p class="login-eyebrow">WELCOME BACK</p>
              <h1 id="login-title">欢迎回来</h1>
              <p>登录你的统一账号，继续今天的工作。</p>
            </header>
            <LoginForm @authenticated="enterWorkspace" />
          </div>
        </section>
      </div>
      <p class="login-page-caption">
        JADE WORKSPACE
        <span aria-hidden="true">/</span>
        为下一步，留出空间。
      </p>
    </main>
  </div>
</template>

<style scoped>
.login-page {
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
.login-main {
  min-height: 100dvh;
  padding: 64px 32px;
  display: grid;
  place-content: center;
  justify-items: center;
  gap: 28px;
  outline-offset: -4px;
}
.login-card {
  width: min(1040px, calc(100vw - 64px));
  min-height: 620px;
  display: grid;
  grid-template-columns: minmax(0, 0.48fr) minmax(0, 0.52fr);
  border-radius: 24px;
  background: var(--color-surface);
  box-shadow:
    0 2px 4px color-mix(in srgb, var(--color-primary) 5%, transparent),
    0 18px 48px -18px color-mix(in srgb, var(--color-primary) 24%, transparent);
  transition: box-shadow 360ms cubic-bezier(0.22, 1, 0.36, 1);
}
.login-card:focus-within {
  box-shadow:
    0 2px 4px color-mix(in srgb, var(--color-primary) 5%, transparent),
    0 24px 58px -20px color-mix(in srgb, var(--color-primary) 28%, transparent);
}
.login-intro {
  min-width: 0;
  display: flex;
  flex-direction: column;
  padding: 44px 40px 32px;
  background: var(--color-intro-surface);
  border-radius: 24px 0 0 24px;
  overflow: hidden;
}
.login-brand {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
}
.login-brand-mark {
  width: 44px;
  height: 44px;
  flex: 0 0 auto;
  display: grid;
  place-items: center;
  border-radius: 12px;
  background: var(--color-primary);
  color: var(--color-on-primary);
}
.login-brand strong {
  display: block;
  font-size: 18px;
  font-weight: 650;
  overflow-wrap: anywhere;
}
.login-brand span:not(.login-brand-mark) {
  display: block;
  font-size: 10px;
  color: var(--color-text-muted);
  letter-spacing: 0.12em;
  margin-top: 3px;
}
.intro-copy {
  margin-top: 56px;
}
.intro-eyebrow {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  font-weight: 500;
  color: var(--color-text-muted);
  margin-bottom: 16px;
}
.intro-eyebrow > span {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--color-primary);
}
.intro-copy h2 {
  font-size: 34px;
  line-height: 1.5;
  letter-spacing: -0.03em;
  font-weight: 650;
}
.intro-copy h2 > span {
  color: var(--color-primary);
}
.intro-description {
  margin-top: 16px;
  color: var(--color-text-muted);
  font-size: 14px;
  line-height: 1.9;
}
.login-illustration {
  margin: 12px -20px 4px;
}
.login-illustration svg {
  width: 100%;
  display: block;
}
.illustration-orbit {
  stroke: var(--color-divider);
  stroke-dasharray: 3 7;
}
.illustration-link,
.illustration-spark {
  stroke: var(--color-primary);
  stroke-opacity: 0.35;
  stroke-width: 1.5;
  stroke-linecap: round;
}
.illustration-back {
  fill: var(--color-illustration-accent);
  stroke: var(--color-divider);
}
.illustration-panel {
  fill: var(--color-illustration-surface);
  stroke: var(--color-divider);
}
.illustration-divider {
  stroke: var(--color-divider);
}
.illustration-dot,
.illustration-line {
  fill: var(--color-primary);
  opacity: 0.25;
}
.illustration-tile {
  fill: var(--color-primary);
}
.illustration-gem {
  stroke: var(--color-on-primary);
  stroke-width: 1.5;
  stroke-linejoin: round;
}
.illustration-symbol {
  stroke: var(--color-primary);
  stroke-width: 2;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.faint {
  opacity: 0.12;
}
.intro-footer {
  margin-top: auto;
  display: flex;
  align-items: center;
  gap: 12px;
  font-size: 12px;
  color: var(--color-text-muted);
}
.intro-rule {
  width: 24px;
  height: 1px;
  background: var(--color-primary);
}
.login-form-panel {
  min-width: 0;
  display: flex;
  align-items: center;
  padding: 48px;
}
.login-form-content {
  width: 100%;
  max-width: 380px;
  margin-inline: auto;
}
.login-heading {
  margin-bottom: 28px;
}
.login-eyebrow {
  color: var(--color-primary);
  font-size: 11px;
  letter-spacing: 0.18em;
  font-weight: 600;
  margin-bottom: 12px;
}
.login-heading h1 {
  margin-bottom: 12px;
  font-size: 28px;
}
.login-heading > p:last-child {
  font-size: 14px;
  color: var(--color-text-muted);
}
.login-page-caption {
  color: var(--color-text-muted);
  font-size: 11px;
  letter-spacing: 0.04em;
  text-align: center;
}
.login-page-caption > span {
  padding: 0 12px;
  color: var(--color-control-border);
}
.login-skip {
  position: fixed;
  top: 8px;
  left: 8px;
  z-index: 100;
  transform: translateY(-180%);
  padding: 12px 16px;
  border-radius: var(--radius-control, 8px);
  background: var(--color-primary);
  color: var(--color-on-primary);
}
.login-skip:focus {
  transform: none;
}
@media (min-width: 768px) and (max-width: 1023px) {
  .login-main {
    padding: 48px 24px;
  }
  .login-card {
    width: calc(100vw - 48px);
  }
  .login-intro,
  .login-form-panel {
    padding-inline: 32px;
  }
  .intro-copy h2 {
    font-size: 28px;
  }
}
@media (max-width: 767px) {
  .login-main {
    padding: 24px 16px;
    gap: 24px;
  }
  .login-card {
    width: calc(100vw - 32px);
    min-height: 0;
    grid-template-columns: minmax(0, 1fr);
  }
  .login-intro {
    padding: 28px 24px;
    border-radius: 24px 24px 0 0;
  }
  .intro-copy {
    margin-top: 28px;
  }
  .intro-copy h2 {
    font-size: 28px;
  }
  .intro-eyebrow,
  .intro-footer,
  .login-illustration {
    display: none;
  }
  .intro-description {
    margin-top: 12px;
  }
  .login-form-panel {
    padding: 32px 24px;
  }
}
@media (prefers-reduced-motion: reduce) {
  .login-card {
    transform: none !important;
    transition: none;
  }
}
</style>
