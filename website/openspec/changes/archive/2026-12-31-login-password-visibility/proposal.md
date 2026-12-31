# Proposal

## Why

登录页当前只支持默认遮挡密码，用户在包含租户标识或长密码的演示场景中无法即时核对输入。为密码输入框补充显隐切换，可以在保持凭据只存在于组件内存的前提下提升输入准确性与可达性。

## What Changes

- 在密码输入框右侧增加仅图标的后缀切换按钮，默认遮挡密码；点击或键盘激活后可在明文与遮挡之间切换。
- 切换保留已输入的原始密码、不触发表单校验或提交，并提供随状态更新的中文可访问名称、关联输入与按压状态语义。
- 登录校验及异步处理期间，切换按钮与输入框、登录按钮同步禁用；处理完成或失败后恢复。
- 新增 `eye`／`eyeOff` 图标映射，并补充组件单测与桌面／移动端端到端断言以及相关登录文档。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `login-experience`: 扩展租户账号表单的密码字段要求，增加显示／隐藏控制、输入保持、防误提交、忙碌禁用与可访问名称要求。

## Impact

- `src/components/login/LoginForm.vue`：密码输入类型、显隐状态、后缀图标按钮及样式。
- `src/components/AppIcon.vue`：注册 Tabler `Eye`、`EyeOff` 图标。
- `tests/unit/login-form.test.ts`、`tests/e2e/login.spec.ts`：覆盖显隐切换、值保留、焦点、禁用和防误提交。
- `design-system/jade-scaffold/pages/login.md`、`README.md`、`docs/login-verification.md` 与登录能力规格：同步页面行为和有依据的验收记录。
- 仅修改 `website`，不新增依赖、认证能力、凭据持久化或父仓库其他应用改动。
