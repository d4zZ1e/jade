# 实施验收记录

变更：`bootstrap-vue-typescript-scaffold`。执行日期：2026-12-30。

## 环境

macOS / Apple Silicon，Node 22.24.0，pnpm 11.13.0，Chromium 161.0.8219.4（Playwright 1.66.1）。运行时依赖锁定为 Vue 3.5.48、Vue Router 5.7.7、Pinia 4.1.1、Naive UI 2.45.3；TypeScript 6.0.3 满足 typescript-eslint 的版本约束。

## 已执行的工程检查

| 检查                                | 实际结果                                         |
| ----------------------------------- | ------------------------------------------------ |
| `pnpm install --frozen-lockfile`    | 成功；安装前后锁文件摘要一致，严格 peer 检查通过 |
| `pnpm typecheck`                    | 通过                                             |
| `pnpm lint`                         | 通过，零警告                                     |
| `pnpm format:check`                 | 通过                                             |
| `pnpm test:unit`                    | 7 个测试文件，40 项通过                          |
| `pnpm build`                        | 通过，先执行 vue-tsc，再生成 dist；页面独立分包  |
| `pnpm preview --port 4173`          | 成功启动；全部浏览器测试运行于该生产预览         |
| `pnpm test:e2e`                     | 28 项通过，桌面与 375px Chromium 两个项目        |
| `pnpm dev --port 5173 --strictPort` | 成功启动                                         |

临时引入类型错误后，typecheck 与 build 均以非零退出码报告位置；引入 function 声明与表达式后 lint 拒绝；引入格式错误后 format:check 失败且文件内容未变化。探针文件已清理。

## 已覆盖的行为

- 路由直达、刷新、文档标题、活动导航、404 返回首页，浏览器无未处理错误。
- 375、768、1024、1440px 及 812×375 横屏下的设置页布局无整页横向溢出。
- 键盘跳转主内容、路由主内容焦点、移动抽屉 Escape 关闭与焦点恢复、历史滚动恢复。
- 三种主题、系统实时变化、显式选择不被系统覆盖、刷新恢复、存储拒绝访问与非法值降级。
- 共享计数跨消费者同步、跨页保持、刷新清零、重置不影响主题。
- 名称 trim 后的 1/2/40/41 字符与 Unicode 边界，邮箱校验，错误摘要链接、单字段焦点与输入保留。
- 模拟提交防重复、成功保留输入、显式重置、离开页面清理计时器与过期反馈。
- 数据正常、空、失败、重试恢复、迟到结果不覆盖新场景，以及卸载取消请求。

## 视觉与补充验收

人工查看桌面浅色首页、375px 示例页与稳定深色设置页的浏览器截图，布局与文字层级符合设计基线。使用原生 Chrome 的缩放控制确认 **200%**，检查页面重排、纵向滚动、表单操作与错误摘要焦点；检查后恢复为 100%，关闭本次临时标签页。

补充浏览器检查覆盖浅深两种主题、首页／示例／设置／404 四页及 375×812、768×1024、1024×768、1440×1000、812×375 五档视口，共 40 种组合，均无整页横向溢出。移动数据表保留有名称、可聚焦的局部横向滚动区。

实际渲染色对检查结果：

| 对象                           | 浅色对比度 | 深色对比度 |
| ------------------------------ | ---------- | ---------- |
| 页面标题／页面背景             | 17.06:1    | 19.28:1    |
| 页面辅助正文／页面背景         | 7.24:1     | 7.87:1     |
| 输入文字／面板                 | 17.85:1    | 17.06:1    |
| 行内错误／面板                 | 6.47:1     | 9.41:1     |
| 主按钮及选中分段控件文字／填充 | 7.13:1     | 8.55:1     |
| 占位文字／输入背景             | 7.58:1     | 6.96:1     |
| 非聚焦输入边界／输入背景       | 4.76:1     | 3.75:1     |

主按钮 hover 与 pressed 状态文字均达到 4.5:1。初始版本输入焦点为 2px 实线外圈、2px 间隙；后续统一收敛后，控件默认边框、焦点识别与波纹以 [UI 设计基线](../design-system/jade-scaffold/MASTER.md) 的「控件边框与波纹反馈」状态矩阵为准。减少动态效果开启时，过渡时长不超过 0.01ms，操作和最终反馈仍可用。

检查过程中修正了主题首屏应用时机、画布跨主题过渡、输入焦点外圈，以及组件库深色默认透明边界和选中分段控件配色；通过统一 token 的 overrides 保持对比度，没有在页面散落独立色值。加载状态播报移至忙碌容器之外，避免被 aria-busy 延迟吞掉。

