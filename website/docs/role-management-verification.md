# 角色管理验证

## 实现范围

新增 `/roles` 角色管理页、`角色管理`导航入口、平台角色 API 封装、请求生命周期 composable、创建／编辑表单与启停／删除确认弹窗。接口按 `../iam/api/openapi.yaml` 接入平台域 `GET/POST /api/v1/platform/roles`、`GET/PATCH/DELETE /api/v1/platform/roles/{role_id}`、`GET /api/v1/platform/permissions`、`GET /api/v1/platform/roles/{role_id}/permissions`、`POST /api/v1/platform/roles/{role_id}/permissions` 与 `DELETE /api/v1/platform/roles/{role_id}/permissions/{permission_id}`，复用现有 Axios、令牌刷新、登录守卫及租户／用户页的紧凑双卡片管理布局，没有新增依赖。页面覆盖状态筛选、服务端分页、创建、编辑权限与资料、启停与删除；系统角色只展示受保护提示，不提供写操作。

- 创建：树视图加载当前账号可访问的平台权限，要求至少选择一项；角色创建成功后以 `permission_codes` 列表一次批量绑定。权限目录加载失败可重试；批量权限绑定失败保留弹窗和待绑定权限，重试整批提交且不重复创建角色。
- 编辑：并行加载最新详情、权限目录与当前已绑定权限，在树视图中回填已绑定勾选，支持增删权限或清空全部权限；保存时先以读取到的 `version` 更新角色资料，再按差异一次批量授予新增权限，并按已绑定 `Permission.id` 逐个撤销移除权限。权限目录或已绑定权限加载中、失败或目录为空时禁止保存；权限同步部分失败时保留弹窗、锁定表单与权限树并提示剩余项数，重试只继续剩余步骤，不重复更新资料或已成功授予／撤销项；关闭未完成同步的弹窗时清空待同步状态、刷新列表并提示角色信息已更新但权限同步尚未完成。编辑弹窗最大宽度与创建弹窗统一为 640px。
- 并发与错误：启停或删除遇 `ROLE.VERSION_CONFLICT` 时保留弹窗，刷新列表后把确认目标同步为最新状态与版本再重试；编辑仅在资料更新阶段按版本冲突提示关闭后重新打开加载最新内容，进入权限同步阶段后不会把权限接口错误误判为资料版本冲突。`PERMISSION.NOT_ASSIGNABLE` 与 `PERMISSION.NOT_FOUND` 提供权限失效说明及刷新重试指引。

## 已执行验证

- `./node_modules/.bin/vue-tsc --noEmit -p tsconfig.json`：通过。
- `./node_modules/.bin/eslint . --max-warnings 0`：通过，零警告。
- `./node_modules/.bin/prettier --check`（本次修改文件）：通过。
- `./node_modules/.bin/vite build`：通过；Vite 构建仅保留既有主 chunk 超过 500 kB 的提示。
- `./node_modules/.bin/vitest run`：18 个文件、409 项通过。角色 API 契约覆盖权限目录分页、已绑定权限查询、批量授权与单个撤销请求及严格响应校验；生命周期 composable 覆盖权限目录与已绑定权限竞态取消、创建后一次批量授权、失败后整批重试、编辑差异授权／撤销、部分失败只重试剩余步骤、不重复更新资料、关闭未完成同步后的列表刷新；表单与视图测试覆盖权限树级联选择、编辑回填与清空权限、必填校验、加载／失败／空状态、待绑定与待同步状态锁定及重试。
- `openspec validate --specs --strict`：7 项通过、0 失败，`spec/role-management` 通过。
- `openspec validate --archived --strict`：13 项通过、0 失败，包含 `2026-12-31-add-role-management`。
- `git diff --check`：通过。

## 浏览器测试

`tests/e2e/roles.spec.ts` 现有 17 项角色用例，补充覆盖编辑弹窗加载已绑定权限并回填勾选、增删权限按差异同步、清空全部权限、已绑定权限加载失败重试、权限同步部分失败后重试只继续剩余步骤且不重复更新资料，以及同步中断后关闭弹窗提示。原有用例覆盖创建时权限树加载、整组/逐项选择与批量权限绑定、创建与编辑、启停与删除完整闭环，权限目录加载失败重试，字段校验与编码冲突保留输入重试，服务端分页、每页数量、状态筛选与筛选内启停，系统角色只读，列表权限错误与空状态，详情与更新失败重试，启停版本冲突后刷新列表并同步目标再重试，删除被占用后解除并重试，键盘开关弹窗与焦点恢复，以及各视口、浅深主题和减少动态效果下的双卡片布局与局部横向滚动。

本机未安装 Playwright Chromium 可执行文件，默认配置的 `playwright test tests/e2e/roles.spec.ts` 无法直接启动浏览器。本次使用临时配置指定本机 Google Chrome 运行：

- 桌面项目：17 项中 16 项通过；全部新增及更新的编辑权限用例通过；既有“启停版本冲突刷新列表并同步最新状态与版本，可重试成功”因弹窗冲突后标题切换为“启用角色”，旧定位器仍按“停用角色”查找提示而未通过；单独复跑结果相同，该用例属既有断言时序问题，与本次权限编辑改动无关。
- 移动项目：17 项中 15 项通过、1 项按项目设计跳过，1 项为上述同一既有“启停版本冲突”用例。
- 需在安装 Playwright 浏览器的环境执行 `pnpm build && pnpm exec playwright test tests/e2e/roles.spec.ts tests/e2e/navigation.spec.ts tests/e2e/settings-drawer.spec.ts` 完成默认浏览器矩阵实测。

## 边界说明

浏览器自动测试使用隔离接口数据，不访问真实 IAM 读写接口；尚未在真实服务上验证角色创建、权限绑定、编辑权限同步、更新、启停、删除、版本冲突、系统角色保护、`ROLE.IN_USE` 占用约束与 403 权限拒绝。本页仅管理平台域角色（`tenant_id` 为 `null`），包含创建时绑定平台权限以及编辑时查看、增删与撤销角色权限，不包含租户作用域角色及成员或平台用户角色分配入口，这些能力超出本次页面范围。
