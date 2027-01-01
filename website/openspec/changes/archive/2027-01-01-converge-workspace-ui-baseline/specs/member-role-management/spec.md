# Spec Delta

## ADDED Requirements

### Requirement: Operation completion notifications

成员角色分配与取消分配成功后 MUST 通过 Naive UI Message 提示结果，成功结果 MUST NOT 写入编辑成员弹窗内联文字。加载中、空状态、角色加载与写入失败、不可分配说明及取消确认 SHALL 保留在弹窗内以维持上下文；写入成功后所属角色列表刷新失败 SHALL 继续显示对应错误与重试入口。

#### Scenario: Assign and unassign success use Message

- **WHEN** 用户为成员分配角色或取消分配角色成功
- **THEN** 弹窗通过 Naive UI Message 显示对应中文成功提示，并从所属角色与可选角色列表同步移除或加入该角色

#### Scenario: Failures keep context

- **WHEN** 所属角色或可选角色加载失败、分配或取消失败，或等待取消分配确认
- **THEN** 错误或确认信息保留在弹窗内，不显示成功通知

## MODIFIED Requirements

### Requirement: Member role accessibility and theming

编辑成员弹窗 MUST 使用语义化标题与区域、可访问名称、可见焦点与关联状态说明；成员信息 MUST 以定义列表展示；键盘 MUST 可打开弹窗、操作角色选择与确认并以 Escape 关闭，关闭后恢复触发入口焦点。成员状态、角色状态与操作结果 MUST 保留文字，不仅依赖颜色；弹窗 MUST 适配 375 至 1920 CSS px 视口、浅深主题与减少动态效果，窄屏与长角色列表不得导致整页横向溢出。

#### Scenario: Keyboard dialog flow

- **WHEN** 用户聚焦成员行“编辑”入口并通过键盘打开弹窗，再按 Escape 关闭
- **THEN** 弹窗打开后不自动聚焦内部控件并保持在可操作区域，关闭后焦点返回对应“编辑”入口

#### Scenario: Responsive and theme matrix

- **WHEN** 用户在浅色／深色主题、减少动态效果及 375 至 1920 CSS px 视口与横屏尺寸下查看编辑成员弹窗
- **THEN** 弹窗宽度不超出视口、角色区域可滚动、状态与操作可读可用且整页无横向溢出
