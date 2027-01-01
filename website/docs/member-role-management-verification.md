# 成员角色管理验证

## 实现范围

在租户成员页 `/members` 内新增成员角色查看、分配与取消分配能力，复用 IAM 已有租户域接口，未修改 IAM 后端，也未新增路由、主导航项或依赖。接口按 `../iam/api/openapi.yaml` 接入：

- `GET /api/v1/tenant/members/{member_id}/roles`：读取成员已分配角色，要求 `iam:role:read`，响应不包含分页。
- `GET /api/v1/tenant/roles`：按 `page`、`page_size=100`、`sort=code`、`status=active` 分页遍历当前租户全部 active 角色作为可分配目录，要求 `iam:role:read`。
- `PUT /api/v1/tenant/members/{member_id}/roles/{role_id}`：分配角色，要求 `iam:role:assign`，不发送请求体。
- `DELETE /api/v1/tenant/members/{member_id}/roles/{role_id}`：取消分配角色，要求 `iam:role:assign`，不发送请求体。

实现文件：

- `src/api/member-roles.ts`：请求封装、路径 ID 校验、严格响应校验、分页去重遍历与中文错误映射；复用 `src/api/roles.ts` 导出的 `isRole`。
- `src/composables/useMemberRoles.ts`：弹窗目标、已分配与目录并行加载、可分配过滤、写互斥、乐观更新与刷新、行内确认取消、请求取消与卸载清理。
- `src/components/members/MemberRolesModal.vue`：最大宽度 600px 的 Naive UI 弹窗，包含成员上下文、状态说明、已分配角色区、可分配角色选择与操作区。
- `src/views/MembersView.vue`：按权限快照控制成员行“角色”入口与只读模式，并挂载成员角色弹窗。
- OpenSpec：变更 `add-tenant-member-role-management` 已归档至 `openspec/changes/archive/2027-01-01-add-tenant-member-role-management/`；主规格新增 `openspec/specs/member-role-management/spec.md`，并同步更新 `openspec/specs/member-management/spec.md`。

## 行为说明

- 权限控制：成员页路由仍要求 `iam:member:read`；角色入口与已分配角色查看按当前租户工作空间权限快照中的 `iam:role:read` 控制，分配与取消分配按 `iam:role:assign` 控制。快照缺少 `iam:role:read` 时隐藏入口且不请求角色接口；缺少 `iam:role:assign` 时弹窗只读展示已分配角色与所需权限说明；无权限快照时展示入口与操作，由后端逐请求授权并在 403 时显示中文权限错误。前端不通过用户名、角色名或 Token 内容推断权限。
- 加载与空状态：已分配角色与 active 角色目录各自维护加载中、空、失败说明与重试；目录失败或已分配加载失败均不伪装为空数据。目录仅显示 `status=active` 的租户角色，并按已分配角色 ID 去重过滤，已分配区保留历史上已停用的角色并标注状态。
- 分配与取消：分配只在成员状态为 `active` 且选择未分配角色时可用，成功后先乐观加入已分配列表、清空选择并重新拉取成员角色以对齐服务端顺序；取消分配先在角色行内展开“确认取消分配／取消”确认区，确认前不发送请求，确认成功先移除再刷新。系统角色（`is_system = true`）可正常分配与取消；停用或已移除成员保留查看与取消既有角色能力，但显示不可分配说明且不提供分配控件。
- 并发与失败恢复：列表、目录与写操作使用独立 `AbortController`，关闭弹窗、切换目标或卸载页面时取消未完成请求，并以目标成员 ID、控制器身份与卸载标记阻止旧结果回写。写入期间禁用分配、取消、关闭与重复提交；写入成功与随后刷新失败分开反馈，失败保留选择或确认上下文供重试。`ROLE.ASSIGNMENT_TARGET_INVALID`、`ROLE.NOT_FOUND`、`TENANT.ACCESS_DENIED`、400／403／404／409／422／429／5xx、响应格式异常与网络失败均映射为中文提示并保留请求 ID（如有）。
- 可访问性与响应式：弹窗使用具名 dialog、区域标题、可访问的角色选择控件与行内确认组；支持 Enter 打开、Escape 关闭并恢复触发入口焦点；加载、成功与错误状态包含文字；在浅深主题、减少动态效果及 375 至 1920px 视口与横屏尺寸下，弹窗宽度不超出视口、角色列表内部滚动、页面无横向溢出。
- 边界：不提供租户角色定义的创建、编辑、删除或权限绑定，不提供平台主体角色分配、跨租户操作或独立成员角色页面；不展示全局用户名或邮箱。

## 已执行验证

