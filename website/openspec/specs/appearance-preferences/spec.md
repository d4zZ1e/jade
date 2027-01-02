# appearance-preferences Specification

## Purpose

为整个应用提供一致且可预测的外观偏好体验，让用户能够选择浅色、深色或跟随系统，并在页面切换、刷新及本地存储不可用时继续获得可读且可操作的界面。

## Requirements

### Requirement: Theme mode selection

应用 SHALL 提供“浅色”“深色”“跟随系统”三个主题选项，默认跟随系统。切换后 MUST 同步更新工作台、登录页与工作空间选择页的背景、正文、导航和组件外观，并明确显示当前选项。访问登录页 MUST 不改变已选择的主题模式，且登录页 MUST 按当前模式（浅色、深色或系统实际结果）呈现。

#### Scenario: Select explicit dark theme

- **WHEN** 用户在租户页的全局设置抽屉选择“深色”
- **THEN** 当前页及切换后的工作台页面使用一致的深色主题，设置中显示“深色”已选中

#### Scenario: Select explicit light theme

- **WHEN** 用户从深色切换到“浅色”
- **THEN** 工作台页面、组件及全局背景同步切换到浅色，无需刷新

#### Scenario: Visit login from dark workspace

- **GIVEN** 用户选择深色主题
- **WHEN** 用户进入登录页后使用浏览器后退返回工作台
- **THEN** 登录页与工作台均使用深色主题，返回后的工作台保持深色，已保存模式未被覆盖

### Requirement: Atomic theme switching

应用在主题实际结果发生变化时 MUST 在同一渲染帧内将页面、工作台外壳、设置抽屉、浮层、文本及全部组件原子切换到目标主题，不得在切换过程中对背景色、文字色、边框或阴影执行跨主题过渡，不得保留旧主题底色或出现旧底色与新主题内容混用的中间帧。快速连续切换 MUST 保持同样的原子性，并在最后一次切换完成后的后续帧恢复常规交互过渡与减少动态效果规则。

#### Scenario: Repeated switching inside open settings drawer

- **WHEN** 用户打开设置抽屉并多次在“浅色”和“深色”之间切换
- **THEN** 页面底色、设置抽屉背景、卡片、标签页与控件文字在每次切换后立即一致地呈现目标主题，不出现白色抽屉闪烁、中间色或跨主题残留

#### Scenario: Rapid consecutive switches

- **GIVEN** 用户已打开设置抽屉
- **WHEN** 用户在上一次切换渲染完成前继续快速切换浅色与深色
- **THEN** 每次可见帧只包含完整的浅色或深色外观，最终稳定在最后一次选择的主题，不残留过渡抑制状态

#### Scenario: Regular interaction transitions remain

- **WHEN** 主题切换完成后的后续帧中，用户悬停、聚焦或操作控件
- **THEN** 普通颜色反馈、抽屉开合与减少动态效果行为保持原有规则

### Requirement: Unified workspace blue-white palette

工作台与登录页 SHALL 共用同一套语义色：默认浅色主题统一使用白色页面背景、白色面板、深蓝正文与蓝色主操作；默认深色主题 MUST 统一使用深蓝背景并延续蓝色主色。设置抽屉 SHALL 提供经典蓝、森屿绿、暮光橙、晨曦红、暮霭紫与湖水青预设；选择预设后工作台、登录页与工作空间选择页的主色家族与焦点色 MUST 同步变化，背景、面板、正文、分隔线与错误语义色保持一致。访问登录页 MUST 不改变工作台主题或配色偏好。

#### Scenario: Compare workspace and login colors

- **GIVEN** 用户使用默认经典蓝配色
- **WHEN** 用户比较浅色工作台与登录页
- **THEN** 工作台页面、侧栏与登录页统一为白色背景，并共享白色面板、深蓝正文、主色、分隔线与焦点色

#### Scenario: Select dark workspace

- **GIVEN** 用户使用默认经典蓝配色
- **WHEN** 用户在工作台选择“深色”
- **THEN** 界面使用深蓝背景与浅蓝主色，同时保持可读的文字和控件对比度

#### Scenario: Apply a preset palette

- **WHEN** 用户在设置抽屉选择“森屿绿”
- **THEN** 当前工作台与登录页的主色、悬停／按下色、主色文字与焦点色同步切换，刷新后保持该配色

### Requirement: Workspace radius customization

设置抽屉 SHALL 提供 0–20px、步长 2px 的圆角 Slider。调整后工作台、登录页与工作空间选择页的控件、面板与卡片 MUST 即时使用新圆角并保存偏好；登录页卡片使用 `--radius-card`，输入框、按钮等控件使用 `--radius-control`。

