# Tasks

## 1. Workspace 领域与响应契约

- [x] 1.1 用 `WorkspaceUser`、`WorkspaceScope`、`Workspace`、`WorkspaceContext` 替换认证领域中的 `AuthContext` 与 `AccessibleTenant`。
- [x] 1.2 更新 `LoginResponse` 输出 `user`、`workspaces` 与 `defaultWorkspaceId`，保持 Token 字段不变，平台工作区省略 `tenantId`，无工作区时输出 `null`。

## 2. 认证编排与切换租户

- [x] 2.1 登录时按 active 平台角色与 active 租户成员关系构造工作区，平台工作区在前、租户工作区按租户 ID 升序，并计算默认工作区。
- [x] 2.2 切换租户成功后返回同形 Workspace 模型，`defaultWorkspaceId` 指向目标 `tenant:<id>`，令牌作用域与授权边界保持不变。
- [x] 2.3 补充普通用户、平台管理员、平台管理员兼租户成员、多租户排序及切换租户的应用与 HTTP 测试。

## 3. 契约、文档与归档

- [x] 3.1 更新 `api/openapi.yaml` 的登录与切换租户响应 Schema，移除 `AuthContext`/`AuthTenant`，新增 `WorkspaceUser`/`Workspace`。
- [x] 3.2 同步 README、认证、架构、HTTP 安全文档与 `api-contracts`、`identity-authentication`、`request-security`、`trusted-request-context` 主规范。
- [x] 3.3 更新 OpenAPI 合约测试，并通过格式检查、离线编译检查、clippy、OpenSpec 严格验证及隔离 PostgreSQL 下的完整 workspace 测试。
