# Spec Delta

## ADDED Requirements

### Requirement: Authentication and workspace operation notifications

登录、进入工作空间、切换工作空间及退出登录成功后 MUST 通过 Naive UI Message 提示；成功结果 MUST NOT 写入登录表单结果区或选择页容器内联文字。登录忙碌状态、字段校验及登录／进入／切换失败 SHALL 保留在结果区、字段下方或选择页容器中；请求被取消或离开页面后 MUST NOT 弹出迟到成功通知。

#### Scenario: Login and workspace actions use Message

- **WHEN** 用户登录成功、进入工作空间成功、切换工作空间成功或退出登录完成
- **THEN** 应用通过 Naive UI Message 显示对应中文成功提示，并按既有规则跳转与清除密码或会话

#### Scenario: Failures and cancellations keep context

- **WHEN** 登录字段校验失败、登录或切换请求失败，或离开页面导致请求被取消
- **THEN** 错误与忙碌反馈保留在原有结果区或字段下方，不显示成功通知

## MODIFIED Requirements

### Requirement: Centered split login card

登录页与工作空间选择页 SHALL 共用同一双栏卡片外壳，并沿用设置抽屉中的主题模式、主题配色与圆角，与工作台外观保持一致；在空间充足时将卡片水平与垂直居中。桌面卡片 MUST 分左右两栏，左侧为品牌简介与非交互设计点缀，右侧展示登录表单或在登录完成后直接呈现工作空间选择内容；小屏 MUST 按简介、右栏内容顺序堆叠。内容超出视口时 MUST 可自然纵向滚动且无整页横向溢出。

#### Scenario: Desktop split layout

- **WHEN** 用户在 1440 CSS px 宽视口打开登录页
- **THEN** 卡片居中显示，简介位于左侧、表单位于右侧，字段和主操作完整可见

#### Scenario: Small screen and landscape reflow

- **WHEN** 用户在 375 CSS px 宽视口、812×375 横屏或 200% 缩放下查看登录页或工作空间选择页
- **THEN** 简介和右栏内容按可用空间重排，主要操作可通过自然纵向滚动到达，页面不横向溢出

#### Scenario: Workspace selection shares the split card

- **GIVEN** 用户在 1440 CSS px 宽视口完成登录并进入 `/workspaces`
- **THEN** 卡片保持居中与左右两栏，左侧品牌简介保持原位，右侧原登录表单直接替换为工作空间选择内容且不保留登录输入框

### Requirement: Workspace selection page

存在多个工作空间且尚未选择时，应用 MUST 进入独立于工作台的 `/workspaces` 页面，由用户明确选择进入哪个工作空间；`defaultWorkspaceId` MUST 仅作为默认建议保留，不得跳过用户选择。选择页 MUST 复用登录页双栏卡片外壳并沿用当前主题、配色与圆角，登录完成后左栏品牌简介保持原位，右栏登录表单 MUST 直接替换为选择内容；选择页 SHALL 展示当前用户名称、全部平台与租户工作空间及范围说明，支持进入中状态、重复操作防护、中文失败提示、无工作空间空状态与退出登录。选择成功后 MUST 进入所选工作空间首页，并恢复属于该工作空间范围的安全返回目标。

#### Scenario: Multiple workspaces require explicit choice

- **GIVEN** 用户已登录且响应包含多个工作空间，`defaultWorkspaceId` 也指向其中一项
- **WHEN** 用户访问受保护页面或登录后尚未选择
- **THEN** 应用进入 `/workspaces?redirect=<原目标>`，展示全部工作空间而不自动选中默认项，用户选择前不进入任何工作空间

#### Scenario: Choose platform workspace

- **WHEN** 用户在 `/workspaces` 选择 `PLATFORM` 工作空间
- **THEN** 只更新本地选择并进入平台工作空间首页，不调用 `switch-tenant`；属于平台范围的返回目标被恢复，租户范围目标回退到平台首页

#### Scenario: Choose tenant workspace

- **WHEN** 用户在 `/workspaces` 选择 `TENANT` 工作空间
- **THEN** 调用 `POST /api/v1/auth/switch-tenant` 且请求只含目标字符串 `tenant_id`，成功后原子更新令牌与 Workspace 模型并进入租户工作空间首页；属于租户范围的返回目标被恢复，平台范围目标回退到租户首页

#### Scenario: Workspace selection is rejected

- **WHEN** 切换接口返回 403、其他错误、无效响应或响应缺少目标工作空间
- **THEN** 原会话、令牌与当前选择保持不变，选择页或选择器恢复可用并显示中文失败提示

#### Scenario: No accessible workspace

- **WHEN** 登录响应或会话中的 `workspaces` 为空
- **THEN** 用户停留在 `/workspaces` 空状态说明，不进入工作台外壳，并可通过“退出登录”清除会话返回登录页

#### Scenario: Workspace selection replaces login form

- **GIVEN** 用户已登录且存在多个工作空间
- **WHEN** 应用从 `/login` 进入 `/workspaces`
- **THEN** 页面仍显示登录双栏卡片和左侧品牌简介，右栏不再渲染用户名、密码或登录按钮，而是直接显示工作空间选择内容，且不出现工作台外壳
