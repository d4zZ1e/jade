# Jade Scaffold

Vue 3 + TypeScript + Pinia + Naive UI + Motion for Vue + xicons 的通用 Web 开发起点。使用 Vite 与 Vue Router，提供中文界面、主题偏好、页面动效和本地交互示例。

## 环境与首次运行

- Node **22.24.0**（受支持范围 `>=22.24.0 <23`），版本文件见 `.nvmrc`。
- pnpm **11.13.0**，版本固定在 `package.json` 的 `packageManager`。
- 使用本机已有的版本管理工具准备环境；项目命令不会安装全局工具。

```bash
pnpm install --frozen-lockfile
pnpm dev
```

在终端显示的本地地址打开应用。开发服务器默认只绑定 `127.0.0.1`，修改页面后自动更新。项目锁定依赖版本并启用严格 peer 检查，请提交依赖修改对应的 `pnpm-lock.yaml`。

## 命令

| 命令                | 用途                              |
| ------------------- | --------------------------------- |
| `pnpm dev`          | 本地开发与热更新                  |
| `pnpm typecheck`    | TypeScript 与 Vue 模板类型检查    |
| `pnpm lint`         | ESLint 只读检查，包含箭头函数约定 |
| `pnpm lint:fix`     | 显式应用 ESLint 可修复项          |
| `pnpm format:check` | Prettier 只读格式检查             |
| `pnpm format`       | 显式写入格式调整                  |
| `pnpm test:unit`    | 非交互运行单测                    |
| `pnpm test:e2e`     | Chromium 桌面与 375px 浏览器测试  |
| `pnpm build`        | 先检查类型，再输出 `dist/`        |
| `pnpm preview`      | 预览生产构建                      |

第一次运行端到端测试前，显式准备浏览器：

```bash
pnpm exec playwright install chromium
pnpm build
pnpm test:e2e
```

测试使用 `http://127.0.0.1:4173`，没有预览服务时自动启动；本地可复用已有服务，复用前务必重新构建。报告在 `playwright-report/`，失败截图和 trace 在 `test-results/`，均不提交到 Git。Linux CI 的系统依赖可按 Playwright 官方说明准备，普通测试命令不隐式下载浏览器。

## 环境配置

复制 `.env.example` 为 `.env.local` 后按需修改：

```dotenv
VITE_APP_TITLE=我的开发工作台
```

标题去除首尾空白，缺失或空白时回退为 `Jade Scaffold`。修改后重启开发服务或重新构建。`VITE_` 配置会暴露给浏览器，不能包含私密凭据；本阶段没有需要配置的后端地址。

## 代码组织与约定

- `src/config/`：类型化环境读取与默认值。
- `src/main.ts`：应用初始化；`src/App.vue`：根组件。
- `src/app/providers/`：Naive UI 全局配置与 Motion 动效提供者；`src/theme/`：蓝白工作台、深色语义 token 与 `motion.ts` 动效 token。
- `src/router/`：路由与导航元信息；`src/layouts/`：响应式应用外壳；`src/views/`：页面。
- `src/stores/`：Pinia 共享状态；`src/components/`：实际复用的界面组件；`src/components/AppIcon.vue`：xicons 图标统一封装；`src/components/motion/`：Motion for Vue 动效组件。
- `tests/unit/`：行为单测；`tests/e2e/`：生产预览的用户路径测试。
- `design-system/jade-scaffold/MASTER.md`：UI 完整基线。
- `openspec/config.yaml`：项目约束与工作流指引。

Vue 使用 `<script setup lang="ts">` 与 Composition API。普通命名函数、回调、Store action 和测试辅助函数使用箭头函数，命名函数以 `const` 绑定：

```ts
const handleClick = (): void => {
  // 操作逻辑
}

export const normalizeName = (value: string): string => value.trim()
```

ESLint 拒绝普通 `function` 声明、表达式、对象方法简写及非 const 绑定的箭头函数。仅对无法等价转换的必要场景，局部禁用相应规则并解释原因。

开发 UI 前读取完整设计基线及存在的页面覆盖，完成后检查浅深主题、响应式布局、键盘焦点与减少动态效果。OpenSpec 变更完成后再按独立指令归档。

## 登录页面

独立登录页位于 `/login`，也可从工作台导航的“登录”进入。桌面显示蓝白双栏卡片，小屏上下堆叠；页面固定蓝白浅色，返回工作台时恢复原主题偏好。页面级布局设计见 [登录页基线](design-system/jade-scaffold/pages/login.md)，全局配色与输入框波纹见 [UI 设计基线](design-system/jade-scaffold/MASTER.md)。

表单仅包含租户、用户名、密码与登录按钮，所有字段必填。密码输入框右侧提供图标按钮切换显示与隐藏，切换不会改变输入值或触发表单提交，登录处理中与输入框同步禁用。租户和用户名提交时去除首尾空白，第三项原样处理。点击登录或按 Enter 后，在校验与本地异步演示期间显示 loading，并同步禁用三个输入、密码切换按钮和登录按钮；重复提交被忽略，校验失败或处理完成后恢复操作。

