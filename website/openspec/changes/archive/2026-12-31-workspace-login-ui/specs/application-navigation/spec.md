## MODIFIED Requirements

### Requirement: Addressable application pages

应用 SHALL 提供 `/login` 登录页面、`/workspaces` 工作空间选择页面、平台工作空间 `/tenants` 租户管理、`/users` 用户管理、`/roles` 角色管理、租户工作空间 `/workspace` 概览及受保护 404。根地址 `/` MUST 按当前工作空间范围进入对应首页：平台工作空间为 `/tenants`，租户工作空间为 `/workspace`；未登录或尚未选择工作空间时 MUST 先由守卫进入登录页或 `/workspaces`。主导航 MUST 按当前工作空间 `scope` 过滤：平台工作空间展示租户管理、用户管理与角色管理，租户工作空间仅展示工作空间概览；不再包含开发起点、组件示例、偏好设置或登录入口。文档标题 MUST 包含当前页面与应用标题。

#### Scenario: Direct visit to a known page

- **WHEN** 已登录平台工作空间用户访问 `/` 或刷新 `/tenants`
- **THEN** 显示 `/tenants` 租户管理页面与对应标题

#### Scenario: Tenant workspace home

- **WHEN** 已登录租户工作空间用户访问 `/` 或刷新 `/workspace`
- **THEN** 显示 `/workspace` 工作空间概览与对应标题，主导航只包含工作空间概览

#### Scenario: Open workspace selection page

- **WHEN** 已登录用户尚未选择工作空间且存在多个工作空间，并访问任意受保护页面
- **THEN** 应用进入 `/workspaces?redirect=<原 fullPath>` 展示工作空间选择页，选择后返回安全且属于目标范围的地址

#### Scenario: Open user management

- **WHEN** 已登录用户从导航或直接地址打开 `/users`
- **THEN** 显示用户管理页面、当前导航与对应标题

#### Scenario: Open role management

- **WHEN** 已登录用户从导航或直接地址打开 `/roles`
- **THEN** 显示角色管理页面、当前导航与对应标题

#### Scenario: Guest access

- **WHEN** 未登录用户访问租户管理
- **THEN** 跳转登录，成功后返回原租户地址并保留查询与锚点

#### Scenario: Direct visit to login

- **WHEN** 未登录用户直接访问 `/login`
- **THEN** 显示独立登录页与登录标题；已有有效会话访问该地址时进入当前工作空间首页，尚未选择且存在多个工作空间时进入 `/workspaces`

#### Scenario: Navigate to login from workspace

- **WHEN** 用户在工作台通过账户菜单退出登录
- **THEN** 清除本地会话并进入 `/login`；主导航不再提供独立登录入口

### Requirement: Shared navigation shell

平台管理页面、租户工作空间概览及 404 SHALL 使用一致的品牌区、品牌标题下方的 Workspace 选择器、按工作空间范围过滤的主导航和主内容区，支持桌面侧栏及移动抽屉；所有工作空间页面 MUST 复用同一外壳。登录页与 `/workspaces` MUST 使用独立布局，不显示工作台外壳。全局设置抽屉 SHALL 继续供工作空间页面配置主题及框架外观。

#### Scenario: Switch destination

- **WHEN** 平台工作空间用户打开桌面侧栏或移动导航
- **THEN** 显示租户管理、用户管理与角色管理业务入口，键盘和折叠状态下仍可识别其名称

#### Scenario: Tenant navigation destination

- **WHEN** 租户工作空间用户打开桌面侧栏或移动导航
- **THEN** 只显示工作空间概览入口，不显示租户管理、用户管理或角色管理入口

#### Scenario: Standalone login layout

- **WHEN** 用户访问登录页面或工作空间选择页
- **THEN** 显示独立卡片而不显示工作台侧栏、顶部栏或主导航

### Requirement: Collapsible workspace sidebar

工作台在 `≥768px` 视口 SHALL 在侧栏底部提供贯穿整个侧栏宽度的收起与展开控制；侧栏内容 MUST 使用 Naive UI `NScrollbar` 滚动，并使用当前主题主色系滑块，内容溢出时底部控制 MUST 保持可见。默认展开宽度为 200px、收起宽度为 56px，设置抽屉 SHALL 提供展开宽度 180–280px、折叠宽度 56–96px 的调整及“折叠后显示菜单名”。Workspace 选择器 MUST 位于侧栏品牌标题下方、主导航上方，收起后 MUST 保留可访问名称与悬停提示；关闭菜单名时只显示图标，开启菜单名时 SHALL 显示可见名称且不得依赖 tooltip。收起后 MUST 显示导航与切换图标，主内容区同步扩展且不遮挡内容；图标链接 MUST 保留可访问名称并在悬停时显示页面名称 tooltip。收起状态 SHALL 保存在本机，存储不可用时 MUST 不阻止切换并在当前会话生效。`<768px` 继续使用可关闭的移动导航抽屉，并在抽屉标题下方提供同一 Workspace 选择器。

