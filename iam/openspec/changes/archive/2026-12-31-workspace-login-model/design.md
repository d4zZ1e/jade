# Design

## Context

统一登录已收敛为仅提交用户名与密码，登录令牌不带租户作用域，租户切换通过受保护端点换发目标作用域令牌。原响应中的 `auth_context` 暴露 `is_platform_admin` 与 `tenants`，但与前端所需的平台/租户工作区导航模型不一致。

## Goals / Non-Goals

**Goals:** 登录与切换租户返回统一的 Workspace 模型；客户端能识别平台管理员工作区和全部可切换租户工作区；默认工作区选择稳定且不改变令牌租户作用域；保持现有授权与成员门禁。

**Non-Goals:** 不新增菜单资源或菜单接口，不修改后端权限模型，不改变登录和切换租户的令牌签发规则，不撤销原令牌，不修改前端代码。

## Decisions

### 1. 使用 Workspace 领域结果承载认证上下文

- 以 `WorkspaceUser { id, name }`、`WorkspaceScope::{Platform, Tenant}`、`Workspace { id, scope, tenant_id, name }` 与 `WorkspaceContext { user, workspaces, default_workspace_id }` 替换原 `AuthContext` 与 `AccessibleTenant`。
- `WorkspaceScope` 是有限范围枚举，避免在领域层传播字符串并保证平台/租户分支穷尽；`tenant_id` 使用现有 `SnowflakeId`，平台工作区为 `None`。
- DTO 仅在序列化边界映射 `scope` 为 `PLATFORM`/`TENANT`，省略平台工作区的 `tenantId`，并始终输出 `defaultWorkspaceId`（无工作区时为 `null`）。

### 2. 工作区构成、排序与默认选择

- active 平台角色分配生成唯一平台工作区：`id: "platform"`、`name: "平台管理中心"`、无 `tenantId`。
- 查询 active 租户成员关系与 active 租户，按 `tenants.id` 升序生成 `tenant:<tenant-id>` 工作区；每个工作区携带对应 `tenantId` 与租户名称，成员关系唯一约束保证不重复。
- `workspaces` 固定先放平台工作区，再放有序租户工作区。
- 登录时 `defaultWorkspaceId` 优先选择第一个租户工作区；没有租户工作区但存在平台工作区时选择 `platform`；均不存在时为 `null`。切换租户成功后由目标租户决定默认工作区。

### 3. 角色与令牌边界保持不变

- 登录令牌与刷新行为保持不变；统一登录仍不带 `tenant_id` 声明，`defaultWorkspaceId` 仅为导航建议。
- 平台工作区来自 active 平台角色分配，租户工作区来自 active 租户成员关系；平台管理员进入租户仍须通过 active 成员门禁。
- `scope` 只用于客户端区分平台与租户菜单，不改变 Casbin 域授权、权限校验或租户内 SQL 作用域。
- 切换租户在重新确认 active 用户、目标租户与唯一 active 成员关系后换发带目标作用域的新 Token 对，并返回与登录同形的 Workspace 模型。

## Risks / Trade-offs

- [响应结构与旧前端不兼容] → 本轮只修改 IAM 并按用户要求保留前端不变；后续前端需改为消费 `user`、`workspaces`、`defaultWorkspaceId`。
- [Workspace 列表是登录或切换时快照] → 受保护请求继续实时校验用户、成员、平台资格与权限，状态变化后需重新登录或切换租户刷新展示。
- [默认工作区选取依赖租户 ID 顺序] → 按租户 ID 升序选择可保证确定性；切换租户响应会显式返回目标工作区。

## Validation

- 领域与 DTO 单测覆盖登录请求字段约束与租户切换请求约束；应用与 HTTP 测试覆盖普通用户、多租户排序、平台管理员、平台管理员兼租户成员、默认工作区及切换租户响应。
- OpenAPI 合约测试覆盖 Schema 字段、必填项、范围枚举与移除旧 `auth_context` 结构。
- 验证命令：`cargo fmt --all -- --check`、`SQLX_OFFLINE=true cargo check -p iam-api --tests --offline`、`SQLX_OFFLINE=true cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`、`openspec validate --all --strict`，以及隔离 PostgreSQL 下的 `SQLX_OFFLINE=true cargo test --workspace --offline`。
