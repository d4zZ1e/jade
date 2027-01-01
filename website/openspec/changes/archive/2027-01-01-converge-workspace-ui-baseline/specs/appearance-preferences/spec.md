# Spec Delta

## MODIFIED Requirements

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

### Requirement: Workspace information density

工作台 SHALL 使用更小的统一字号、控件和间距以适应管理任务：正文与表格 13px、辅助文字 12px、桌面常规控件 32px、行内操作不小于 24px。粗指针设备 MUST 保留至少 44px 的操作目标；登录页 MUST 保持原有字号、布局与控件高度，同时遵循当前主题、配色与圆角，浅深主题的可读性和焦点不得因密度变化而丢失。

#### Scenario: Desktop workspace

- **WHEN** 用户在桌面查看和操作租户表格
- **THEN** 卡片、工具栏和表格呈现紧凑字号与间距，仍可清晰识别状态和操作

#### Scenario: Touch and login

- **WHEN** 用户使用触屏，或从工作台进入登录页
- **THEN** 触屏操作具有足够点击区域，登录页沿用原有独立双栏卡片和输入样式，并应用当前主题、配色与圆角
