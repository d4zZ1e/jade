# Design

## Context

动机见 [proposal.md](proposal.md)。已检查 website 全部现有文件：只有 `.gitkeep`、`openspec/config.yaml` 和规格／归档占位；无 `package.json`、源代码、测试或既有主规格。OpenSpec 使用 `spec-driven`，仓库 Git 根位于父目录 jade，本变更只操作 website。

用户固定 Vue、TypeScript、Pinia、Naive UI。本文按通用单包 Web 应用作默认设计，采用 pnpm、中文界面与静态 SPA；不是发布到 npm 的项目生成器。由于涉及应用入口、依赖、路由、状态和全局主题，创建跨模块技术设计。

## Goals / Non-Goals

**Goals:**

- 用最少的明确分层连接四项指定技术，让后续页面无需重复配置全局设施。
- 用可运行示例展示状态共享、主题管理与异步反馈，关键边界可以确定性测试。
- 使开发环境和质量门禁可复现，视觉规则集中且支持浅深主题。

**Non-Goals:**

- 不引入自建组件框架、全局事件总线、通用 CRUD 引擎或多包构建架构。
- 不提前构建 API 请求层和鉴权协议；本地演示不持久化名称与邮箱。
- 其余产品范围边界见 proposal 的 Impact，不在此重复。

## Decisions

### 1. Vue 3 + Vite + TypeScript 严格模式

使用 Vue SFC、Composition API、`<script setup lang="ts">` 与官方 Vite 插件，应用代码启用 strict，统一 `@/` 源码别名。Vue 官方提供的 Vite 路线与用户的技术选型一致；不需要 SSR 时不增加 Nuxt 的服务端约定。

使用 pnpm 单一锁文件，在 `packageManager` 中固定版本，以 Node 版本文件和 `engines` 声明相容运行环境。实现开始时核对选定 Vite、Vue、Pinia、Naive UI、测试工具的稳定版本及 peer dependencies；记录确定版本，不在规划中声称一个未经安装验证的组合已兼容。禁止在非空目录直接运行会覆盖现有文件的初始化器；可在临时目录生成参考结构，选择性迁入。

构建命令先执行 vue-tsc 类型检查，再执行 Vite build。开发编译不能代替类型检查，这是 Vue 官方 TypeScript 文档明确区分的职责。

### 2. 显式、轻量的目录边界

```text
src/
  main.ts                 # 创建应用、注册 Pinia 与 Router
  App.vue                 # 全局 Provider 和 RouterView
  app/providers/          # Naive UI 配置、消息、对话框、全局样式
  layouts/AppLayout.vue   # 品牌、侧栏、移动导航和主内容
  router/                 # 路由定义、标题、焦点和滚动行为
  views/                  # Home / Examples / Settings / NotFound
  components/examples/    # 状态、表单和表格示例
  stores/                 # appearance 与 counter
  composables/            # 有实际复用需求的逻辑
  config/                 # 类型化环境配置与默认值
  theme/                  # token、Naive UI themeOverrides
  styles/                 # reset、全局布局与焦点样式
  mocks/                  # 确定性的本地异步演示服务
  types/                  # 跨模块使用的类型
tests/
  unit/
  e2e/
```

页面负责组合，状态只存放需要跨页共享的数据，模拟服务负责延迟和演示结果；组件内部保留表单字段与请求状态。相比把所有逻辑写在 App.vue 中，这一结构便于替换示例；相比按大型业务域分包，不会为尚不存在的功能增加层级。仅有真实内容时创建目录。

Naive UI 组件在使用处显式具名导入，先不使用全量注册、自动导入或组件解析插件，减少隐藏依赖与声明文件生成规则。

### 3. 路由与应用外壳

使用 Vue Router 的 HTML5 history，路由组件动态导入，包含 `/`、`/examples`、`/settings` 和 catch-all 404。路由元信息维护标题与导航标签，不从组件内部维护重复菜单状态；以当前路由确定选中项。使用 `import.meta.env.BASE_URL` 构建 history，使构建 base 与路由 base 一致。

