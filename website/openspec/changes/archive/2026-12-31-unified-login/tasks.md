# Tasks

## 1. 登录表单与 API

- [x] 1.1 移除登录凭据与请求中的租户字段，表单只保留用户名、密码与登录按钮，并同步校验、loading、禁用和文案；通过表单组件单测、登录页单元测试与类型检查验证。
- [x] 1.2 严格校验登录及切换响应的 Token 与 `auth_context` 结构，登录仅提交用户名和密码，新增只提交 `tenant_id` 的租户切换 API；通过 API 单测与 ESLint 验证。

## 2. 会话与工作台

- [x] 2.1 Pinia 保存完整认证上下文并暴露平台管理员、当前租户与租户列表；切换成功原子替换 Token 对和上下文，失败保留原会话，并覆盖退出、登录、刷新与切换竞态；通过 Store 单测与 HTTP 鉴权单测验证。
- [x] 2.2 遵循 `MASTER.md` 顶栏规则与 `pages/login.md` 覆盖，展示平台管理员标识与租户菜单，提供切换中禁用、中文失败提示和窄屏可访问名称；通过组件单测、路由测试与类型检查验证。

## 3. 文档、归档与验证

- [x] 3.1 更新 README、登录页设计覆盖、全局设计基线、统一登录验收记录与 `login-experience` 主规范。
- [x] 3.2 更新 Playwright 登录、守卫与夹具代码并覆盖统一登录和租户切换流程；完成 `pnpm typecheck`、`pnpm lint`、`pnpm format:check`、`pnpm test:unit` 与 `pnpm build`。
- [x] 3.3 运行 IAM 与 website 的 OpenSpec 严格校验；本机缺少 Playwright 浏览器缓存，实际浏览器 E2E 未执行，复现命令与未验证边界已写入验收记录。
