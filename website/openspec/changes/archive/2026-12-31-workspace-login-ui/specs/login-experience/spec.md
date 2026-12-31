## MODIFIED Requirements

### Requirement: IAM login completion and recoverable failure

登录 SHALL 调用 IAM 登录 API。仅在成功信封、令牌响应与 Workspace 模型（`user`、`workspaces`、`defaultWorkspaceId`）有效时 MUST 创建会话并清除密码。凭据错误、限流、服务故障、网络故障、超时或异常响应 MUST 提供中文重试指引并恢复表单、保留输入。离开登录页 MUST 取消未完成请求，迟到结果 MUST NOT 创建会话或触发跳转。

#### Scenario: Login succeeds

- **WHEN** IAM 返回包含有效令牌与多个工作空间的有效登录成功响应
- **THEN** 密码清除，令牌、过期时间、用户、全部工作空间与默认工作空间保存为标签页会话，页面进入 `/workspaces` 供用户选择，并保留安全的原始返回目标

#### Scenario: Single workspace enters directly

- **GIVEN** 登录响应恰好包含一个工作空间
- **WHEN** 唯一工作空间为 `PLATFORM`
- **THEN** 直接选中该工作空间并进入平台默认首页，不发送租户切换请求

#### Scenario: Single tenant workspace switches before entering

- **GIVEN** 登录响应恰好包含一个 `TENANT` 工作空间
- **WHEN** 用户提交有效凭据
- **THEN** 登录流程自动以该租户 ID 调用 `POST /api/v1/auth/switch-tenant`，成功后用返回的新令牌与最新 Workspace 模型创建已选择的会话并直接进入租户工作空间首页；切换失败或响应缺少目标工作空间时清除会话并显示中文错误

#### Scenario: Login fails

- **WHEN** IAM 返回 401、429、服务故障，或请求网络故障、超过 15 秒或响应不符合契约
- **THEN** 页面显示对应中文指引，不创建会话，恢复操作并保留输入供重试

#### Scenario: Leave while pending

- **WHEN** 用户在请求结束前离开登录页
- **THEN** 请求被取消，迟到成功不写入会话，重新进入时不保留密码

### Requirement: Tab session lifecycle

登录会话 SHALL 仅保留在当前标签页，刷新页面可恢复；令牌、过期时间、用户、全部工作空间、`defaultWorkspaceId` 与本地 `selectedWorkspaceId` MUST 一起保存。密码 MUST NOT 写入会话或日志。用户 SHALL 能通过工作台账户菜单使用鼠标或键盘退出，清除本地会话并回到登录页。旧版仅含 `auth_context` 或选中项不在工作空间列表中的存储、以及损坏存储 MUST 回退为未登录；存储受限 MUST NOT 阻止当前内存会话使用。

#### Scenario: Reload and local logout

- **GIVEN** 用户已登录
- **WHEN** 用户刷新页面后通过账户菜单退出
- **THEN** 刷新时会话恢复并保留当前工作空间选择，退出后会话被清除并进入无密码的登录页

#### Scenario: Discard legacy session

- **WHEN** 标签页存储中只有旧 `auth_context` 模型、损坏 JSON，或 `selectedWorkspaceId` 不属于 `workspaces`
- **THEN** 会话被清除，用户回到未登录状态，不尝试恢复旧认证模型

### Requirement: On demand access token refresh

访问令牌获取能力 SHALL 在距到期不足 30 秒时按需刷新，并合并并发刷新。刷新 MUST 仅提交 refresh_token，保持原 Refresh Token、其过期时间、Workspace 模型与当前工作空间选择；任何刷新失败或 Refresh Token 到期 MUST 清除会话；发生于业务请求恢复流程时 MUST 跳转登录页。退出、新登录或工作空间切换后的旧刷新 MUST NOT 覆盖当前状态。

#### Scenario: Concurrent refresh

- **WHEN** 多个调用同时请求即将到期的 Access Token
- **THEN** 仅发送一次刷新请求，调用获得同一新 Access Token，Refresh Token 不轮换

#### Scenario: Logout during refresh

- **WHEN** 刷新尚未完成时用户退出
- **THEN** 晚返回的刷新结果不恢复会话

## REMOVED Requirements

### Requirement: Authenticated context and tenant switching

**Reason**: IAM 登录响应已从单一 `auth_context`（平台管理员布尔值与租户列表）切换为 `user`、`workspaces` 与 `defaultWorkspaceId` 的 Workspace 模型，原顶栏租户菜单与“平台管理员”徽标由侧栏 Workspace 选择器替代。