布局依据 [设计基线](../../../design-system/jade-scaffold/MASTER.md) 适配侧栏和小屏抽屉。抽屉优先使用 Naive UI 的焦点约束与恢复能力，核对其 Escape 和触发器恢复行为。导航后等待新视图渲染完成，再聚焦 `main` 或页面标题（`tabindex="-1"`）；使用 `preventScroll`，主动导航滚动到顶部，历史导航交由 savedPosition 恢复。初次访问不额外抢夺焦点。

相比 hash 路由，history URL 更清晰，但要求生产静态服务对非资源路径回退到 index.html；README 必须提供配置示例。文档说明子路径部署时同时设置构建 base 与服务器回退路径。

### 4. Provider 与主题状态

应用入口顺序为：创建应用 → 安装 Pinia → 读取并校验主题偏好 → 安装 Router → 挂载。先恢复偏好再首次渲染应用，减少保存主题与默认主题短暂不一致。首个应用挂载前的 HTML 画布不作为完整无闪烁承诺。

Provider 层使用 `NConfigProvider` 的 theme、themeOverrides、`zhCN` 与 `dateZhCN`，并放置 `NGlobalStyle`，下挂 `NMessageProvider`、`NDialogProvider` 与应用内容；浅色 theme 为空，深色使用 `darkTheme`。消息和对话框组合函数只能在 Provider 后代中调用，避免在模块顶层或 Store 中调用导致上下文缺失。

appearance Store 使用 `defineStore` Setup Store，保存 `mode: 'light' | 'dark' | 'system'`，解析出的实际主题为计算值；监听系统媒体查询，在模式为 system 时响应。采用带版本的 `jade-scaffold:appearance:v1` 本地键，仅存模式，并在读取时校验；所有存储访问有异常捕获，非法值统一回退 system，检测能力缺失时实际使用 light。监听在应用生命周期中只注册一次并清理。

相比为整个 Pinia 安装持久化插件，这一局部存储实现更容易限定数据边界和覆盖失败场景。counter Store 跨页共享但不持久化；组件读取 Store 时用 storeToRefs 保持解构后的响应性，动作直接通过 Store 调用。重置计数不重置主题。

### 5. 界面基线与组件示例

视觉依据保存在 `design-system/jade-scaffold/MASTER.md`：采用 ui-ux-pro-max 已确认适用的 Minimalism & Swiss Style，以及针对 Web 的错误摘要、可见焦点和减少动态效果建议。字体使用系统中文与等宽栈，SVG 图标保持一致；暂不新增外部字体与动画依赖。

主题 token 从 `src/theme/` 单一来源映射到 CSS 变量与 Naive UI overrides；浅深主题有分别定义的文本、面板、主色、危险色和焦点色。候选色对已完成静态对比度计算，但实现后须检查 Naive UI 的 hover、pressed、校验态和透明度合成。优先使用原生控件语义，不因使用组件库就省略验证辅助技术行为。

- 首页：技术栈简述、开发命令、示例入口与共享计数。
- 组件示例：计数增加／重置；名称（trim 后 2–40 个 Unicode 字符）与邮箱必填表单；显示名称、状态与更新时间的数据表。
- 表单：使用 Naive UI 的 Form/FormItem/Input 校验，失焦和提交触发；输入具备关联标签及 autocomplete。提交时单错聚焦字段，多错聚焦带字段链接的摘要，保留行内错误。合法提交模拟延迟约 600ms，忙碌时防重，成功后保留输入，显式重置才清空。
- 数据表：有标签的场景选择器切换 normal/empty/error，模拟约 600ms 延迟；error 重试显式改用正常响应，使恢复路径可重复验收。所有场景都在本地运行，表格状态文字不依赖颜色。
- 异步处理：每次加载记录请求序号，只有当前序号可回写；离开页面使旧序号失效并清理定时器／取消待处理操作，表单同样处理离开后的反馈。场景切换和重试不使用随机失败。

