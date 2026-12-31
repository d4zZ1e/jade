# Spec Delta

## ADDED Requirements

### Requirement: Workspace information density

工作台 SHALL 使用更小的统一字号、控件和间距以适应管理任务：正文与表格 13px、辅助文字 12px、桌面常规控件 32px、行内操作不小于 24px。粗指针设备 MUST 保留至少 44px 的操作目标；登录页 MUST 保持原有字号、布局与控件高度，浅深主题的可读性和焦点不得因密度变化而丢失。

#### Scenario: Desktop workspace

- **WHEN** 用户在桌面查看和操作租户表格
- **THEN** 卡片、工具栏和表格呈现紧凑字号与间距，仍可清晰识别状态和操作

#### Scenario: Touch and login

- **WHEN** 用户使用触屏，或从工作台进入登录页
- **THEN** 触屏操作具有足够点击区域，登录页沿用原有独立蓝白卡片和输入样式
