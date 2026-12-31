# 统一登录与租户切换验收记录

## 范围

本次将登录改为仅输入用户名与密码的统一入口，接入 IAM 登录响应中的 `auth_context`，并在工作台展示平台管理员标识与可切换租户。租户切换调用 `POST /api/v1/auth/switch-tenant`，成功后以新 Token 对、到期时间和最新上下文原子更新当前标签页会话；失败时保留原会话。接口契约以 `../iam/api/openapi.yaml` 与 [IAM 认证文档](../../iam/docs/authentication.md) 为准，后端实现与归档见 [统一登录归档](../../iam/openspec/changes/archive/2026-12-31-unified-login/proposal.md)。

## 已完成检查

- 后端：`cargo fmt --all -- --check`、`git diff --check` 通过；在隔离 PostgreSQL 环境执行完整 `cargo test --workspace` 通过，覆盖统一登录、认证上下文、平台管理员标识、租户切换、刷新保留租户作用域及既有租户边界。
- 前端静态检查：`pnpm typecheck`、`pnpm lint`、`pnpm format:check` 与 `pnpm build` 通过。
- 前端单元测试：`pnpm test:unit` 共 18 个测试文件、340 项通过，覆盖登录请求不含 `tenant_id`、响应上下文校验、会话持久化、平台管理员与租户状态读取、切换原子替换、切换失败保留会话，以及退出、刷新和切换期间的竞态。
- 文档与契约：OpenAPI、README、登录页设计覆盖、全局设计基线及 IAM/website OpenSpec 主规范与归档已同步；后续以 `openspec validate --all --strict` 复核两个规范根。

## 已更新的浏览器用例与限制

`tests/e2e/login.spec.ts`、`tests/e2e/auth-guard.spec.ts` 与 `tests/e2e/fixtures.ts` 已改为统一登录响应，并增加工作台平台管理员标识、租户菜单、切换请求与原子会话更新场景。当前机器没有 Playwright 浏览器缓存，未实际执行浏览器端到端测试，因此本次不把布局、键盘操作与真实浏览器交互记为实测通过。可在已安装 Chromium 的环境复现：

```sh
cd ../website
pnpm exec playwright install chromium
pnpm exec playwright test tests/e2e/login.spec.ts tests/e2e/auth-guard.spec.ts
```

真实 IAM 联调也未在本轮重新执行；自动化使用契约响应验证客户端行为，服务边界与数据库行为由后端隔离集成测试覆盖。
