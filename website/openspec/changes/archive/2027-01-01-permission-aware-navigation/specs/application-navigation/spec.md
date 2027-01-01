# Spec Delta

## ADDED Requirements

### Requirement: Permission-aware workspace navigation

主导航 MUST 由同一份工作空间页面清单与路由记录派生。会话存在当前工作空间的缓存权限码时，主导航 MUST 只展示未声明权限码或权限码已授予的入口，平台三个入口分别要求 `platform:tenant:read`、`platform:user:read`、`platform:role:read`，租户工作空间概览不要求权限码；当前工作空间没有缓存权限码时 MUST 保持按 `scope` 展示全部入口。路由守卫 MUST 在当前工作空间存在缓存权限码时拦截未授权的直接访问：所需权限码未授予时转到当前工作空间首个可访问页面，没有可访问页面时进入 `/forbidden` 且不得循环；`/forbidden` 与 404 不要求权限码。前端过滤只控制菜单可见性与页面直达，数据权限始终由后端判定。

#### Scenario: Permission filtered navigation

- **WHEN** 会话为平台工作空间下发了仅含 `platform:user:read` 的权限码集合
- **THEN** 主导航只展示用户管理，访问 `/tenants` 或 `/roles` 转到 `/users`，访问 `/users` 保持原查询与锚点

#### Scenario: No accessible page in workspace

- **WHEN** 会话为当前平台工作空间下发了空权限码集合，用户访问 `/tenants`、`/users` 或 `/`
- **THEN** 显示 `/forbidden` 无访问权限页与对应标题，主导航没有入口，页面不提供返回不可访问首页的链接

#### Scenario: Tenant overview needs no permission code

- **WHEN** 会话为当前租户工作空间下发了空权限码集合
- **THEN** 主导航仍展示工作空间概览，访问 `/workspace` 正常显示，访问平台地址仍回到 `/workspace`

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

### Requirement: Workspace permission code cache

会话 MUST 按工作空间缓存 IAM 登录与 `switch-tenant` 响应下发的权限码：登录响应归属平台工作空间，`switch-tenant` 响应归属目标租户。切换租户时 MUST 保留仍可见工作空间的缓存，响应未携带权限码时 MUST 清除目标工作空间的旧缓存，响应移除的工作空间 MUST 从缓存剔除；切回平台工作空间 MUST 不调用 `switch-tenant` 并恢复登录时缓存的平台权限码。会话恢复 MUST 校验缓存键属于当前 `workspaces` 且值为合法权限码数组，非法缓存 MUST 清除会话。服务端未下发权限码时当前工作空间权限集合保持空缺，按 `scope` 展示全部入口。

#### Scenario: Switching back restores platform permissions

- **GIVEN** 登录响应为平台工作空间下发了仅含 `platform:user:read` 的权限码集合，用户随后切换到租户工作空间
- **WHEN** 用户切回平台工作空间
- **THEN** 不调用 `switch-tenant`，主导航只展示用户管理，访问 `/tenants` 转到 `/users`

#### Scenario: Tenant switch without permission codes clears stale cache

- **GIVEN** 租户工作空间已缓存权限码，用户随后切换到其他工作空间
- **WHEN** 再次切换回该租户且响应未携带 `permissions`
- **THEN** 该租户的旧权限码缓存被清除，当前权限集合保持空缺，菜单退回按 `scope` 展示

#### Scenario: Removed workspace drops cached permissions

- **GIVEN** 登录响应为平台工作空间缓存了平台权限码
- **WHEN** `switch-tenant` 响应不再包含该平台工作空间
- **THEN** 平台权限码从会话缓存中剔除，会话恢复仍然有效
