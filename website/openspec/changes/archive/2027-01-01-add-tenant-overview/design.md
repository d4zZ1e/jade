# Design

## Context

租户总览复用 IAM 的租户域总览接口 `GET /api/v1/tenant/overview`，接口契约见 `../iam/api/openapi.yaml`。接口要求可信租户作用域与 `iam:overview:read` 权限，只返回当前租户 19 个白名单字段，不接受请求参数或请求头覆盖租户。

页面沿用 `design-system/jade-scaffold/MASTER.md` 的语义 token、最大内容宽度、紧凑密度、卡片、状态反馈、浅深主题、减少动态效果与可访问性规则，并以 `design-system/jade-scaffold/pages/overview.md` 记录卡片层级与响应式差异。

## Goals / Non-Goals

**Goals:** 用卡片快速展示当前租户资料与关键指标；严格校验响应并区分加载、错误与空状态；将入口接入权限感知导航并在切换租户时可靠取消旧请求。

**Non-Goals:** 不新增租户编辑、成员列表内嵌、角色列表内嵌、图表库、跨租户汇总或新的 IAM 接口，不修改登录响应模型与权限缓存机制。

## Decisions

- 总览契约集中在 `src/types/overview.ts` 与 `src/api/overview.ts`：`isTenantOverview` 校验 `tenant_id` 为合法 Snowflake 字符串、编码格式、名称长度、状态枚举、可解析时间以及 13 个非负安全整数统计字段；`getTenantOverview` 只请求 `GET /api/v1/tenant/overview`，失败通过 `overviewErrorMessage` 映射为中文说明并保留请求 ID。
- 请求生命周期集中在 `src/composables/useTenantOverview.ts`：每次加载先取消上一个 `AbortController`，加载中清空旧数据与错误；卸载时 dispose 并取消请求，迟到响应不得覆盖当前状态。`WorkspaceOverviewView` 监听当前租户工作空间标识，切换租户时重新加载并取消旧请求。
- 页面模板按加载、错误、数据三态渲染：加载显示骨架卡片与 `role="status"` 播报；错误显示 `NAlert`、中文错误说明与“重试”；成功后显示身份卡、四项指标卡、租户信息卡与快捷入口卡。顶部身份卡提供“刷新”按钮并在请求期间禁用。
- 指标卡和底部信息卡以短标签与数值为主：成员统计展示总数、启用／停用／移除分项与分段条；角色统计展示总数、启用／停用分项、系统／自定义构成与分段条；权限卡展示可用权限数与已授予数；分配卡展示成员角色关联数；租户信息展示字符串 ID、编码、创建时间与最近更新时间。
- 快捷入口复用 `navigationFor('TENANT', auth.permissions)` 并排除当前总览路径，不手写权限判断；权限快照为空时不显示快捷入口卡。页面不堆叠长篇说明文字。
- 导航清单将 `/workspace` 重命名为“租户总览”并声明 `iam:overview:read`。权限快照存在且缺少该权限时隐藏入口并拦截直达，租户首页取首个可访问页面，没有任何可访问页面时进入 `/forbidden`；未下发权限码时保持按范围展示并由后端判定。
- 日期、时间与数字分别使用 `Intl.DateTimeFormat` 与 `Intl.NumberFormat` 格式化；运行时长按天／小时／分钟换算。状态同时提供文字与颜色，分段条带文字分项与数值；快捷入口使用可聚焦的 `RouterLink` 与 `.control-ripple`。
- 所有新增普通命名函数、事件处理器、composable 与测试辅助函数使用 const 箭头函数并通过 ESLint 检查；不新增依赖，不涉及部署、接口代理或环境变量变更。

## Risks / Trade-offs

- [接口新增权限与前端入口耦合] → 总览接口与路由入口都要求 `iam:overview:read`；缺少权限时隐藏导航并进入首个可访问页面或 `/forbidden`，避免展示必然失败的入口。
- [权限快照可能来自旧会话缓存] → 前端仅以当前工作空间缓存的权限码控制入口；重新切换租户或重新登录会从 `switch-tenant` 获取最新权限快照，后端仍需逐请求兜底授权。
- [加载中展示陈旧数据造成误判] → 每次加载清空旧总览并显示骨架，切换租户时取消旧请求，迟到结果不写回。
- [窄屏卡片信息密度] → 指标卡在 1024／600 断点降列，底部信息区在 900 断点单列，租户字段在 600 断点单列，长内容换行且整页不横向溢出。

## Migration Plan

不涉及数据库、环境变量、认证契约或构建 base 变更。部署时继续使用现有 SPA 回退，将 `/workspace` 纳入非静态资源路由回退；回退版本时恢复静态概览页面、导航权限与相关文档／测试即可恢复原行为。