#### Scenario: Adjust workspace radius

- **WHEN** 用户在设置抽屉把圆角从 8px 调整到 12px
- **THEN** 当前工作台与登录页的按钮、输入框、面板与卡片圆角同步变化，刷新后保持 12px

### Requirement: Workspace animation preference

设置抽屉 SHALL 提供滑动淡入、淡入淡出、缩放淡入与无动画四种过渡类型。所选类型 MUST 同时作用于工作台页面切换与设置抽屉“主题设置／框架布局”Tabs 切换，并即时生效和持久化；启用减少动态效果时 MUST 直接切换而不播放过渡动画。

#### Scenario: Switch settings tabs with the selected animation

- **WHEN** 用户在设置抽屉选择一种动画类型并切换“主题设置”和“框架布局”
- **THEN** 标签内容按所选类型执行滑动淡入、淡入淡出或缩放淡入，刷新后保留该类型

#### Scenario: Disable settings tab animation

- **WHEN** 用户选择“无动画”或启用系统减少动态效果后切换设置 Tabs
- **THEN** 标签内容直接切换到最终状态，不播放位移、缩放或淡入淡出

### Requirement: Unified control outline ripple

工作台与登录页的输入框、按钮与选择控件 MUST 使用同一套全局外框波纹反馈，由统一的 `.control-ripple` 实现与 `control-ripple` 关键帧提供。输入框默认 1px 控件边界，悬停 1px 主色，聚焦 2px 主色并移除 Naive UI 默认焦点阴影与全局偏移外圈；错误字段 MUST 使用 2px 错误语义色。按钮与主题单选卡片 MUST 保留 2px 焦点外圈与 2px 间隙作为持久焦点识别；分段单选（`NRadioButton`） MUST 保留 Naive 默认的 1px 静态外框线与分隔线，聚焦或按压时 MUST NOT 追加焦点外圈或焦点状态边框，并以 `primary` 选中填充表达选中态。

#### Scenario: Workspace form input receives focus

- **WHEN** 用户在浅色工作台的租户创建或编辑表单中聚焦名称输入框
- **THEN** 输入框显示 2px 蓝色实线焦点边框并播放两层向外渐隐的蓝色波纹，不出现全局偏移焦点外圈，布局不位移

#### Scenario: Buttons and radio cards receive focus or press

- **WHEN** 用户聚焦或按下工作台按钮或主题单选卡片
- **THEN** 控件保留 2px 焦点外圈并播放两层向外渐隐的蓝色外框波纹，布局不位移且指针事件不受拦截

#### Scenario: Segmented radio buttons keep static borders and ripple-only focus

- **WHEN** 用户查看、聚焦或选择租户管理页的状态筛选分段单选控件
- **THEN** 静态 1px 外框线与分隔线保持可见，选中项以主色填充显示，聚焦或点击时不出现焦点外圈或额外状态边框，仅叠加两层蓝色外框波纹

### Requirement: Ripple motion and accessibility

所有输入框、按钮与选择控件在获得焦点或按压时 MUST 播放两层渐隐波纹，使用 2px 语义色边框（普通控件主色、错误输入框错误色），约 1.1s 且第二层延迟约 160ms；深色工作台 MUST 使用深色语义色。波纹 MUST 不改变布局、不拦截指针，也不承担唯一焦点识别。减少动态效果启用时 MUST 关闭波纹动画并保留静态焦点边框、焦点外圈或选中填充。

#### Scenario: Error input receives focus in dark workspace

- **GIVEN** 用户处于深色工作台且表单字段校验失败
- **WHEN** 用户聚焦该错误输入框
- **THEN** 边框与两层波纹使用深色主题的错误语义色，正常字段与按钮仍使用深色的浅蓝主色

#### Scenario: Reduced motion control focus

- **GIVEN** 用户启用减少动态效果
- **WHEN** 用户聚焦或按下任一页面的输入框、按钮或选择控件
- **THEN** 波纹不播放扩散动画，静态焦点边框、焦点外圈或分段单选选中填充保持可见

### Requirement: System appearance tracking

选择“跟随系统”时，应用 MUST 根据系统配色偏好确定工作台、登录页与工作空间选择页的实际主题并响应系统变化；用户显式选择主题时 MUST 不被系统变化覆盖。不支持系统偏好检测时 MUST 回退为浅色。系统配色变化 MUST 同步作用于工作台与登录页；返回工作台时使用最新的系统主题。