- `pnpm typecheck`（`vue-tsc --noEmit`）：通过。
- `pnpm lint`（`eslint . --max-warnings 0`）：通过，零警告。
- `pnpm format:check`：通过。
- `pnpm test:unit`（Vitest）：24 个测试文件、525 项测试全部通过。新增 `tests/unit/member-roles-api.test.ts`（18 项）覆盖请求路径与信号、非法 ID 拦截、严格响应校验、分页遍历与去重、PUT／DELETE 无请求体与空成功响应要求、错误码中文映射与请求 ID 保留；新增 `tests/unit/member-roles.test.ts`（10 项）覆盖并行加载、可分配过滤、独立失败重试、切换与关闭取消旧请求、写互斥、乐观更新与刷新、停用／已移除成员限制、分配失败重试、行内确认取消、取消失败重试、刷新失败分离反馈与卸载清理。
- `pnpm build`：通过；Vite 仅保留既有主 chunk 超过 500 kB 的提示。
- `openspec validate --specs --strict`（9 项）与 `openspec validate --archived --strict`（18 项，包含 `2027-01-01-add-tenant-member-role-management`）：通过；归档前活动变更校验 `openspec validate add-tenant-member-role-management --strict` 亦通过。
- `git diff --check`：通过。

## 浏览器测试

本机缺少 Playwright 自带的 Chromium 可执行文件，使用临时 Playwright 配置指定本机 Google Chrome（`channel: 'chrome'`）执行；验证后已删除临时配置。在安装 Playwright 浏览器的环境可直接执行 `pnpm build && pnpm exec playwright test`。

- 成员角色与权限导航定向用例：`pnpm exec playwright test -c playwright.local.config.ts tests/e2e/members.spec.ts tests/e2e/permission-navigation.spec.ts`，桌面与移动两个项目共 35 项通过、1 项按项目设计跳过（移动项目跳过仅由桌面项目覆盖的完整视口矩阵）。
- 完整浏览器回归：`pnpm exec playwright test -c playwright.local.config.ts`，182 项通过、6 项按项目设计跳过、2 项失败。失败项均为既有的 `tests/e2e/roles.spec.ts:652`“启停版本冲突刷新列表并同步最新状态与版本，可重试成功”在桌面与移动项目的时序竞态：版本冲突刷新后弹窗切换为“启用角色”，旧定位器仍按“停用角色”查找提示而超时；本次仅导出 `roles.ts` 的既有 `isRole` 校验函数，未修改角色页或状态切换逻辑，该失败与成员角色改动无关。
- `tests/e2e/members.spec.ts` 新增覆盖：成员角色完整分配与取消闭环（包含 PUT／DELETE 无请求体、系统角色取消、行内确认与取消确认）；停用与已移除成员可查看和取消但不能新增分配；缺少 `iam:role:read` 时隐藏入口且不请求角色接口；仅有 `iam:role:read` 时弹窗只读；无权限快照时展示入口并由后端 403 拒绝；已分配与目录加载失败可分别重试；分配失败保留选择与错误上下文并可重试成功；键盘打开、Escape 关闭与焦点恢复；移动端行内操作触控区域不小于 44px。
- 响应式与主题矩阵覆盖 375×812、768×900、1024×900、1440×1000、1920×1080 与 812×375，浅色与深色主题均启用 `prefers-reduced-motion: reduce`，额外验证 720×500 下添加弹窗，并分别打开成员角色弹窗检查宽度不超出视口、弹窗内容与页面均无横向溢出、整页布局与无运行时页面错误保持通过。

## 边界说明

浏览器自动测试使用隔离的本地会话与模拟接口数据，不访问真实 IAM 读写接口；尚未在真实服务上验证成员角色列表、租户 active 角色目录多页加载、分配、取消分配、系统角色操作、停用／已移除成员限制、非法成员与角色、重复操作幂等、租户访问拒绝与 403 权限拒绝。验证期间未修改 IAM 后端或接口契约。

## 后续调整：成员行编辑入口

成员管理页行内入口由“角色”改为“编辑”，可访问名称改为“编辑成员 <用户 ID>”；弹窗标题与可访问名称改为“编辑成员”，并新增“成员信息”定义列表展示用户 ID、成员 ID、状态、创建时间与更新时间。原“已分配角色”区域更名为“所属角色”，对应加载、空状态、失败与重试文案同步调整；`iam:role:read`／`iam:role:assign` 权限快照控制与 `PUT`／`DELETE` 角色分配、取消分配行为保持不变。

- `./node_modules/.bin/vue-tsc --noEmit -p tsconfig.json`、`./node_modules/.bin/eslint . --max-warnings 0`、`./node_modules/.bin/prettier . --check`：通过。
- `./node_modules/.bin/vitest run`：27 个文件、541 项测试通过。
- `./node_modules/.bin/vite build`：通过。
- `openspec validate --specs --strict`：10 项通过、0 失败。
- 使用本机 Google Chrome 运行 `tests/e2e/members.spec.ts` 与 `tests/e2e/permission-navigation.spec.ts`（桌面与移动项目）：37 项通过、1 项按项目设计跳过（移动项目跳过桌面专属视口矩阵）；覆盖成员信息展示、所属角色加载与编辑、权限隐藏与只读、失败重试、键盘焦点及响应式无横向溢出。
