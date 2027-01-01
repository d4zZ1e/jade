# Spec Delta

## MODIFIED Requirements

### Requirement: Protected tenant member entry

应用 SHALL 提供 `/members` 与“成员管理”导航，仅在租户工作空间显示，沿用登录守卫、工作台外壳、浅深主题和移动布局。页面 MUST 声明 `iam:member:read` 权限；不存在权限快照时按租户范围展示，存在权限快照但缺少该权限时 MUST 隐藏入口并将直达请求重定向到当前租户首个可访问页面，没有可访问页面时 MUST 进入 `/forbidden`。未登录访问 MUST 在登录后返回原地址。平台工作空间 MUST NOT 展示或访问该页面。

#### Scenario: Open members in tenant workspace

- **WHEN** 持有 `iam:member:read` 的已登录用户从导航或直接地址打开 `/members`
- **THEN** 显示成员管理页面、当前导航与“成员管理 · Jade Scaffold”标题

#### Scenario: Permission snapshot denies direct access

- **WHEN** 当前租户工作空间权限码集合为空或缺少 `iam:member:read`，已登录用户直接访问 `/members`
- **THEN** 守卫重定向到首个可访问页面或 `/forbidden`，主导航只显示当前权限可访问的入口

#### Scenario: Platform scope rejects tenant member route

- **WHEN** 当前为平台工作空间的已登录用户直接访问 `/members`
- **THEN** 守卫回到平台工作空间首页，不显示租户成员页面
