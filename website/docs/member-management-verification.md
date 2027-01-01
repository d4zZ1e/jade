# 成员管理验证

## 实现范围

新增 `/members` 租户成员管理页、“成员管理”导航入口、成员 API 封装、请求生命周期 composable、添加成员表单与启停／移除／恢复确认弹窗。接口按 `../iam/api/openapi.yaml` 接入租户域 `GET/POST /api/v1/tenant/members`、`GET/PATCH /api/v1/tenant/members/{member_id}` 与 `POST /api/v1/tenant/members/{member_id}/restore`，复用现有 Axios、令牌刷新、登录守卫、路由权限守卫及租户／用户／角色页的紧凑双卡片管理布局，没有新增依赖，也没有修改 IAM 后端。

- 作用域：页面只管理当前可信租户工作空间的成员，不提供租户选择、路径租户 ID 或请求体 `tenant_id`；列表响应中的成员字段只包含 ID、状态与时间戳，不展示用户名或邮箱。
- 查询：支持全部、已启用、已停用、已移除四态筛选，固定按创建时间倒序，服务端分页默认 20 条，可选 10／20／50／100；切换状态或每页数量回到第一页，页码越界时回退至有效页。
- 添加：只提交规范化后的字符串 Snowflake `user_id`，去除首尾空白后必须为不超过 `9223372036854775807` 的正整数；新成员默认为启用。重复添加（`MEMBER.ALREADY_EXISTS`）与用户不存在（`MEMBER.USER_NOT_FOUND`）显示在用户 ID 字段下方、聚焦字段并保留输入，修正后可重试。
- 状态操作：已启用成员可停用或移除，已停用成员可启用或移除，已移除成员只提供“恢复”。启用／停用／移除调用 `PATCH` 并只提交目标 `status`，恢复显式调用 `/restore` 且不发送请求体；页面不提供硬删除入口。所有写操作使用独立确认弹窗，提交期间禁用重复操作、关闭与输入，取消不发送请求。
- 并发与错误：列表与写入使用独立 `AbortController`，卸载或新请求开始时取消旧请求并阻止旧结果回写，写入共用互斥状态。`MEMBER.INVALID_TRANSITION`、`MEMBER.NOT_FOUND`、`TENANT.ACCESS_DENIED` 与 400／403／404／409／422／429／5xx、网络失败映射为中文提示并保留上下文供重试；写入成功与随后列表刷新失败分开反馈；403 不伪装为空列表。
- 导航与权限：`/members` 仅在租户工作空间展示，导航权限码为 `iam:member:read`，路由使用 `meta.fullWidth: true`。租户概览保持无权限码并排在首位，默认租户首页仍为 `/workspace`；权限码未下发时按范围展示租户入口，下发后缺少读取权限时隐藏入口并将直达访问重定向到 `/workspace`。写权限始终由后端逐请求判定。
- 文档：同步更新 `README.md`、`design-system/jade-scaffold/MASTER.md`、`design-system/jade-scaffold/pages/members.md`、`openspec/config.yaml`、OpenSpec 变更 `add-tenant-member-management`（已归档至 `openspec/changes/archive/2027-01-01-add-tenant-member-management/`）与本文档。

## 已执行验证

- `pnpm typecheck`（`vue-tsc --noEmit`）：通过。
- `pnpm lint`（`eslint . --max-warnings 0`）：通过，零警告。
- `pnpm format:check`（Prettier）：通过。
- `pnpm test:unit`（Vitest）：22 个文件、497 项测试全部通过。新增 `tests/unit/members-api.test.ts` 覆盖成员列表、详情、创建、状态更新与恢复请求路径、请求体、查询参数、边界 ID 校验、严格响应校验、分页与错误码中文映射；`tests/unit/members.test.ts` 覆盖分页筛选、旧请求取消与防回写、写入互斥、创建后回到第一页、冲突状态、确认动作、页码越界回退、成功与刷新失败分离及卸载清理；`tests/unit/member-form.test.ts` 覆盖用户 ID 规范化与 Snowflake 校验、重复与不存在错误的字段级展示和输入保留；`tests/unit/navigation.test.ts` 与 `tests/unit/router-auth.test.ts` 覆盖 `/members` 的租户范围隔离、`iam:member:read` 权限过滤与直达重定向。
- `pnpm build`：通过；Vite 仅保留既有主 chunk 超过 500 kB 的提示。
- `openspec validate --specs --strict`（8 项通过）与 `openspec validate --archived --strict`（17 项通过，包含 `2027-01-01-add-tenant-member-management`）：通过。
- `git diff --check`：通过。

## 浏览器测试

本机缺少 Playwright 自带的 Chromium 可执行文件，默认配置无法直接启动浏览器。本次使用临时 Playwright 配置指定本机已安装的 Google Chrome（`channel: 'chrome'`）执行，验证结束后已删除该临时配置；在安装 Playwright 浏览器的环境可直接执行 `pnpm build && pnpm exec playwright test`。

- 成员与权限导航定向用例：`pnpm exec playwright test -c playwright.local.config.ts tests/e2e/members.spec.ts tests/e2e/permission-navigation.spec.ts`，桌面与移动两个项目共 21 项通过、1 项按项目设计跳过。
- 完整浏览器回归：`pnpm exec playwright test -c playwright.local.config.ts`，169 项通过、6 项跳过（按项目设计）、1 项失败。失败项为既有的 `tests/e2e/roles.spec.ts:652`“启停版本冲突刷新列表并同步最新状态与版本，可重试成功”：版本冲突刷新后弹窗标题切换为“启用角色”，旧定位器仍按“停用角色”查找提示而产生时序竞态；该用例在单独并发重复 3 次时 3 项通过、3 项失败，与本次成员改动无关。其余全部租户、用户、角色、导航、权限导航、工作空间与设置抽屉用例通过。
- `tests/e2e/members.spec.ts` 覆盖：成员导航、添加、启停、移除与恢复完整闭环；用户 ID 校验、重复成员与用户不存在保留输入并修正重试；服务端分页、每页数量、状态筛选与筛选内启停；列表权限错误、重试与空状态区分；成员操作失败保留确认弹窗和上下文并可重试；键盘打开关闭弹窗并恢复焦点；各视口、浅深主题与减少动态效果下保持双卡片布局且无页面溢出。响应式矩阵覆盖 375×812、768×900、1024×900、1440×1000、1920×1080 与 812×375，浅色与深色主题均启用 `prefers-reduced-motion: reduce`，并额外验证 720×500 下添加弹窗不超出视口、无运行时页面错误、桌面密度（主区域 13px、筛选卡不高于 64px、表格行不高于 40px）与具名局部表格横向滚动。
- `tests/e2e/permission-navigation.spec.ts` 补充覆盖：租户空间按 `iam:member:read` 展示或隐藏成员管理入口，并拦截未授权地址重定向至 `/workspace`；租户菜单不因空权限集合隐藏，仍拒绝平台地址。

## 边界说明

浏览器自动测试使用隔离的本地会话与模拟接口数据，不访问真实 IAM 读写接口；尚未在真实服务上验证成员列表、添加、启停、移除、恢复、重复添加、用户不存在、非法状态转换、`MEMBER.NOT_FOUND`、租户访问拒绝与 403 权限拒绝。验证期间未修改 IAM 后端或接口契约。成员页不包含硬删除、成员资料编辑、成员角色分配、跨租户成员管理，也不展示全局用户名或邮箱；添加成员需要租户管理员提供目标用户的全局用户 ID。
