# Design

## Context

接口契约来自 `../iam/api/openapi.yaml`、`../iam/docs/authentication.md` 与 IAM 已提交的 Workspace 模型实现：统一登录只接受 `username` 与密码，响应返回 Token 字段及 `user`、`workspaces`、`defaultWorkspaceId`；`switch-tenant` 需要有效 Access Token，只提交字符串 `tenant_id`，成功后返回同形新 Token 与最新 Workspace 模型。后端 `Platform` 策略不依赖令牌租户作用域，`Authenticated` 的 `switch-tenant` 可由带租户作用域的令牌调用。UI 遵循 `design-system/jade-scaffold/MASTER.md`、`pages/login.md` 与新增 `pages/workspaces.md`。

## Goals / Non-Goals

**Goals:** 登录后可靠识别用户、全部平台／租户工作空间与平台管理员身份；多个工作空间由用户明确选择；单工作空间直接进入；在侧栏提供可持续切换且可访问的 Workspace 选择器；按工作空间范围展示不同菜单；令牌、会话与切换失败、刷新和取消的竞态保持安全。

**Non-Goals:** 不新增租户业务模块，不由前端推导权限或工作空间资格，不修改 IAM 后端，不增加登出接口或依赖，不恢复旧 `auth_context` 兼容展示。

## Decisions

### 1. Workspace 模型与严格校验

- `src/types/login.ts` 定义 `WorkspaceUser`、`WorkspaceScope`、`PlatformWorkspace`、`TenantWorkspace`、`WorkspaceContext` 与 `LoginResponse`，移除 `AuthContext`、`AuthTenant` 与旧字段。
- `src/api/auth.ts` 严格校验：用户 ID 为 Snowflake 字符串、名称非空；`PLATFORM` 必须 `id === "platform"` 且无 `tenantId`；`TENANT` 必须 `id === "tenant:<tenantId>"` 且 `tenantId` 为合法 Snowflake；工作空间 ID 唯一；`defaultWorkspaceId` 为 `null` 或属于列表。`submitLogin` 与 `switchTenant` 复用相同响应解析，`switchTenant` 只提交 `{ tenant_id }`。

### 2. 会话与工作空间切换

- `useAuthStore` 在 `sessionStorage` 只保存当前标签页会话：`user`、`workspaces`、`defaultWorkspaceId`、`selectedWorkspaceId`、Token 对与到期时间；读取时校验 Workspace 模型与选中项合法性，旧 `auth_context`、损坏数据或非法选择自动清除。
- 暴露 `user`、`displayName`、`workspaces`、`tenantWorkspaces`、`isPlatformAdmin`（存在 `PLATFORM` 工作空间）、`defaultWorkspaceId`、`selectedWorkspaceId`、`currentWorkspace`、`needsWorkspaceSelection` 与 `switchWorkspace`。`defaultWorkspaceId` 仅作为服务端建议，多工作空间不自动选择。
- 登录响应只有一个 `PLATFORM` 工作空间时直接本地选中；只有一个 `TENANT` 工作空间时在登录流程中自动调用 `switch-tenant`，校验目标仍在返回列表中后原子保存带租户作用域 Token 的会话；失败、取消或响应缺目标时清空会话。
- `switchWorkspace` 对 `PLATFORM` 仅更新本地选择并递增会话版本；对 `TENANT` 调用 `switch-tenant`，成功后原子替换 Token 对、到期时间与最新 Workspace 模型，失败保留原会话。切换、登录、退出与刷新共享会话版本与刷新合并，迟到结果不得覆盖新状态。

### 3. 路由与守卫

- 新增 `/workspaces`（独立 auth 布局）与 `/workspace`（租户工作空间概览）；平台页面声明 `meta.workspaceScope = "PLATFORM"`，租户页面声明 `TENANT`。
- 未登录访问受保护页面转到 `/login?redirect=<fullPath>`；已有会话访问 `/login` 转到当前工作空间首页或 `/workspaces`；未选择且多个工作空间转到 `/workspaces?redirect=<fullPath>`；单工作空间未选择由守卫补选；`/workspaces` 对已选择用户转向安全且属于当前范围的目标。
- `resolveLoginRedirect` 拒绝外站、协议相对、反斜杠、非法编码、登录页及选择页自身；`resolveWorkspaceDestination` 校验目标页面所需 `workspaceScope`，不匹配时回到当前工作空间首页。

### 4. 界面与菜单范围

- `WorkspaceSwitcher.vue` 放在 `AppLayout.vue` 桌面侧栏品牌标题下方与移动抽屉标题下方；多个工作空间使用 `NDropdown` 展示全部响应顺序项与平台／租户范围，单个静态展示；支持切换中禁用、中文错误、折叠图标、tooltip 与折叠菜单名可见标签。
- `WorkspacesView.vue` 使用独立浅色卡片：展示用户、全部工作空间、范围说明与租户 ID、进入中状态、失败提示、空状态与退出登录；保持原返回目标。
- `WorkspaceOverviewView.vue` 提供租户工作空间最小首页；`AppNavigation.vue` 按 `navigationForScope(auth.currentWorkspace?.scope)` 过滤菜单。顶栏移除旧租户菜单与平台管理员徽标，保留搜索、设置、语言与账户入口。
- 图标继续经 `AppIcon.vue` 映射 Tabler 图标，颜色使用语义 token，原生按钮与链接添加 `.control-ripple`，命名函数使用 const 箭头函数。

### 5. 测试与文档

- 单测覆盖 API 模型校验、Store 单／多／零工作空间、切换原子性、失败保留、取消清理、刷新与版本竞态、路由守卫范围与安全返回、表单和 HTTP 鉴权。
- Playwright 更新既有登录／守卫／导航夹具，新增 `workspaces.spec.ts` 覆盖多工作空间选择、空状态、租户菜单与平台页面回退、单工作空间直达与租户自动切换、侧栏标题下方选择器与移动抽屉。
- 同步 README、设计基线、页面覆盖、验收记录与 OpenSpec 主规范；浏览器验证使用本机 Chrome 渠道，记录既有无关角色页移动端时序失败，不伪报全绿。

## Risks / Trade-offs

- [工作空间模型是登录快照] → 后端受保护路由实时校验 active 用户、租户成员与权限；模型仅决定可见菜单与切换入口，不授予权限。
- [切换到平台仅更新本地选择] → 后端平台策略不依赖令牌租户作用域，租户切换接口接受带作用域的现有令牌；后续真实请求仍由后端鉴权。
- [旧会话模型不兼容] → 读取失败自动清除并回到登录页，无数据迁移。
- [浏览器验证依赖本机 Chrome] → 已通过临时配置完成完整套件并记录 1 个既有无关用例失败；保留标准复现命令。

## Migration Plan

旧版 `auth_context` 会话在读取时自动失效并要求重新登录；无后端或数据库迁移。回退时恢复旧登录响应模型、顶栏租户菜单与平台管理员标识，并按旧契约对接 IAM。