#### Scenario: Collapse and restore desktop sidebar

- **WHEN** 用户在工作台点击“收起侧边栏”
- **THEN** 侧栏缩为图标栏并显示“展开侧边栏”，主内容区向外扩展，刷新后仍保持收起

#### Scenario: Identify collapsed destinations

- **WHEN** 侧栏收起后用户将鼠标移入任一导航图标
- **THEN** 显示对应页面名称的 tooltip，链接仍具有可识别的中文可访问名称

#### Scenario: Workspace switcher under sidebar title

- **WHEN** 用户在桌面侧栏或移动导航抽屉中查看品牌标题下方区域
- **THEN** 显示当前 Workspace 选择器；多个工作空间时可展开全部选项并标识平台／租户范围，仅一个工作空间时静态展示，收起或折叠菜单名状态下仍可识别和操作

### Requirement: Recoverable unknown route

应用 MUST 对未知路径及已移除的 `/examples`、`/settings` 显示 404，保留登录保护和公共外壳，并按当前工作空间提供恢复入口：平台工作空间为“返回租户管理”并指向 `/tenants`，租户工作空间为“返回工作空间”并指向 `/workspace`。

#### Scenario: Unknown URL

- **WHEN** 已登录平台工作空间用户访问旧页面或未知路径
- **THEN** 显示页面不存在说明，并可返回 `/tenants`

#### Scenario: Unknown URL in tenant workspace

- **WHEN** 已登录租户工作空间用户访问旧页面或未知路径
- **THEN** 显示页面不存在说明，并可返回 `/workspace`

### Requirement: Authentication guard and return destination

路由守卫 MUST 在首次页面挂载前生效，未登录用户 MUST NOT 看到工作台外壳。返回目标 MUST 保留路径、查询参数和锚点；登录成功 MUST 使用替换导航恢复该目标，缺失、不合法、指向外站、登录页自身或选择页自身的目标 MUST 回退到默认首页。已有有效会话且存在多个工作空间但尚未选择时 MUST 保留原目标并进入 `/workspaces?redirect=<原 fullPath>`；已选择用户访问 `/workspaces` 时 SHALL 转向安全且属于当前工作空间范围的目标。导航目标声明的 `workspaceScope` 与当前选择不一致时 MUST 回到当前工作空间首页，不得显示另一工作空间的业务页面。单工作空间会话尚未选择时 SHALL 由守卫补选。已有会话需要刷新时 SHALL 在导航前尝试刷新，失败 MUST 清除会话并进入保留目标的登录页。HTTP 认证失效跳转 SHALL 使用相同的返回参数规则。

#### Scenario: Preserve complete destination

- **WHEN** 未登录用户访问 `/tenants?status=active&page=2#tenant-list`，并在被引导的登录页成功登录
- **THEN** 登录页和刷新保留返回目标，成功后页面地址为 `/tenants?status=active&page=2#tenant-list`

#### Scenario: Preserve destination through workspace selection

- **GIVEN** 用户登录响应包含多个工作空间且尚未选择
- **WHEN** 用户被引导至 `/workspaces?redirect=/users?page=2` 并选择平台工作空间
- **THEN** 选择成功后进入 `/users?page=2`；若选择租户工作空间，则平台目标不适用并进入 `/workspace`

#### Scenario: Avoid unsafe or cyclic redirection

- **WHEN** 登录返回参数是外部 URL、协议相对地址、反斜杠路径、规范化后外跳路径、非法编码、重复数组、登录页自身或选择页自身
- **THEN** 成功登录后回到默认首页或当前工作空间首页，不发生外部跳转、选择循环或登录循环

#### Scenario: Workspace scope mismatch

- **GIVEN** 用户当前选择租户工作空间
- **WHEN** 用户直接访问 `/tenants`、`/users` 或 `/roles`
- **THEN** 守卫将页面重定向至 `/workspace`，不展示平台管理内容

#### Scenario: Resolve session before navigation

- **WHEN** Access Token 过期但 Refresh Token 仍可用
- **THEN** 守卫先刷新，成功后进入目标页；刷新失败时清除会话并进入保留目标的登录页

#### Scenario: Back after logout

- **WHEN** 用户退出后通过浏览器后退到之前的工作台地址
- **THEN** 守卫再次跳转登录页，不恢复未登录工作台内容
