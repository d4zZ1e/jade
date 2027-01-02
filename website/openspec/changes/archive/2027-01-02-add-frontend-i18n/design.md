# Design

## Context

本设计对应 `proposal.md` 的动机。当前应用基于 Vue 3、TypeScript strict、Pinia、Naive UI 与 Vue Router；界面文案、校验错误和 API 错误说明直接硬编码为中文，Naive UI Provider 固定使用 `zhCN`／`dateZhCN`，日期格式化多处写死 `Intl.DateTimeFormat('zh-CN', ...)`，HTTP 请求固定发送 `Accept-Language: zh-CN`，顶栏语言按钮尚无交互。

UI 实现遵循 `design-system/jade-scaffold/MASTER.md` 的「工作台外壳」「响应式」「交互与可访问性」：顶栏继续按设置、语言、头像顺序排列，移动端维持两行 Header 与既有断点，控件继续使用语义色、统一焦点与波纹规则，切换语言不改变布局、主题或密度。认证页共用 `LoginShell`，不新增工作台外壳。

## Goals / Non-Goals

**Goals:**

- 以无新增依赖的轻量模块提供 `zh-CN` 与 `en-US` 的编译期完整词典、即时响应式翻译和参数插值。
- 语言偏好可恢复、非法值可回退、存储不可用时仅影响持久化，不影响当前会话切换。
- 页面、表单、弹窗、通知、可访问名称、文档元数据、Naive UI 内置语言、日期／数字格式及 API 语言同步当前 locale。
- 表单校验与可控冲突提示在切换语言后即时重译。

**Non-Goals:**

- 不引入 `vue-i18n`、动态加载远程词典、SSR 语言协商、复数规则框架或其他语言。
- 不翻译用户输入、租户名称、用户名、角色名、权限码及服务端返回的业务数据。
- 不在登录页或工作空间选择页新增独立语言切换控件；两者按已保存偏好渲染。
- 不改变 IAM 接口契约、认证模型、主题与布局偏好存储格式或部署方式。

## Decisions

- **轻量模块与状态归属**：在 `src/i18n/index.ts` 维护模块级 `ref<AppLocale>`、`SUPPORTED_LOCALES`、`DEFAULT_LOCALE`、`t`、`setLocale`、`initializeLocale` 与格式化工具。语言是全局运行环境而非业务领域数据，不放入 Pinia，避免 Store 初始化顺序与跨模块依赖；组件通过 `t` 或 `useI18n` 读取响应式状态。词典以 `zh-CN` 导出 `MessageKey`，English 使用 `satisfies Record<MessageKey, string>` 约束键完全一致，避免运行时缺键。
- **切换与持久化**：`setLocale` 校验枚举、更新响应式状态、同步文档元数据并写入 `jade-scaffold:locale:v1`；`initializeLocale` 在 `main.ts` 挂载前读取本地偏好，损坏 JSON、旧格式或不受支持的值回退 `zh-CN`。存储读写异常被捕获，只保留当前会话状态。未采用浏览器语言自动探测，以保持既有默认中文行为并避免测试环境差异。
- **全应用即时更新**：页面文案直接在模板调用 `t`，模块级选项、表格列、分页与下拉项改为 `computed`，不在模块加载时缓存翻译结果。路由 `meta.titleKey` 供标题与面包屑读取；`watch(locale)` 在当前路由上即时刷新 `document.title`，同时更新 `<html lang>` 与 meta description。新开页面直接读取当前状态，不保留旧语言缓存。
- **表单与错误语义化**：表单校验和可预知冲突提示保存 `MessageKey`，在渲染时翻译，因此切换语言后既有错误即时更新；`validate*` 工具仍可返回当前语言文本供非响应式调用。API 错误在失败发生时按当前 locale 映射；已经显示的历史请求错误保持原文，重试或新操作使用新语言。
- **Naive UI 与格式化**：`AppProviders` 用 `computed` 在 `zhCN`／`dateZhCN` 与 `enUS`／`dateEnUS` 间切换，所有组件继续使用统一 Provider。日期、时间与数字统一通过 `formatDate`、`formatDateTime`、`formatNumber` 调用当前 locale 的 `Intl` API，替换写死的 `zh-CN` 格式化调用；默认参数保持原日期显示粒度。
- **接口语言协商**：Axios 请求拦截器在每次请求发送时读取 `locale.value` 写入 `Accept-Language`，不缓存启动时语言。响应错误码映射使用 `t` 生成说明，响应格式校验兼容中英文错误特征；保留现有认证刷新、取消与错误对象结构。
- **顶栏入口与无障碍**：复用现有 `NDropdown` 与账户菜单模式，语言菜单只提供“简体中文”和“English”，显示当前语言标签；菜单项使用 `role="menuitem"`，触发器暴露当前语言与 `aria-haspopup="menu"`，`aria-label`、tooltip、导航名称与纯图标按钮名称跟随当前语言。响应式布局沿用既有 375／768／1024／1440px 规则，不新增布局分支。
- **品牌与装饰文本边界**：产品名、品牌标语、设计性英文眉题（如 `WELCOME BACK`）及 `403`／`404` 状态码装饰按既有视觉基线保持固定原文，不纳入业务词典；其余操作、提示、错误与可访问文案全部走词典。
- **函数约定**：新增和修改的普通命名函数均采用 `const handler = () => {}` 形式，异步函数为 `const load = async () => {}`。

## Risks / Trade-offs

- [双语文案漏译或键漂移] → `satisfies Record<MessageKey, string>` 保证键集合完整，单测比较两词典键；端到端测试覆盖桌面与移动端切换、表格、校验、导航和刷新保持。
- [组件或工具模块缓存翻译结果导致不刷新] → 将选项、列定义与状态标签改为 `computed` 或模板内 `t`；使用 `rg` 审查残留中文与硬编码英文界面文案。
- [已显示的错误未随切换更新] → 表单校验与冲突提示改为语义键并即时重译；历史 API 错误不追溯改写已在规格中明确，重试与新请求使用新语言。
- [语言切换发生在请求途中] → `Accept-Language` 使用发送瞬间的 locale，已发出请求不改变；后续请求与客户端映射使用最新 locale，认证与取消流程不变。
- [英文文案变长影响紧凑布局] → 沿用现有换行、截断与响应式断点，不修改 Header 顺序；以桌面与 375px 移动端端到端用例验证关键入口与表格可识别。
- [本地存储被禁用或保存非法值] → 读写异常捕获并回退 `zh-CN`，当前会话切换继续生效；单元测试覆盖损坏值、非法语言与存储恢复。

## Migration Plan

无需数据库或接口迁移。首次升级且本地无 `jade-scaffold:locale:v1` 时自动使用 `zh-CN`，既有用户界面保持中文；保存过的偏好直接恢复，非法或旧格式值回退中文。主题、布局与认证存储键保持不变。回退时移除 `src/i18n/`、Provider／顶栏接入并将文案恢复为中文即可，新增语言存储键会被旧版本忽略，不影响认证或业务数据。
