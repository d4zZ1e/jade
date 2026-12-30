# component-examples Specification

## Purpose

提供可直接操作并作为后续开发参考的组件示例，使开发者能够验证共享状态、表单校验和异步数据反馈之间的完整行为，同时无需连接真实后端即可复现常见成功与异常路径。

## Requirements

### Requirement: Shared state demonstration

应用 SHALL 在首页和组件示例页显示同一个共享计数，提供增加和重置操作。计数 MUST 在路由切换时保留，刷新页面后恢复为零；主题偏好不受计数重置影响。

#### Scenario: State survives page navigation

- **WHEN** 用户在组件示例页增加两次计数后返回首页
- **THEN** 首页显示计数为 2，返回组件示例页仍为 2

#### Scenario: Reset and reload

- **GIVEN** 计数大于零且用户选择了深色主题
- **WHEN** 用户重置计数或刷新页面
- **THEN** 计数变为零；本地存储可用时，主题偏好保持深色

### Requirement: Labeled form validation

示例表单 SHALL 提供名称和邮箱两个必填字段，具有可见标签及必填提示。输入框、按钮与选择控件 MUST 遵循全局控件外框波纹基线：错误输入框使用错误语义色边框与波纹；数据示例的分段单选 MUST 保留静态外框线与分隔线，聚焦时不追加焦点外圈或状态边框，仅叠加波纹。去除首尾空白后名称长度 MUST 为 2–40 个字符，邮箱 MUST 满足有效邮箱格式；字段在失焦和提交时校验，错误说明原因与修复方式。

#### Scenario: Invalid form submission

- **WHEN** 用户在名称和邮箱都为空时提交
- **THEN** 不执行提交，两个字段均显示具体错误，焦点移至带字段跳转链接的错误摘要

#### Scenario: Single invalid field

- **GIVEN** 名称为合法值，邮箱格式无效
- **WHEN** 用户提交表单
- **THEN** 邮箱旁显示关联的文字错误，焦点移至邮箱字段，已填内容保留

#### Scenario: Blur validation

- **WHEN** 用户输入非法名称或邮箱并移出字段
- **THEN** 该字段显示错误，但不抢走当前焦点，不在每次输入时反复播报

### Requirement: Asynchronous form feedback

合法表单 SHALL 执行本地模拟异步提交。提交期间 MUST 显示进行中状态并阻止重复提交；成功后提供中文结果反馈并保留输入，用户可显式重置表单。

#### Scenario: Submit once while pending

- **GIVEN** 用户输入合法名称和邮箱
- **WHEN** 用户提交并在处理期间再次尝试提交
- **THEN** 只执行一次处理，完成后恢复按钮可用状态并播报成功结果，不移动用户焦点

### Requirement: Reproducible data states

数据表示例 SHALL 提供有标签的演示场景选择器，使用户可重复触发“正常”“空数据”“加载失败”。每次请求 MUST 先显示加载反馈；失败展示说明和重试入口，空结果展示可理解的空状态。

#### Scenario: Successful data loading

- **WHEN** 用户选择“正常”场景并加载
- **THEN** 先显示加载状态，再显示带名称、状态和更新时间的本地示例记录

#### Scenario: Empty data result

- **WHEN** 用户选择“空数据”场景并加载
- **THEN** 加载完成后显示“暂无示例数据”及切换演示场景的指引

#### Scenario: Retry after failure

- **WHEN** 用户选择“加载失败”场景并加载，然后激活“重试”
- **THEN** 先显示错误说明，重试时再次显示加载状态，并使用正常模拟响应恢复为数据列表

### Requirement: Consistent asynchronous results

用户切换场景或离开示例页面后，旧异步操作 MUST 不覆盖新场景的数据，也不得在其他页面显示已过期的完成反馈。

#### Scenario: Rapid scenario switch

- **GIVEN** 正常场景的请求尚未完成
- **WHEN** 用户切换到空数据场景
- **THEN** 最终仅显示空数据场景结果，较早请求返回时不覆盖当前状态

#### Scenario: Leave while submitting

- **GIVEN** 表单模拟提交尚未完成
- **WHEN** 用户离开组件示例页
- **THEN** 后续完成结果不在其他页面弹出，重新进入页面时不处于永久提交状态

### Requirement: Accessible feedback and table semantics

表单错误 MUST 与对应字段关联，消息 MUST 可被辅助技术感知且不抢夺焦点。表格 MUST 具有可识别列标题，记录状态 MUST 使用文字而非仅用颜色区分。

#### Scenario: Read status without color perception

- **WHEN** 用户使用屏幕阅读器或无法分辨状态颜色
- **THEN** 仍可从列标题与状态文字理解每条示例记录及表单反馈
