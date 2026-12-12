# 更新日志

## 兼容性说明

- 仅支持 HyperOS（小米 / Redmi），其他系统暂未适配

## v1.3.0（2026-12）

> 本版是对方向锁定与锁帧的一次真机重测与重写。测试机：Redmi K90（`annibale`），
> HyperOS V816 / Android 17 / OS4.0.7.0.XPKCNXM。以下每条结论都有 `dumpsys` /
> `logcat` 实测依据，不是推测。

### 方向锁定

- **修「锁了不生效」**：`wm set-ignore-orientation-request` 在本机**完全无效**——
  `true` / `1` / `-d 0` / `reset` / `cmd window` 任何写法之后，
  `wm get-ignore-orientation-request` 恒为 `false`，`dumpsys` 里是 `mIgnoreOrientationRequest=null`。
  旧版把它当压住应用方向请求的主力，等于整条锁都没上。
  现在只用它做「尽力而为」，真正的锁走
  `fixed-to-user-rotation enabled_if_no_auto_rotation` + `accelerometer_rotation 0`
  + `wm user-rotation lock N`；该写法失败时自动退回 `enabled`。
- **修「锁住又自己弹回去」**：HyperOS 的 `RotationButtonController` 会在屏幕转过去后
  约 0.4~0.6s 把 `user_rotation` 写回 0（`MiuiRotationLockViolationHistory` 里有明确记录）。
  现在每 300ms 核验一次 `user_rotation` 与 `accelerometer_rotation`，被改回就立刻重写。
- **修「游戏内方向上下颠倒」**：`mProposedRotation` 在本机**常态为 -1**
  （关自动旋转后被冻结，平放也不出值）。旧 `dir_to_rotation` 把 -1 当成「非 3」→
  永远锁 90，用户反过来握就上下颠倒。现在 -1 与越界值一律不采信，
  并优先读 `device_orient` 传感器（type 27，不受 `accelerometer_rotation` 开关影响）。
- **修「配置 270 却被固定在 90」**：这其实是应用自己声明了
  `SCREEN_ORIENTATION_LANDSCAPE`，框架会优先服从应用并同步 `user_rotation`
  （实测 `mFixedToUserRotation=true` 也无法强行锁另一侧）。
  现在先读 `mCurrentAppOrientation` 再决定：应用明确要横屏时跟随它要的那一侧，
  并在日志里说明「应用要求横屏 X，系统拒绝转到 Y；改为跟随应用」，
  不再无限硬拗刷屏。

### 锁帧

- **修「锁帧不硬」的隐藏 bug**：全局强锁与游戏内锁帧原来共用 `force_applied` 一个状态，
  两边每轮互相清零，导致日志在「已关闭 / 120Hz」之间反复刷、
  且节流判断失效（每轮都重新下发 1035）。现在拆成 `force_applied` 与
  `game_fps_applied` 两份独立状态 + 独立节流时刻。
- **游戏内锁帧补上节流**：原来每 80ms 无条件 `service call SurfaceFlinger 1035`，
  实测 30 秒写出 123 行日志。现在 1s 节流，且先核对当前档位再决定是否重发。
- **日志不再被成功命令刷满**：`cmd[rc=0]` 之类成功输出不再写入
  （实测 30 秒 123 行里绝大多数是它），只在非 0 或 spawn 失败时记录。
  同一轮实测日志降到 8 行。
- **`rotate.log` 自动截断**：超过 512KB 保留最近 400 行，避免长期运行涨到几 MB。

### 其它

- 新增手动锁定（`/data/adb/rotate_lock_right/manual_lock`，内容 `1` 或 `3`），
  对所有应用恒锁该方向，优先于游戏配置，供管理 App 的「手动锁定」按钮使用。
- `parse_tasks` 兼容缺 `mode=` 字段的任务行（HyperOS 上部分 Task 不打印 mode，
  旧版会把它判成非全屏 → 前台上不来）。
- 新增 12 个单元测试（含真实 `dumpsys activity activities` 抓包夹具），
  覆盖方向映射、无效持握不采信、`device_orient` 映射、遮挡/小窗/退后台等场景。

## v1.1.2（2026-12）

### 管理 App v1.2.3

- **修纯色背景显示成黑色**：`AppBackground` 的纯色分支直接走了 `else -> Unit`，什么也没画，背景透明后透出窗口底色，看起来就是纯黑
  - 现在纯色模式铺 `MiuixTheme.colorScheme.surface`，浅色下白、深色下黑
  - 图片解码失败时也会落到这个分支，不会再出现纯黑

### 管理 App v1.2.2

- **新增应用搜索**：应用列表页筛选条下方加搜索框，同时匹配应用名与包名（不区分大小写）
  - 已配置与可添加两个列表一起过滤，标题显示「已配置（1 / 2）」这样的筛选比例
  - 用 Compose `BasicTextField` 自绘，不用 miuix `TextField`：后者会把整套文本输入状态框架带进 dex，实测 +340KB，BasicTextField 版只 +295KB
- **修侧滑返回直接退到桌面**：原来整个 App 没有返回键处理，在设置页、应用页滑一下就退出了
  - 加 `BackHandler` 分层：关于页 → 设置页 → 主页，只有在主页才真的退出

- **修卸载后自动旋转没恢复**：`uninstall.sh` 里 `settings put system accelerometer_rotation 1` 后面跟着 `wm user-rotation lock 0`，后者会把 `accelerometer_rotation` 又压回 0（真机实测），结果「模块删了、屏幕还是不转」
  - 现在卸载路径只保留 `wm set-ignore-orientation-request false` + `accelerometer_rotation 1` + `user_rotation 0`
  - `service.sh` 开机复位里的 `wm user-rotation lock 0` 是有意的，保留不动

