# Design

## Context

本次实现以 `design-system/jade-scaffold/MASTER.md` 为唯一全局设计来源，并遵循 `pages/tenants.md`、`pages/users.md`、`pages/roles.md`、`pages/members.md`、`pages/overview.md`、`pages/login.md` 与 `pages/workspaces.md` 的页面覆盖。

当前应用已经通过 `AppProviders` 统一 Naive UI 主题和中文配置，通过 `src/router/navigation.ts` 的 `workspacePages` 清单派生路由与导航，并在各页面 composable 中管理请求生命周期。本次不改变接口与状态归属，只收敛外观传递、交互反馈和异步展示策略。

## Goals / Non-Goals

**Goals:** 让工作台、登录页与工作空间选择页共享主题模式、配色和圆角；让所有工作空间内容页自动铺满 Content；统一成功反馈为 Naive UI Message；关闭弹窗与抽屉自动聚焦；消除快速异步请求的加载闪现并保留已有数据。

**Non-Goals:** 不新增业务页面、接口、权限码或依赖；不改变认证、令牌刷新、工作空间切换与权限过滤模型；不恢复排序筛选、独立可见标题或已移除页面；不修改 IAM 后端或部署配置。

## Decisions

- **统一外观传递**：`AppProviders` 接收 `dark`、`variant`、`palette` 与 `radius`，同步生成 Naive UI overrides 并写入文档 CSS 变量。应用外壳将当前主题与设置 Store 的配色、圆角传给 Provider，登录页、工作空间选择页和工作台因此使用同一主题来源，不各自维护颜色或圆角常量。
- **路由强制铺满**：`workspacePages` 清单派生的每条业务路由统一写入铺满 Content 的元信息，`AppLayout` 对工作空间业务页使用铺满容器；不再要求页面声明 `fullWidth`。`/forbidden` 与 404 保留基础说明页宽度，登录页与 `/workspaces` 使用独立双栏卡片。
- **共享控件圆角**：顶部搜索框与输入控件统一使用 `--radius-control`，圆角从现有设置 Store 与主题 token 派生，避免搜索框单独写死更大的圆角值。
- **统一 Message 反馈**：`AppProviders` 在根节点提供服务级 `NMessageProvider`（顶部、最多 3 条），`useOperationMessage` 封装 `useMessage` 并在请求成功时调用；页面、登录表单、工作空间切换和退出登录只发送成功通知，不再向容器或弹窗写入成功文字。失败、空状态、校验错误和确认信息继续就地展示。
- **弹窗与抽屉不自动聚焦**：所有 `NModal` 与 `NDrawer` 显式设置 `:auto-focus="false"`，异步详情回填后不调用焦点方法；键盘焦点圈定、Escape 关闭和关闭后的触发入口焦点恢复继续由 Naive UI 与现有逻辑负责，提交校验失败后的显式错误聚焦保持不变。
- **延迟加载与旧数据保留**：`useDelayedLoading` 监听请求忙碌状态，忙碌超过 200ms 才将展示状态置为可见，展示后至少保持 300ms；销毁作用域时清理计时器。列表与总览仅在尚无数据时显示骨架；刷新已有数据时保持当前列表、分页或总览，成功后再替换，失败时保留旧数据并显示 `NAlert` 与重试入口。`aria-busy`、按钮 loading、禁用和防重入仍即时生效。
- **基线审计补齐**：关闭按钮、密码显隐与主导航链接补充 `.control-ripple`；粗指针下关闭按钮、密码显隐和导航目标满足至少 44px；移除侧栏遗留装饰块；工作空间选项保持至少 64px 高度。
- **函数约定**：新增普通命名函数、事件处理器、组合式函数和测试辅助函数均使用 `const` 绑定的箭头函数，并通过 ESLint 检查。
- **依赖与部署**：不新增依赖，不改变环境变量、API 代理、SPA 回退或构建 base。

## Risks / Trade-offs

- [旧数据保留可能让用户短暂看到非最新内容] → 刷新期间保持旧数据并禁用重复刷新，成功后再替换；失败时明确显示错误与重试，切换筛选、分页或租户仍按既有规则取消旧请求。
- [延迟展示可能让用户短时间看不到进度指示] → 延迟窗口约 200ms 且忙碌语义与防重入即时生效；超过阈值后骨架至少保留 300ms，避免闪烁。
- [全局 Message 可能与页面内错误混淆] → Message 只承载操作完成结果，失败、空状态、字段错误、确认提示仍留在原上下文。
- [取消自动聚焦改变原有输入效率] → 显式遵循当前交互要求，保留表单校验后的错误聚焦与完整键盘路径，避免打开弹窗时焦点跳动。
- [主题共享扩大外观设置影响范围] → 主题、配色和圆角统一来自 `tokens.ts` 与设置 Store，浅深主题及对比度由现有单测、Provider 测试和端到端测试覆盖。

## Migration Plan

无需数据迁移。已有合法的主题模式、配色、圆角和布局偏好继续按原存储键恢复。回退时可恢复逐页铺满声明、页面内联成功文案与默认弹窗聚焦，并移除全局 Message Provider 与延迟加载封装；不影响 IAM 接口或会话数据。