**Migration**: 使用新增的 `Workspace context validation`、`Workspace selection page` 与 `Sidebar workspace switching and scoped navigation` 要求定义新模型校验、多／单工作空间选择、侧栏切换与范围菜单；租户切换继续使用 `POST /api/v1/auth/switch-tenant`，失败保留与竞态边界保持不变。

## ADDED Requirements

### Requirement: Workspace context validation

工作台 MUST 只信任经过结构校验的 `user`、`workspaces` 与 `defaultWorkspaceId` 识别当前用户、全部可见工作空间与平台管理员身份。`user.id` MUST 为合法 Snowflake 字符串且名称非空；工作空间 `id` MUST 唯一；`PLATFORM` 工作空间的 `id` MUST 为 `platform` 且不得携带 `tenantId`；`TENANT` 工作空间的 `id` MUST 为 `tenant:<tenantId>` 且 `tenantId` 为合法 Snowflake；`defaultWorkspaceId` MUST 为 `null` 或属于工作空间列表。平台管理员身份 MUST 由存在 `PLATFORM` 工作空间推导，租户工作空间列表 MUST 由 `scope = "TENANT"` 的项提供；前端 MUST NOT 从用户名、Token 内容或当前页面推断资格或可见工作空间。

#### Scenario: Recognize workspace model

- **WHEN** 登录成功响应包含平台工作空间与多个租户工作空间
- **THEN** 会话识别当前用户、默认工作空间建议、平台管理员身份与全部租户工作空间，界面按响应顺序展示全部可选工作空间

#### Scenario: Reject invalid workspace model

- **WHEN** 登录、切换或刷新响应缺少有效用户、包含重复或非法工作空间、`PLATFORM` 带 `tenantId`、`TENANT` 的 `id` 与 `tenantId` 不一致，或 `defaultWorkspaceId` 不在列表中
- **THEN** 响应按异常处理，不建立或覆盖有效会话，并显示中文错误或恢复未登录状态

### Requirement: Workspace selection page

存在多个工作空间且尚未选择时，应用 MUST 进入独立 `/workspaces` 页面，由用户明确选择进入哪个工作空间；`defaultWorkspaceId` MUST 仅作为默认建议保留，不得跳过用户选择。选择页 SHALL 展示当前用户名称、全部平台与租户工作空间及范围说明，支持进入中状态、重复操作防护、中文失败提示、无工作空间空状态与退出登录。选择成功后 MUST 进入所选工作空间首页，并恢复属于该工作空间范围的安全返回目标。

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

### Requirement: Sidebar workspace switching and scoped navigation

工作台 MUST 在桌面侧栏品牌标题下方与移动导航抽屉标题下方提供 Workspace 选择器。存在多个工作空间时 SHALL 使用下拉菜单展示全部工作空间、当前项与平台／租户范围，切换中 MUST 禁用重复操作并显示“切换中…”，失败 MUST 保留当前选择并显示中文提示；仅有一个工作空间时 SHALL 静态展示当前项。侧栏折叠后 MUST 保留可访问名称与悬停提示，开启折叠菜单名时 SHALL 显示可见名称。切换到 `PLATFORM` MUST 只更新本地选择；切换到 `TENANT` MUST 调用 `switch-tenant` 并以新 Token 对、到期时间与最新 Workspace 模型原子替换会话，成功后进入目标工作空间首页。主导航 MUST 按当前工作空间的 `scope` 过滤，平台与租户工作空间显示不同菜单。切换期间及退出、新登录、切换完成后迟到的旧刷新或切换结果 MUST NOT 覆盖当前会话。

#### Scenario: Sidebar switcher location and collapsed access

- **WHEN** 用户查看桌面侧栏或打开移动导航抽屉
- **THEN** Workspace 选择器位于品牌标题下方、主导航上方；多个工作空间时可展开全部响应项，侧栏折叠后仍可通过图标、中文可访问名称或 tooltip 识别并操作

#### Scenario: Switch directly from workspace

- **GIVEN** 用户已在平台或租户工作空间
- **WHEN** 用户通过侧栏选择器选择另一个工作空间
- **THEN** 平台项直接本地选中，租户项调用 `switch-tenant` 成功后才原子替换令牌与模型，随后进入所选工作空间首页；失败时保留原会话与当前选择

#### Scenario: Scoped navigation menus

- **WHEN** 当前工作空间为 `PLATFORM`
- **THEN** 主导航展示租户管理、用户管理与角色管理，不展示租户工作空间概览

#### Scenario: Tenant navigation and scope guard

- **WHEN** 当前工作空间为 `TENANT`
- **THEN** 主导航仅展示工作空间概览；直接访问平台页面时守卫回到当前租户工作空间首页，不从用户名或标识推断平台权限
