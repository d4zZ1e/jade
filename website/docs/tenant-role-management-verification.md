# 租户角色管理验证

## 实现范围

在租户工作空间新增 `/tenant-roles` 角色管理页与“角色管理”导航入口（要求 `iam:role:read`），复用 `/roles` 的铺满双卡片布局、状态筛选、服务端分页、创建／编辑表单、权限树、启停与删除确认弹窗。平台 `/roles` 与租户 `/tenant-roles` 共用 `RolesView`、`RoleForm` 与 `useRoles`，通过 `scope` 隔离接口与文案；租户页面通过 `TenantRolesView` 以 `scope="tenant"` 渲染。

- 新增 `src/api/tenant-roles.ts`，按 IAM 契约接入租户角色与租户权限接口：`GET/POST /api/v1/tenant/roles`、`GET/PATCH/DELETE /api/v1/tenant/roles/{role_id}`、`GET /api/v1/tenant/permissions`（按 `page_size=100` 分页遍历并去重）、`GET/POST /api/v1/tenant/roles/{role_id}/permissions` 与 `DELETE /api/v1/tenant/roles/{role_id}/permissions/{permission_id}`。
- 租户角色响应必须带合法非空 `tenant_id`；租户权限只接受 `scope = tenant` 且 `status = active` 的权限码；角色 ID、权限 ID、权限码、分页与删除空响应均严格校验；错误映射提供租户管理员权限提示、角色不属于当前租户、仍被成员分配、系统角色保护、版本冲突与权限失效说明。
- `useRoles({ scope: 'tenant' })` 复用完整请求生命周期与写入恢复流程：列表状态筛选与分页、创建后一次批量绑定权限、绑定失败整批重试且不重复创建、编辑并行加载详情／权限目录／已绑定权限、按差异批量授予与逐个撤销、清空全部权限、部分失败仅重试剩余步骤、版本冲突刷新与目标同步、请求取消及卸载清理。
- `RoleForm` 在租户作用域下只加载租户权限树，资源分组为 `iam:member`、`iam:permission`、`iam:role`，使用“租户成员”“租户权限”“租户角色”中文资源名与租户权限说明；平台角色原有权限分组与文案保持不变。
- `/tenant-roles` 列出当前租户全部角色（包含系统角色与已停用角色），系统角色保持只读保护；启停与删除确认文案使用当前租户成员语义；无权限、空数据、失败重试与成功反馈与平台角色页一致。
- 更新路由与导航测试、权限导航与工作空间测试，补充租户角色 API、composable、页面单测及桌面／移动端 E2E；同步 README、设计基线、页面覆盖与 OpenSpec 规格。未新增依赖，未修改 IAM 后端。

## 已执行验证

- `./node_modules/.bin/vue-tsc --noEmit -p tsconfig.json`：通过。
- `./node_modules/.bin/eslint . --max-warnings 0`：通过，零警告。
- `./node_modules/.bin/prettier . --check`：通过。
- `./node_modules/.bin/vitest run`：27 个文件、541 项测试通过；新增租户角色 API 契约、composable 生命周期与 `TenantRolesView` 页面测试。
- `./node_modules/.bin/vite build`：通过。
- `openspec validate --specs --strict`：10 项通过、0 失败，包含新增 `spec/tenant-role-management`。
- `git diff --check`：通过。

## 浏览器测试

新增 `tests/e2e/tenant-roles.spec.ts` 4 项（桌面与移动端各 2 项）：

- 租户导航进入 `/tenant-roles`，标题与主内容可访问，列出当前租户全部角色（含系统角色与停用角色），系统角色只读；通过创建弹窗加载租户权限树、勾选权限并批量绑定，校验请求路径与载荷。
- 编辑租户角色，确认已绑定权限回填且只向租户接口同步权限差异（新增授予、移除撤销），不显示平台权限分组。

定向运行 `tenant-roles.spec.ts` 桌面与移动端 4/4 通过；完整运行 `./node_modules/.bin/playwright test -c playwright.local.config.ts` 结果为 189 项通过、1 项失败、6 项跳过。失败项为既有平台角色用例 `tests/e2e/roles.spec.ts:652`“启停版本冲突刷新列表并同步最新状态与版本，可重试成功”：版本冲突后弹窗标题已随最新状态由“停用角色”切换为“启用角色”，既有断言仍按旧弹窗名称查找提示，属该用例既有的时序断言问题，已在 `docs/role-management-verification.md` 记录，与本次路由、scope 隔离及接口选择改动无关；平台角色其余用例均通过。

## 边界说明

浏览器自动测试使用隔离的接口模拟数据，不访问真实 IAM 读写接口；尚未在真实租户令牌环境下联调 `tenant_id` 隔离、租户成员实际分配约束、403 权限拒绝与真实分页数据。成员信息、所属角色查看以及角色分配与取消仍由 `/members` 的“编辑成员”弹窗负责，`/tenant-roles` 只管理当前租户角色定义与角色权限绑定，不提供平台主体角色分配、跨租户操作或成员分配入口。
