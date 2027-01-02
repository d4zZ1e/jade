# Spec Delta

## RENAMED Requirements

- FROM: `### Requirement: Chinese global component feedback`
- TO: `### Requirement: Localized global component feedback`

## MODIFIED Requirements

### Requirement: Localized global component feedback

应用 SHALL 使用当前语言的组件内置文案、日期本地化与操作反馈，默认显示简体中文并在切换语言后立即更新；反馈 MUST 继承当前主题。消息和对话框演示入口 MUST 移除。

#### Scenario: Form completion feedback

- **WHEN** 用户在租户管理执行创建、编辑或启停
- **THEN** 显示当前语言对应的反馈，样式遵循当前浅色或深色主题