独立构建与开发实例中还验证了：`/jade/settings` 可直达并刷新；`VITE_APP_TITLE` 同时修改品牌和文档标题；源文件修改经 HMR 更新，无需手动刷新，临时修改已恢复。

## 页面动效补充验收（2026-12-30）

本轮新增 Motion for Vue 页面动效，规则已收敛到 [UI 设计基线](../design-system/jade-scaffold/MASTER.md) 的「页面动效」。

- 依赖与接入：`motion-v@2.15.0` 与 peer 依赖 `@vueuse/core@15.1.0` 以精确版本写入 `package.json` 与 `pnpm-lock.yaml`；`AppProviders` 使用 `MotionConfig reducedMotion="user"` 与 `LazyMotion`（`domAnimation`），`RouteTransition` 包裹工作台页面，登录页保持静态。
- 实现范围：`src/theme/motion.ts` 集中动效 token；`src/components/motion/` 提供 `MotionPage`、`MotionReveal`、`MotionStagger`、`MotionStaggerItem`、`MotionCollapse`、`MotionNumber` 与 `MotionSwap`；首页、示例页、数据状态切换和共享计数已接入，`/examples` 增加可交互动效示例面板。
- 基线收敛：页面不再传入局部交错间隔、距离或视口阈值，统一使用 `MotionStagger`、`MotionReveal`、`MotionSwap` 的基线默认值；`motionDistance.xs: 6px` 与 `motionStagger.amount: 0.2` 纳入 UI 设计基线，动效示例说明从 token 生成；README 仅保留摘要并指向 UI 设计基线「页面动效」。
- 收敛复验：基线收敛后重新执行 `pnpm typecheck`、`pnpm lint`、`pnpm format:check`、`pnpm test:unit`（59 项）与 `pnpm build`，全部通过；本机 Chrome 下重跑 `tests/e2e/motion.spec.ts` 与 `tests/e2e/examples.spec.ts`，桌面与移动共 26 项全部通过。
- 工程检查：`pnpm typecheck`、`pnpm lint`、`pnpm format:check` 通过；`pnpm test:unit` 为 9 个测试文件、59 项通过（新增 `tests/unit/motion.test.ts`，共享计数单测等待弹簧收敛）；`pnpm build` 通过，主入口 506.75 kB（gzip 162.61 kB），Vite 对单 chunk 超过 500 kB 给出非阻断建议。
- 浏览器回归：使用本机 Chrome 的临时 Playwright 配置执行完整套件，76 项中 73 项通过、3 项桌面专属用例在 mobile 项目按设计跳过；新增 `tests/e2e/motion.spec.ts` 12 项（桌面与 375px 各 6 项），覆盖页面转场、滚动显现与交错、重播、折叠展开、常用视口无横向溢出、减少动态效果与数字播报。
- 实际动画采样：1440×1000 Chrome 下路由切换采样 44 帧，其中 25 帧处于过渡；旧页透明度 `1 → 0`、上移约 3.5px 后卸载，新页透明度 `0 → 1`、位移 `8 → 0`，约 412ms 完成。重播交错列表时 4 张卡片由透明度 `0`、12px 位移开始，约每 70ms 依次入场，约 556ms 全部落位。折叠展开高度 `0 → 103px`、透明度 `0 → 1`，260ms 完成，`inert` 与 `aria-hidden` 同步切换。
- 移动端修复：新增示例区块曾因 `.stack` 包装层缺少 `min-width: 0` 导致内部滚动区 `scrollWidth` 达到 652px；补充 `.stack > * { min-width: 0 }` 后，375px 下滚动容器与文档均无横向溢出（`scrollWidth === clientWidth`），375／768／1024／1440px 视口测试通过。
- 截图与减少动态效果复核：人工查看桌面首页、桌面动效示例收起／展开态与 375px 动效示例；`reducedMotion: reduce` 下卡片直接为 `opacity: 1`、`transform: none`，折叠在下一帧达到最终高度，计数直接跳到目标值，路由切换后页面直接可见且无位移，桌面与移动项目均通过。

## Header 补充验收（2026-12-30）

- 布局：工作台 Header 左侧为面包屑，中间为预留搜索输入框（`NInput` + 搜索图标 + `⌘` `K` 装饰徽标，14px 圆角浅色底与柔和边框，带全局输入框波纹包装，仅展示、不触发搜索），右侧从左到右依次为设置、语言切换与 `NAvatar` 头像；三个入口仅呈现页面效果，不绑定点击行为。
- 响应式：1440px 下搜索框居中、右侧入口按顺序贴右；1024px 保持完整三栏；768px 隐藏面包屑根节点／分隔线及语言文字，缩紧搜索框与入口；375px Header 分两行，第一行为菜单／面包屑与三个入口，第二行为通栏搜索框，四档视口均无横向溢出。
- 复核：人工查看 1440／768／375px Chrome 截图；新增 `tests/e2e/navigation.spec.ts` 的 Header 用例覆盖桌面与 375px，断言搜索框圆角样式、装饰徽标、波纹、入口顺序及点击按钮不改变 URL；同时修正工作台输入框测试对 `input-ripple-field` 的精确定位，并将减少动态效果折叠断言改为轮询以消除并行压力下的竞态。完整 Playwright 套件 78 项中 75 项通过、3 项按设计在移动项目跳过；搜索框参考图样式调整后复跑 `navigation.spec.ts`，17 项通过、3 项按设计跳过。