当前没有连接认证服务：不会发送或保存凭据、创建会话或自动进入已登录页面。完成时明确显示“登录交互已完成，待接入认证服务”。失败时可保留输入重试，离开页面取消未完成处理；浏览器后退再进入不保留上次输入。登录验收见 [登录页验收记录](docs/login-verification.md)。

## 工作台配色与侧栏

工作台浅色与登录页共用同一套蓝白语义色；深色工作台使用深蓝背景和浅蓝主色。`768px` 及以上视口可通过侧栏底部的通栏按钮收起左侧栏，收起后只保留图标并扩展主内容区，鼠标悬停图标显示对应页面名称。桌面侧栏默认 232px、收起后 72px，正文、顶部栏与页脚左对齐并与侧栏保持 24px 紧凑间距；这些尺寸与显示项可在设置抽屉中调整。侧栏内容与正文区均使用 Naive UI `NScrollbar` 独立滚动，滑块颜色随当前主题主色统一；侧栏内容溢出时底部折叠按钮保持可见，正文区顶部栏保持固定，主动导航回到页首，浏览器前进后退恢复对应正文滚动位置。侧栏状态保存在 `jade-scaffold:sidebar:v1`；存储不可用时仅保留当前会话状态。小屏继续使用顶部按钮打开导航抽屉。

所有页面的输入框、按钮与选择控件统一遵循 [UI 设计基线](design-system/jade-scaffold/MASTER.md) 的「控件边框与波纹反馈」状态矩阵：输入框聚焦为 2px 语义色边框加双层波纹；`NButton` 与主题单选卡片保留 2px 焦点外圈并叠加同一波纹；分段单选（`NRadioButton`）保留静态外框与分隔线，聚焦只显示波纹；原生按钮与按钮式链接添加 `.control-ripple`。实现集中在 `src/styles/global.css` 与 `src/theme/tokens.ts`，页面不得复制样式、覆盖控件状态或新增独立色值；完整配色、滚动条与波纹参数以基线为准。

## 页面动效

工作台页面动效统一采用 Motion for Vue（`motion-v` 2.15.0，固定配套 `@vueuse/core` 15.1.0），由 `src/theme/motion.ts` 集中提供动效 token，`AppProviders` 启用，页面只组合 `src/components/motion/` 中的封装组件且不传入自定义参数。完整 token、组件清单、使用约束、减少动态效果与验收标准统一收敛在 [UI 设计基线](design-system/jade-scaffold/MASTER.md) 的「页面动效」；可交互示例位于 `/examples` 的动效面板，实现见 `src/components/examples/MotionExample.vue`。

## 图标

界面图标统一采用 xicons 的 Tabler 线性图标包（`@vicons/tabler` 0.13.0，精确锁版本），通过 `src/components/AppIcon.vue` 按语义名称引用，默认 20px、继承 `currentColor`、装饰性 `aria-hidden`，未命中名称回退 `code`。导航、Header、首页与登录表单不再维护自绘路径；新增或替换图标只更新该封装，不在页面内直接引入图标包。完整约定见 [UI 设计基线](design-system/jade-scaffold/MASTER.md) 的「字体与图标」。

## 设置抽屉

点击工作台顶栏右侧的“设置”打开右侧抽屉；抽屉顶部提供“主题设置”和“框架布局”两个 Tabs，支持键盘左右方向键、Home／End 切换，按 Escape 或关闭按钮退出后焦点返回触发入口。关闭顶栏或隐藏底栏后仍可通过右下角设置入口重新打开抽屉，避免隐藏框架后失去恢复路径。

- 主题设置：`light`／`dark`／`system` 图标式主题模式、6 组 Naive UI 风格预设配色盘，以及 0–20px 圆角 Slider。配色与圆角会同步到 CSS 语义变量、Naive UI overrides 与主要面板／控件。
- 框架布局：顶栏高度与显示、面包屑与图标显示、侧边栏宽度／折叠宽度／折叠后菜单名、底栏显示／固定／高度／版权信息，以及同时作用于页面与设置 Tabs 切换的动画类型（滑动淡入、淡入淡出、缩放淡入、无动画）。
- 所有设置即时作用于当前工作台并保存在 `jade-scaffold:workspace-settings:v1`；损坏或越界数据回退到默认值，存储不可用时仅在当前会话生效。登录页继续使用固定蓝白浅色外观，不受工作台配色与圆角设置影响。

## 主题与全局配置

在工作台设置抽屉或 `/settings` 选择浅色、深色或跟随系统。默认跟随系统，无法检测时回退浅色；浅色工作台与登录页共用蓝白配色，深色工作台使用蓝色主色。主题模式只保存于 `jade-scaffold:appearance:v1`，配色、圆角与布局偏好保存于 `jade-scaffold:workspace-settings:v1`；损坏数据回退默认值，存储受限不影响当前会话。

