# UI 基线收敛验收

本文记录本次将工作台、登录页与工作空间选择页收敛到 [UI 设计基线](../design-system/jade-scaffold/MASTER.md) 后的实际验证结果；历史验收文档与归档变更继续保留当时记录。

## 实现范围

- 所有工作空间内容页由 `workspacePages` 派生路由统一强制铺满 Content，不再依赖逐页 `fullWidth` 开关；`/forbidden` 与 404 保留基础说明页宽度，登录页与 `/workspaces` 使用独立双栏卡片。
- 主题模式、配色预设与圆角由设置 Store 和 `src/theme/tokens.ts` 统一提供给 `AppProviders`，工作台、登录页与工作空间选择页同步生效并沿用原有持久化规则。
- 顶部搜索框使用共享 `--radius-control` 圆角；关闭按钮、密码显隐与主导航链接补充 `.control-ripple`，粗指针下关闭按钮、密码显隐与导航目标满足至少 44px，工作空间选项保持至少 64px 高度，遗留侧栏装饰块已移除。
- 全局 `NMessageProvider` 统一承载操作完成通知；列表刷新与重试、创建、编辑、启停、删除、成员角色分配与取消、登录、进入或切换工作空间及退出登录成功后显示 Naive UI Message，不再向页面容器、弹窗或表单写入成功文字。加载、空状态、错误、校验与确认信息仍就地展示。
- 弹窗与抽屉使用 `:auto-focus="false"`，异步详情就绪后不再手动聚焦；关闭后仍恢复触发入口焦点，显式表单校验错误聚焦保持不变。
- `useDelayedLoading` 在忙碌超过 200ms 后展示加载态，展示后至少保留 300ms；刷新已有列表或总览时保留旧数据，无数据时才显示骨架，刷新失败在旧数据上方显示错误与重试入口。`aria-busy`、按钮 loading、禁用与防重入保持即时生效。

## 自动检查

- `node_modules/.bin/vue-tsc --noEmit -p tsconfig.json`：通过。
- `node_modules/.bin/eslint . --max-warnings 0`：通过。
- Prettier 格式检查：通过。
- `node_modules/.bin/vitest run`：31 个测试文件、583 项通过。
- `node_modules/.bin/vite build`：通过；保留了既有的主 chunk 超过 500 kB 非阻断提示。
- 使用本机 Chrome 和临时 Playwright 配置执行完整端到端回归：202 项通过、6 项按设备适用范围跳过；补充最终回归断言后执行相关端到端用例：77 项通过、3 项跳过。临时配置与测试产物已清理。
- `openspec validate --specs --strict` 与 `openspec validate --archived --strict`：全部通过；本轮变更已归档到 `openspec/changes/archive/2027-01-01-converge-workspace-ui-baseline/`。
- `git diff --check`：通过。

## 覆盖范围与限制

端到端断言覆盖共享主题、配色与圆角、工作空间选择页与登录页外观一致、工作空间内容铺满、搜索框圆角、Message 成功反馈、刷新时保留旧表格与旧总览、失败保留数据与重试、弹窗与抽屉不自动聚焦、触屏目标、键盘路径与响应式布局。

浏览器测试使用隔离接口数据，未对真实 IAM 执行写操作；本次未执行生产部署，浏览器验收仅使用本机 Chrome。构建提示属于既有体积警告，不影响产物生成。
