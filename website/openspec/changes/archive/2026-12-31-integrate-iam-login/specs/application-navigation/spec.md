## MODIFIED Requirements

### Requirement: Addressable application pages

应用 SHALL 提供 `/` 首页、`/examples` 组件示例、`/settings` 偏好设置和 `/login` 登录页面，文档标题包含当前页名称与应用标题。非登录页 MUST 受登录守卫保护；未登录直接访问或刷新时 MUST 转到登录页并保留原目标，登录成功后恢复原页。工作台导航 SHALL 保留登录入口，已有有效会话访问登录页 MUST 转到首页。

#### Scenario: Direct visit to a known page

- **GIVEN** 静态服务已启用 SPA 回退
- **WHEN** 用户直接访问或刷新 `/examples` 或 `/settings`
- **THEN** 已登录时显示对应页面及标题，未登录时跳转登录页并保留原地址，成功登录后返回该页

#### Scenario: Direct visit to login

- **GIVEN** 静态服务已启用 SPA 回退
- **WHEN** 用户直接访问或刷新 `/login`
- **THEN** 未登录时显示独立登录页面及登录标题，已登录时跳转首页

#### Scenario: Navigate to login from workspace

- **WHEN** 已登录用户从工作台导航选择登录入口
- **THEN** 路由守卫将其转到首页，不显示登录表单

## ADDED Requirements

### Requirement: Authentication guard and return destination

路由守卫 MUST 在首次页面挂载前生效，未登录用户 MUST NOT 看到工作台外壳。返回目标 MUST 保留路径、查询参数和锚点；登录成功 MUST 使用替换导航恢复该目标，缺失、不合法、指向外站或登录页自身的目标 MUST 回退首页。已有会话需要刷新时 SHALL 在导航前尝试刷新，失败 MUST 清除会话并进入保留目标的登录页。HTTP 认证失效跳转 SHALL 使用相同的返回参数规则。

#### Scenario: Preserve complete destination

- **WHEN** 未登录用户访问 `/settings?tab=theme#palette`，并在被引导的登录页成功登录
- **THEN** 登录页和刷新保留返回目标，成功后页面地址为 `/settings?tab=theme#palette`

#### Scenario: Avoid unsafe or cyclic redirection

- **WHEN** 登录返回参数是外部 URL、协议相对地址、反斜杠路径、规范化后外跳路径、非法编码、重复数组或登录页自身
- **THEN** 成功登录后回到首页，不发生外部跳转或登录循环

#### Scenario: Resolve session before navigation

- **WHEN** Access Token 过期但 Refresh Token 仍可用
- **THEN** 守卫先刷新，成功后进入目标页；刷新失败时清除会话并进入保留目标的登录页

#### Scenario: Back after logout

- **WHEN** 用户退出后通过浏览器后退到之前的工作台地址
- **THEN** 守卫再次跳转登录页，不恢复未登录工作台内容