`src/theme/tokens.ts` 是实际颜色的统一来源，映射到 CSS 语义变量与 Naive UI overrides（含 Input 边框、阴影、Scrollbar 与 Tooltip）；修改主题前对照完整 UI 基线，分别验证浅深主题及 hover、pressed、focus、error 状态。`src/app/providers/AppProviders.vue` 统一中文组件文案、日期、消息与对话框，并提供 `MotionConfig` 与 `LazyMotion`；在后代组件中调用 `useMessage`、`useDialog`。

## 生产预览

```bash
pnpm build
pnpm preview --port 4173
```

预览服务用于本地验收；部署时将 `dist/` 交给静态服务器，不要将开发服务器用作生产服务。

## 新增页面与导航

1. 在 `src/views/` 新增 Vue SFC，使用 `<script setup lang="ts">`。
2. 在 `src/router/index.ts` 的 catch-all 之前添加懒加载路由及 `meta.title`。
3. 需要主导航入口时，在 `src/router/navigation.ts` 添加 path、title、icon 和说明。
4. 对照完整设计基线及存在的页面覆盖，实现并验证直达、刷新、活动导航和键盘焦点。

```ts
// routes 中的一项；页面通过动态导入分割。
{
  path: '/reports',
  component: () => import('@/views/ReportsView.vue'),
  meta: { title: '报告' },
}
```

页面使用一个 h1，外壳已经提供 main，不要嵌套第二个 main。页面标题由路由与应用标题组合。主动导航将主内容聚焦并回到页首，前进后退恢复保存的位置；小屏抽屉可按 Escape 关闭。

## 新增共享状态

在 `src/stores/` 使用 Pinia Setup Store；跨页共享的数据才进入 Store，表单与临时请求状态默认留在组件内。命名函数与 action 使用 const 箭头函数：

```ts
import { ref } from 'vue'
import { defineStore } from 'pinia'

export const useFeatureStore = defineStore('feature', () => {
  const count = ref(0)
  const increment = () => {
    count.value += 1
  }
  return { count, increment }
})
```

组件通过 `storeToRefs(store)` 解构响应式状态，动作通过 `store.increment()` 调用。参考 `src/stores/counter.ts` 及 `src/components/examples/CounterExample.vue`：计数在首页和示例页同步，刷新清零；主题偏好单独保存，不随计数重置。

## 示例复现

所有演示都在浏览器本地运行，延迟固定约 600ms，不需要网络服务，不持久化名称和邮箱。

1. **共享计数**：在 `/examples` 增加两次，切换到首页仍显示 2；重置或刷新清零，已保存主题保持不变。
2. **表单校验**：空表单提交后聚焦错误摘要；填写合法名称与非法邮箱再提交，聚焦邮箱并保留输入。名称去除首尾空白后支持 2–40 个 Unicode 字符，邮箱示例为 `jade@example.com`。
3. **异步提交**：合法提交后显示进行中状态并防重复；成功结果保留输入，显式“重置表单”才清空。离开页面会取消待处理操作，不在其他页显示过期结果。
4. **数据场景**：选择“正常”“空数据”“加载失败”复现对应结果；失败后的“重试”切回正常模拟响应。快速切换场景不会被旧结果覆盖。表格是本地示例记录，不代表真实任务状态。
5. **外观与反馈**：在 `/settings` 选择主题，测试中文消息与对话框。系统模式响应设备外观变化，显式选择不受系统变化影响。

## 静态部署与子路径

使用 HTML5 history；生产服务器须对**非静态资源**的页面请求回退到 `index.html`，否则直接访问 `/examples` 或刷新 `/settings` 会返回服务器 404。以 Nginx 根路径部署为例：

```nginx
server {
    listen 80;
    root /srv/jade/dist;
    index index.html;

    location /assets/ {
        try_files $uri =404;
    }
    location / {
        try_files $uri $uri/ /index.html;
    }
}
```

若部署至 `/jade/`，构建时设置相同 base：

```bash
pnpm build --base=/jade/
pnpm preview --port 4173
```

将产物放在服务器 `/srv/www/jade/` 下，并配置：

```nginx
location /jade/assets/ {
    root /srv/www;
    try_files $uri =404;
}
location /jade/ {
    root /srv/www;
    try_files $uri $uri/ /jade/index.html;
}
```

Router 自动读取 `import.meta.env.BASE_URL`；例如验证 `http://127.0.0.1:4173/jade/settings`。切回根路径测试前重新执行 `pnpm build`。本变更不自动部署或修改生产服务器。

## 验收记录

已执行的工程检查、浏览器行为与 UI 基线验收见 [实施验收记录](docs/verification.md)。OpenSpec 实施进度见 [已归档任务记录](openspec/changes/archive/2026-12-30-bootstrap-vue-typescript-scaffold/tasks.md)。