### 管理 App v1.2.1

- **卸载确认框改为自绘遮罩**：原来用 miuix `OverlayDialog` / `WindowDialog` 在本 App 的 `layerBackdrop` 录制层里弹不出来（点了没反应），改用 Compose 原生 `Box` + `AnimatedVisibility`
  - 保留水滴感缩放入场、点遮罩关闭、15 秒自动取消
  - 包体积反而小了约 32 KB
- 同步删掉卸载兜底逻辑里冲突的 `wm user-rotation lock 0`

## v1.1.1（2026-12）

- **修卸载残留**：`uninstall.sh` 原来用 `pkill -f "$MODDIR/lockd"`，匹配的是完整命令行，会把执行它的 sh 自己一起杀掉，且 lockd 被 init 收养后也匹配不到，表现为「模块删了还在锁屏」
  - 改用 `pidof lockd` + `kill -9` 精确杀，杀完等 0.5s 再恢复旋转设置
  - `service.sh` 开机清残留同样改为 `pkill -x lockd`

### 管理 App v1.2.0

- **新增一键卸载模块**：设置页最底部「卸载」分组，点击后弹出水滴动画确认框
  - 确认框 15 秒不操作自动取消，可点外部或返回关闭
  - 确认后依次：打 remove 标记 → 杀 lockd → 恢复旋转与刷新率 → 删配置目录 → 删模块目录 → 卸载本应用
  - 这个顺序是为了解「删了还在锁」：先停守护进程再改设置，否则 lockd 会把方向压回去
- **低栏固定为悬浮胶囊**：删掉「悬浮低栏」开关与 `floatingBar` 字段，不再保留贴边态代码

## v1.1.0（2026-12）

### 管理 App v1.1.0

- **新增应用列表页**：直接浏览设备已安装应用，带图标、名称、包名，一键加入方向锁定清单
  - 顶部三段筛选：用户应用 / 系统应用 / 全部
  - 已配置区可点开后选择屏幕方向（充电口朝左 / 朝右），或直接移除
- **底部导航栏改为悬浮毛玻璃**：接入 miuix glass，实时采样背后内容做模糊，不再是半透明色块
  - 修悬浮态胶囊下方多留一截空白、看起来没贴底；贴边态改为直角直抵屏幕底边
  - 低栏精简为四项：主页 / 应用 / 日志 / 设置
- 关于页收进设置页作为子页面（底部「其他 → 关于」进入，右上角返回）

## v1.1.0（2026-11）

- **管理 App 移出模块包**：模块从 1.8 MB 降至 211 KB。App 改为从 GitHub Releases 单独下载安装，两者版本号各自独立
- 新增模块更新检测：`module.prop` 加 `updateJson`，KSU / Magisk 管理器会提示新版本（由用户自行决定是否更新）
- 移除刷入时自动安装 App 与开机兜底安装逻辑（不再捆绑 APK）
- WebUI 入口按钮改为智能行为：已装 App 直接打开，未安装则引导到 Releases 下载

### 管理 App v1.0.1

- 修界面内容区整块纯黑：每个页面内层的 `Scaffold` 与 `TopAppBar` 默认底色是深色主题的纯黑，把渐变背景整个盖住；两者改为透明
- 修关于页顶部圆形只画了渐变底、没有图形，显示成空心圆；补上图标
- 修分组小标题叠在渐变上几乎看不清
- 删除零引用图标代码与死代码页面，包体约 2.0 MB

## v1.0.5（2026-11）

- 新增开关：退出游戏后自动开启控制中心「方向锁定」（默认关闭，按需开启）
  - 开启后退出游戏时 `accelerometer_rotation` 置 0，手机不再随手一晃就转屏
  - 开启方式：在 `/data/adb/rotate_lock_right/` 下新建空文件 `.keep_orient_lock`
- 修从状态栏直接进游戏时锁不上：被浮层遮挡的全屏任务按该任务继续判定

## v1.0.4（2026-11）

- 修下拉状态栏 / 来电 / 悬浮通知时屏幕乱转：游戏被系统浮层临时遮挡时（`visible=true` 但 `visibleRequested=false`）保持锁定，不再误判为离开游戏

## v1.0.3（2026-11）

- **lockd 改用 Rust 重写**：修复方向锁定完全失效（旧版所有 `wm`/`settings` 命令返回 -1，屏幕无法锁定）
- 修「还是会自动旋转」：命令全部实际执行生效，`accelerometer_rotation` 能正确置 0
- 修下拉状态栏/收小窗时屏幕乱转：判定锚点由焦点窗口改为主屏最前台全屏任务
- 降低响应延迟：轮询间隔 350ms → 120ms（锁定后 80ms）
- 横屏方向跟随实际持握（mProposedRotation），不再上下颠倒

## v1.0.2（2026-11）

- 更名：模块显示名由 Axn 改为 Hyper Axn（模块 ID `axn_lock`、App 包名 `com.axn.lock`、数据目录不变，已安装版本可直接升级）
- 说明：管理 App 的应用名本次未随改，仍为 Axn（沿用原 APK，功能与签名不变）

## v1.0.1（2026-11）

- 修复偶尔不锁屏：放宽前台识别判定，桌面 / 系统界面 / 小窗状态下不再误判为未知
- 修复启动闪退：去掉与 miuix 0.9.5 包名冲突的 material-kolor 依赖，改用 miuix 自带取色
- 修复游戏内方向上下颠倒：横屏不再写死一侧，跟随传感器判断实际持握方向
- 修复锁住不放手：小窗保持增加超时上限，游戏异常退出后能正常释放

## v1.0.0

- 全新版本重启：模块与管理器版本号归零，从 v1.0.0 重新开始