相比仅展示组件外观，以上示例可验证完整交互闭环；相比连接公共演示 API，本地模拟不受网络、跨域或第三方可用性影响。

### 6. 工程命令与测试策略

| 命令                                | 职责                        |
| ----------------------------------- | --------------------------- |
| `pnpm dev`                          | 启动 Vite 开发服务          |
| `pnpm typecheck`                    | vue-tsc 检查应用与配置类型  |
| `pnpm lint` / `pnpm lint:fix`       | ESLint 只读检查／显式修复   |
| `pnpm format:check` / `pnpm format` | Prettier 只读检查／格式写入 |
| `pnpm test:unit`                    | Vitest 非交互运行           |
| `pnpm test:e2e`                     | Playwright 运行关键用户路径 |
| `pnpm build`                        | 类型检查成功后输出 dist     |
| `pnpm preview`                      | 本地预览构建产物            |

ESLint 使用 flat config 与 Vue/TypeScript 规则，Prettier 负责格式；忽略构建产物、测试报告及依赖目录。`.env.example` 仅提供 `VITE_APP_TITLE`，类型化读取并对空白值使用默认标题；本轮不增加没有消费者的 API 地址配置。

单测针对主题解析、存储异常与系统监听、计数跨消费者同步、表单边界、重复提交和异步竞态；用 fake timers 控制延迟，不按实现私有函数逐一镜像测试。E2E 使用 Chromium 验证导航直达／404、跨页计数、主题刷新／系统切换、表单纠错／成功和数据失败重试。配置 webServer 启动生产 preview，并包含 375px 与桌面项目；README 说明首次浏览器安装步骤，不把下载隐藏在普通测试命令中。

手工验收覆盖四档视口与横屏、浅深主题、键盘与抽屉焦点、历史滚动恢复、200% 缩放和 reduced-motion。交付时记录实际执行结果，不能用计划中的检查代替实测。

## Risks / Trade-offs

- [依赖版本漂移] → 实现时核对稳定版本和 peer 约束，固定包管理器、Node 与锁文件，并执行干净安装检查。
- [history 部署刷新 404] → 文档提供 SPA 回退与 base 示例，在生产预览中测试页面直接访问。
- [本地存储权限与数据损坏] → 显式校验、捕获读写错误，保证当前会话可用，不保存表单个人信息。
- [组件库默认状态与品牌色冲突] → 保持单一 token 来源，浅深主题分别验收所有实际状态。
- [无真实后端掩盖集成问题] → 明确标注本地模拟；实际请求协议、超时及鉴权由后续独立规格定义。
- [端到端测试需要浏览器二进制] → 文档显式列出准备命令；环境缺失时报告未执行，不能声称通过。

## Migration Plan

1. 在 website 内新增工程文件与应用，保留现有 OpenSpec 与父仓库内容；不修改父目录的其他应用。
2. 安装并锁定兼容依赖，实现四项能力，完成全部验收命令和手工场景。
3. 产出 dist 与部署说明；此变更不自动发布站点或更改生产基础设施。
4. 若需要回退，按最终变更清单撤销本次新增应用与工程配置；无服务端数据迁移。实现验收后另行执行 OpenSpec archive，将增量规格合入主规格。

## References

- [Vue Quick Start](https://vuejs.org/guide/quick-start.html)：官方 Vite 应用起点。
- [Vue TypeScript Overview](https://vuejs.org/guide/typescript/overview.html)：开发编译与类型检查职责。
- [Pinia Defining a Store](https://pinia.vuejs.org/core-concepts/)：Setup Store 与响应式解构。
- [Naive UI Theme Documentation](https://github.com/tusen-ai/naive-ui/blob/main/demo/pages/docs/customize-theme/enUS/index.md)：Config Provider、darkTheme 与全局样式范围。
- [Vite Env Variables and Modes](https://vite.dev/guide/env-and-mode.html)：公开环境变量与 BASE_URL。
