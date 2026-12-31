# 用户管理验证

## 实现范围

新增 `/users` 用户管理页、`用户管理`导航入口、用户 API 封装、请求生命周期 composable、创建／编辑表单与启停确认弹窗。接口按 `../iam/api/openapi.yaml` 接入 `GET /api/v1/users`、`GET/PATCH /api/v1/users/{user_id}` 与 `POST /api/v1/users`，复用现有 Axios、令牌刷新、登录守卫及紧凑信息管理布局，没有新增依赖。

## 已执行验证

- `pnpm typecheck`：通过。
- `pnpm lint`：通过，零警告。
- `pnpm format:check`：通过。
- `pnpm build`：通过；Vite 构建仅保留既有主 chunk 超过 500 kB 的提示。
- `pnpm test:unit`：14 个文件、249 项通过。新增用户 API 契约、字段规范化与校验、分页／筛选／详情／提交互斥／冲突／卸载取消生命周期，以及表单焦点、错误摘要、只读用户名、清空显示名称和冲突收起行为测试。

## 浏览器测试

已补充 `tests/e2e/users.spec.ts`，并更新导航与设置抽屉测试中的主导航入口数量预期。用例覆盖创建、编辑、清空显示名称、启停确认、用户名与邮箱冲突、服务端分页、列表错误重试、详情与更新失败、键盘焦点，以及浅深主题和视口矩阵下的双卡片布局与局部横向滚动。

本次执行 `pnpm exec playwright test` 时，本机沙箱禁止监听 `127.0.0.1:4173`；申请提升权限因自动审批配额限制未获执行。因此浏览器用例已编写但**尚未在本环境实际运行**，需在允许启动预览服务的环境执行 `pnpm build && pnpm exec playwright test tests/e2e/users.spec.ts tests/e2e/navigation.spec.ts tests/e2e/settings-drawer.spec.ts` 后补充实测结果，不应将本记录视为浏览器验收已通过。

## 边界说明

浏览器自动测试使用隔离接口数据，不访问真实 IAM 读写接口；尚未在真实服务上验证用户创建、资料修改、启停、权限拒绝和服务端唯一约束。页面不提供用户硬删除、凭据管理或平台角色分配入口，这些能力超出本次页面范围。