## 图标库接入补充验收（2026-12-30）

- 依赖与接入：接入 xicons 的 Tabler Vue 3 包 `@vicons/tabler@0.13.0`，以精确版本写入 `package.json` 与 `pnpm-lock.yaml`；`src/components/AppIcon.vue` 保持 `name`／`size` 接口不变，内部由自绘 `paths` 映射改为组件映射，根节点仍输出单个 `svg` 并透传宽高、`aria-hidden="true"` 与 `focusable="false"`。
- 图标映射：`home → Home`、`examples → Components`、`settings → Settings`、`search → Search`、`language → Language`、`menu → Menu2`、`close → X`、`arrow → ArrowRight`、`sidebarCollapse → LayoutSidebarLeftCollapse`、`sidebarExpand → LayoutSidebarLeftExpand`、`code → Code`、`check → Check`、`jade → Diamond`、`login → Login`、`tenant → Building`、`user → User`、`lock → Lock`；未知名称回退 `Code`。
- 使用范围：导航、工作台 Header、侧栏折叠按钮、首页装饰与操作、登录品牌标识、登录表单前缀和提交按钮统一复用该封装，页面内无直接引入的图标包或剩余自绘功能图标（登录页装饰插画除外）。
- 基线收敛：`design-system/jade-scaffold/MASTER.md`「字体与图标」与 `README.md` 补充 xicons 约定；后续新增或替换图标仅维护 `AppIcon`，不在页面散落图标组件或路径。
- 工程检查：`pnpm typecheck`、`pnpm lint`、`pnpm format:check`、`pnpm test:unit`（9 个测试文件、59 项）与 `pnpm build` 全部通过；检查构建产物确认只打入当前使用的 17 个图标，未使用的 Tabler 图标已被 tree-shake。
- 浏览器回归：使用本机 Chrome 的临时 Playwright 配置运行完整套件，78 项中 75 项通过、3 项桌面专属用例在 mobile 项目按设计跳过；`navigation.spec.ts` 与 `login.spec.ts` 先行复核共 35 项通过、3 项跳过，覆盖侧栏收起图标与 tooltip、Header 图标入口、登录输入框前缀图标垂直中线对齐与移动抽屉。
- 截图复核：人工查看 1440px 浅色首页、Header、侧栏展开／收起／tooltip、示例页、设置页、登录页与 375px 移动抽屉；图标尺寸、线性粗细、品牌宝石标识、表单前缀对齐与蓝白主题一致。

## 能力与实现对应

| 能力                   | 实现位置                                                          | 验证依据                                                                 |
| ---------------------- | ----------------------------------------------------------------- | ------------------------------------------------------------------------ |
| development-workflow   | package.json、Vite／TS／ESLint／Prettier 配置、src/config、README | 配置单测、错误探针、冻结安装、构建与 HMR／标题实例验收                   |
| application-navigation | src/router、src/layouts、AppNavigation、各页面                    | navigation.spec.ts、手工 200% 缩放、视口组合检查                         |
| appearance-preferences | appearance Store、AppProviders、theme、SettingsView               | appearance.test.ts、providers.test.ts、appearance.spec.ts、渲染色对检查  |
| component-examples     | counter Store、components/examples、composables、mocks            | counter／profile-validation／submission／records 单测与 examples.spec.ts |
| page-motion            | src/theme/motion.ts、src/components/motion、RouteTransition       | motion.test.ts、motion.spec.ts、Chrome 动画帧采样与截图复核              |
| icon-system            | src/components/AppIcon.vue、package.json、pnpm-lock.yaml          | AppIcon 映射、构建 tree-shake 检查、typecheck／lint／单测与完整 E2E      |

## 范围与限制

本次源码修改限于 website；没有修改父仓库其他应用，没有发布、提交或自动归档。示例仅使用本地模拟，不表示真实后端集成已验证。

浏览器自动化基于 Chromium；尚未对 Firefox、Safari 或真实移动设备执行兼容性验证。颜色检查针对本项目出现的主要状态，不等同于完整的第三方无障碍认证。Nginx 配置作为文档示例提供，实际执行的是 Vite 生产预览与子路径验证，没有修改生产服务器。