#### Scenario: System changes while following

- **GIVEN** 当前模式为“跟随系统”
- **WHEN** 系统由浅色切换为深色
- **THEN** 工作台自动切换为深色，已选模式仍为“跟随系统”

#### Scenario: Explicit choice survives system changes

- **GIVEN** 用户显式选择“浅色”
- **WHEN** 系统切换为深色
- **THEN** 应用保持浅色

#### Scenario: System changes while viewing login

- **GIVEN** 用户选择“跟随系统”且正在登录页
- **WHEN** 系统由浅色切换为深色，随后用户返回工作台
- **THEN** 登录页与工作台均使用最新系统偏好的深色

### Requirement: Persisted preference with safe fallback

应用 MUST 尝试在本地保存主题模式，并在刷新时恢复合法值；工作台、登录页与工作空间选择页均遵循该模式。缺失、损坏或非法存储值 MUST 回退为“跟随系统”；存储读取或写入失败 MUST 不阻止页面启动和当前会话中的主题切换。访问或刷新登录页 MUST 不重写原主题偏好。配色、圆角与工作台布局偏好 SHALL 独立保存并执行字段级校验，越界数值 MUST 钳制到支持范围，损坏或存储失败 MUST 回退默认值或维持当前会话可用。

#### Scenario: Restore saved mode

- **GIVEN** 用户成功保存了“深色”模式
- **WHEN** 用户刷新或重新打开工作台
- **THEN** 页面首个可见应用界面使用深色，设置显示“深色”

#### Scenario: Invalid stored value

- **WHEN** 本地保存的主题值无法解析或不属于支持的三个选项
- **THEN** 应用正常启动并使用“跟随系统”，不显示破损页面

#### Scenario: Storage access denied

- **GIVEN** 浏览器拒绝本地存储访问
- **WHEN** 用户打开应用并选择其他主题
- **THEN** 应用可正常使用，新主题在当前会话内生效，刷新后允许回退为默认模式

#### Scenario: Reload login with a saved dark preference

- **GIVEN** 本地保存了深色模式
- **WHEN** 用户直接访问并刷新登录页
- **THEN** 登录页首个可见界面使用深色，保存的深色模式不变，返回工作台时仍使用深色

#### Scenario: Invalid workspace settings

- **WHEN** 本地布局设置包含未知配色、非法动画类型或越界尺寸
- **THEN** 非法字段回退默认值，合法字段保留，界面正常启动且不出现破损布局

### Requirement: Localized global component feedback

应用 SHALL 使用当前语言的组件内置文案、日期本地化与操作反馈，默认显示简体中文并在切换语言后立即更新；反馈 MUST 继承当前主题。消息和对话框演示入口 MUST 移除。

#### Scenario: Form completion feedback

- **WHEN** 用户在租户管理执行创建、编辑或启停
- **THEN** 显示当前语言对应的反馈，样式遵循当前浅色或深色主题

### Requirement: Accessible visual states

应用 MUST 在浅深主题中分别保证普通正文对比度至少 4.5:1，大号文本和有意义的非文本控件至少 3:1；焦点及错误不能仅靠颜色表达。用户启用减少动态效果时 MUST 移除非必要动画。

#### Scenario: Keyboard and error states in both themes

- **WHEN** 用户分别在浅色和深色主题中通过键盘操作并触发表单错误
- **THEN** 焦点清晰可见，错误带有文字提示，正文与控件满足相应对比度

#### Scenario: Reduced motion preference

- **WHEN** 用户启用系统的减少动态效果偏好
- **THEN** 非必要过渡与入场动画被移除，操作反馈及最终状态仍完整可见

### Requirement: Workspace information density

工作台 SHALL 使用更小的统一字号、控件和间距以适应管理任务：正文与表格 13px、辅助文字 12px、桌面常规控件 32px、行内操作不小于 24px。粗指针设备 MUST 保留至少 44px 的操作目标；登录页 MUST 保持原有字号、布局与控件高度，同时遵循当前主题、配色与圆角，浅深主题的可读性和焦点不得因密度变化而丢失。

#### Scenario: Desktop workspace

- **WHEN** 用户在桌面查看和操作租户表格
- **THEN** 卡片、工具栏和表格呈现紧凑字号与间距，仍可清晰识别状态和操作

#### Scenario: Touch and login

- **WHEN** 用户使用触屏，或从工作台进入登录页
- **THEN** 触屏操作具有足够点击区域，登录页沿用原有独立双栏卡片和输入样式，并应用当前主题、配色与圆角
