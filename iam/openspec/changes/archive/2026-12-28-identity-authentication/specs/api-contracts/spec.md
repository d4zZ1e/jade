# Spec Delta

## MODIFIED Requirements

### Requirement: 路由与 HTTP 语义
API MUST 使用 `/api/v1/auth`、`/api/v1/users`、`/api/v1/platform`、`/api/v1/tenant`、`/api/v1/me` 命名空间，内部接口使用 `/internal/v1`，资源复数 kebab-case。HTTP 方法与状态 MUST 对应操作语义，破坏性变更升级版本。开放的业务端点 MUST 与 OpenAPI 和实际路由清单一致；本阶段仅开放健康检查、`/api/v1/auth/login`、`/api/v1/auth/refresh` 与 `/api/v1/users` 下已声明的平台用户及凭据管理端点，其他 IAM CRUD 与未声明的认证端点不得提前注册。

#### Scenario: 成功响应和无内容
- **WHEN** 测试路由返回查询、创建、异步受理或删除成功
- **THEN** 分别使用 200、201、202、204，201 可带 Location，204 不含 JSON body；普通成功格式为 data 与 request_id，空列表 data 为 []

#### Scenario: 仅开放已声明的平台管理范围
- **WHEN** 检查当前版本实际路由与 OpenAPI paths
- **THEN** 除健康探针外仅新增 `/api/v1/auth/login`、`/api/v1/auth/refresh`、`/api/v1/users` 与 `/api/v1/users/{user_id}/credentials/password` 相关端点，不注册注册、登出、Token 撤销、租户、角色或其他尚未实现的 IAM CRUD
