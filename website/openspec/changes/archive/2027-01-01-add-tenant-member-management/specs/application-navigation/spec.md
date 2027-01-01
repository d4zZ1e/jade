# Spec Delta

## MODIFIED Requirements

### Requirement: Addressable application pages

应用 SHALL 提供 `/login` 登录页面、`/workspaces` 工作空间选择页面、平台工作空间 `/tenants` 租户管理、`/users` 用户管理、`/roles` 角色管理、租户工作空间 `/workspace` 概览、`/members` 成员管理及受保护 404。根地址 `/` MUST 按当前工作空间范围进入对应首页：平台工作空间为 `/tenants`，租户工作空间为 `/workspace`；未登录或尚未选择工作空间时 MUST 先由守卫进入登录页或 `/workspaces`。主导航 MUST 按当前工作空间 `scope` 过滤：平台工作空间展示租户管理、用户管理与角色管理，租户工作空间展示工作空间概览与成员管理；不再包含开发起点、组件示例、偏好设置或登录入口。文档标题 MUST 包含当前页面与应用标题。

#### Scenario: Direct visit to a known page

- **WHEN** 已登录平台工作空间用户访问 `/` 或刷新 `/tenants`
- **THEN** 显示 `/tenants` 租户管理页面与对应标题

#### Scenario: Tenant workspace home

- **WHEN** 已登录租户工作空间用户访问 `/` 或刷新 `/workspace`
- **THEN** 显示 `/workspace` 工作空间概览与对应标题，主导航包含工作空间概览与成员管理

#### Scenario: Open tenant member management

- **WHEN** 已登录租户工作空间用户从导航或直接地址打开 `/members`
- **THEN** 显示成员管理页面、当前导航与对应标题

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

### Requirement: Permission-aware workspace navigation

主导航 MUST 由同一份工作空间页面清单与路由记录派生。会话存在当前工作空间的缓存权限码时，主导航 MUST 只展示未声明权限码或权限码已授予的入口，平台三个入口分别要求 `platform:tenant:read`、`platform:user:read`、`platform:role:read`，租户概览不要求权限码，租户成员管理要求 `iam:member:read`；当前工作空间没有缓存权限码时 MUST 保持按 `scope` 展示全部入口。路由守卫 MUST 在当前工作空间存在缓存权限码时拦截未授权的直接访问：所需权限码未授予时转到当前工作空间首个可访问页面，没有可访问页面时进入 `/forbidden` 且不得循环；`/forbidden` 与 404 不要求权限码。前端过滤只控制菜单可见性与页面直达，数据权限始终由后端判定。

#### Scenario: Permission filtered navigation

- **WHEN** 会话为平台工作空间下发了仅含 `platform:user:read` 的权限码集合
- **THEN** 主导航只展示用户管理，访问 `/tenants` 或 `/roles` 转到 `/users`，访问 `/users` 保持原查询与锚点

#### Scenario: No accessible page in workspace

- **WHEN** 会话为当前平台工作空间下发了空权限码集合，用户访问 `/tenants`、`/users` 或 `/`
- **THEN** 显示 `/forbidden` 无访问权限页与对应标题，主导航没有入口，页面不提供返回不可访问首页的链接

#### Scenario: Tenant overview needs no permission code

- **WHEN** 会话为当前租户工作空间下发了空权限码集合
- **THEN** 主导航仍展示工作空间概览，访问 `/workspace` 正常显示，访问平台地址仍回到 `/workspace`

#### Scenario: Tenant member permission controls entry

- **WHEN** 会话为当前租户工作空间下发了 `iam:member:read`
- **THEN** 主导航展示工作空间概览与成员管理，访问 `/members` 正常显示；权限集合缺少该权限时隐藏成员管理并将 `/members` 重定向至 `/workspace`

#### Scenario: Permission codes belong to their workspace

- **GIVEN** 会话同时缓存了平台工作空间的 `platform:user:read` 与租户工作空间的空权限码集合
- **WHEN** 当前选中租户工作空间
- **THEN** 主导航与路由守卫只应用租户工作空间的权限码集合，访问 `/workspace` 正常显示且平台地址回到 `/workspace`

#### Scenario: Denied direct address

- **GIVEN** 当前平台工作空间的权限码集合仅包含 `platform:user:read`
- **WHEN** 用户直接访问 `/tenants` 或 `/roles`
- **THEN** 守卫替换导航到 `/users`；已登录用户访问 `/login` 时进入 `/users`

#### Scenario: Denied with no fallback page

- **GIVEN** 当前平台工作空间的权限码集合为空
- **WHEN** 用户访问 `/tenants` 或 `/`
- **THEN** 守卫替换导航到 `/forbidden`，且不会在首页与受限页面之间循环

### Requirement: Shared navigation shell

平台管理页面、租户工作空间概览、成员管理及 404 SHALL 使用一致的品牌区、品牌标题下方的 Workspace 选择器、按工作空间范围过滤的主导航和主内容区，支持桌面侧栏及移动抽屉；所有工作空间页面 MUST 复用同一外壳。登录页与 `/workspaces` MUST 共用独立固定浅色的认证双栏卡片外壳，不显示工作台侧栏、顶部栏或主导航；登录完成后 `/workspaces` SHALL 保持左栏品牌简介，并将右栏登录表单替换为工作空间选择内容。全局设置抽屉 SHALL 继续供工作空间页面配置主题及框架外观。

#### Scenario: Switch destination

- **WHEN** 平台工作空间用户打开桌面侧栏或移动导航
- **THEN** 显示租户管理、用户管理与角色管理业务入口，键盘和折叠状态下仍可识别其名称

#### Scenario: Tenant navigation destination

- **WHEN** 租户工作空间用户打开桌面侧栏或移动导航
- **THEN** 显示工作空间概览入口；存在成员读取权限时同时显示成员管理入口，不显示租户管理、用户管理或角色管理入口

#### Scenario: Standalone login layout

- **WHEN** 用户访问登录页面或工作空间选择页
- **THEN** 显示共用认证卡片而不显示工作台侧栏、顶部栏或主导航

#### Scenario: Workspace selection shares the login card

- **GIVEN** 用户已在 `/login` 完成登录且存在多个工作空间
- **WHEN** 应用进入 `/workspaces`
- **THEN** 继续显示同一蓝白双栏卡片与左侧品牌简介，右栏登录表单被工作空间选择内容直接替换，且仍不显示工作台外壳
