# 更新日志

## 兼容性说明

- 仅支持 HyperOS（小米 / Redmi），其他系统暂未适配

## v1.11.4（2027-01-02）

#### 修复小窗方向来回旋转与重启守护反向锁定

- 任务栈解析增强：识别小窗任务（`mode=freeform`、配置中的 `mWindowingMode=freeform` 及明显小于全屏的 `taskBounds`），小窗游戏不再被当作全屏前台，避免小窗焦点切换时反复锁定/解锁。
- 修复 `/proc` 直接解锁过于激进：仅当游戏进程优先级掉到后台缓存档（`oom_score_adj >= 700`）或进程消失时快速释放；处于可见/可感知档位（101~699，常见于小窗或悬浮通知）时改为核对任务栈确认，避免小窗来回旋转。
- 重启守护时清掉旧方向锁并强制回正竖屏（`user_rotation=0`、`user-rotation lock 0`）；若当前确认是全屏游戏，立即按配置方向重新锁定，不再等待游戏自行转向或停在旧的反向角度。
- `module.prop` 版本升至 `v1.11.4`（versionCode 11104），`lockd` 版本串与 `update.json` 同步。

## v1.11.3（2027-01-02）

#### 下载提速 + 退出恢复更顺滑

- 更新包下载改为并发抢跑：同时尝试 `gh-proxy.com`、`gh-proxy.org`、`ghproxy.net` 与 GitHub 直连，取最先下载完成且校验通过的镜像；单个慢连接不再拖住整个更新流程，291KB 更新包通常 1~2 秒完成。
- 下载窗口提示增加「自动选择最快镜像」。
- 退出游戏改为直接依据 `/proc` 优先级释放方向锁（连续两轮确认约 150ms），不再额外调用 `dumpsys activity activities`，减少退出延迟与掉帧。
- 退出恢复优先使用原生 `cmd window` 下发 `fixed-to-user-rotation default` 与 `user-rotation lock 0`，不再为两条命令各启动一次 Java VM；设备不支持时自动回退 `wm`。
- `module.prop` 版本升至 `v1.11.3`（versionCode 11103），`lockd` 版本串与 `update.json` 同步。

## v1.11.2（2027-01-02）

#### 退出游戏回正提速，桌面无缝衔接

- 锁定期间轮询间隔 800ms → 120ms，只做极轻量的 `/proc` 优先级读取；检测到游戏进程退到后台后立即核对任务栈，去掉 900ms 确认等待。
- 退出恢复改为并发执行：同时下发 `wm fixed-to-user-rotation default` 与 `wm user-rotation lock 0`，随后并发写回 `user_rotation=0` 和原自动旋转设置，不再按顺序拉起 5 个 Java 命令。
- 退出时不再逐条 `am compat disable` 清理预置（该操作按包生效、不影响其它应用；多款竖屏应用配置时会被拖慢数秒），改在模块禁用/卸载时统一清理。
- 保留 `set-ignore-orientation-request=false` 的既有状态，退出路径省去一条冗余 `wm` 命令。
- `module.prop` 版本升至 `v1.11.2`（versionCode 11102），`lockd` 版本串与 `update.json` 同步。

## v1.11.1（2027-01-02）

#### 修复 CDN 缓存旧版本导致打开不提示更新

- 更新检测原来用 `Promise.any` 取最先返回的镜像；jsDelivr 各节点缓存不同步时，旧缓存（v1.10.2）会抢先返回，被误判为已是最新版本，从而不弹更新门禁。
- 改为并发查询所有镜像 + GitHub Releases API（`releases/latest`），按 `versionCode` 取最高版本，旧缓存节点不再能压住新版本。
- 设置页「检测新版本」复用同一套逻辑，发现新版仍直接强制下载安装并热重载。
- `module.prop` 版本升至 `v1.11.1`（versionCode 11101），`lockd` 版本串与 `update.json` 同步。

## v1.11.0（2027-01-02）

#### 移除锁帧功能，回归纯方向锁定模块

- 彻底删除强锁帧率引擎：全局强制锁帧、按游戏配置帧率、烫死机主模式、SurfaceFlinger 1035/1039 通道、系统刷新率写入与小米 Joyose 云控压制全部移除。
- WebUI 删除「强锁帧率」整块界面、刷新率显示、帧率档位与云控压制开关；首页与诊断包只保留方向锁定相关状态。
- `games.conf` 简化为「包名 方向 用户ID」，旧版带帧率档位的 4 列配置仍可兼容读取，保存时自动转为新格式。
- 升级安装时自动清理旧版遗留：退出 1035 backdoor、按备份还原刷新率设置、恢复 Joyose 并删除旧锁帧数据文件。
- 修复设置页「检测新版本」点击后长时间无反馈的问题：点击后行内立即显示「正在检测新版本…」，检测失败/已是最新在行内给出结果，并缩短网络超时等待；发现新版仍直接强制下载安装并热重载。
- `module.prop` 版本升至 `v1.11.0`（versionCode 11100），`lockd` 版本串与 `update.json` 同步。

## v1.10.2（2027-01-02）

#### 设置页新增「检测新版本」，发现新版直接强制更新

- WebUI 设置页新增「更新 → 检测新版本」入口：点击后立即检查远端版本；发现新版本会直接强制下载、安装最新版并热重载，不提供跳过选项；已是最新版本或检测失败时用提示条反馈结果，不打断当前界面。
- 保留启动时的强制更新门禁；手动检测复用同一套检测/下载/安装/热重载流程。
- `module.prop` 版本升至 `v1.10.2`（versionCode 11002），`lockd` 版本串与 `update.json` 同步。

## v1.10.1（2027-01-02）

#### 修 WebUI 在线更新报 `sh: <stdin>[5]: syntax error: unexpected 'then'`

- `buildDownloadScript` / `buildInstallScript` / 卸载脚本原来把多行 shell 用空格 `join(' ')` 拼成一行，带 `if ...; then` 的语句变成 `... DL=0 if command ...; then`，被 sh 判定语法错误导致「更新失败」。改为按换行 `join('\n')` 拼接，下载与安装脚本均通过 `sh -n` 语法校验。
- 旧版本（≤v1.10.0）的 WebUI 已经内置了这段坏脚本，在线更新无法自举修复：需要先在 KernelSU/Magisk 模块页手动安装一次 v1.10.1 的 zip（自带热重载，会直接生效）；之后 WebUI 内的「立即更新」即可正常下载、安装并热重载。
- `module.prop` 版本升至 `v1.10.1`（versionCode 11001），`lockd` 版本串与 `update.json` 同步。

## v1.10.0（2027-01-02）

#### 强制锁帧重做 + 小米云控压制 + 打游戏轻量化，修开着散热器仍掉帧

- **强制锁帧引擎重做**：
  - SF 1035 backdoor 硬锁显示模式，每 4 秒（diehot 每 1.2 秒）无条件重压；切换档位后约 0.8 秒、之后每 60 秒用一次 `dumpsys SurfaceFlinger` 回读 `activeMode` 核验，被系统/其他工具改回就立刻压回并写日志。
  - 开启时备份并写入 `system peak_refresh_rate / min_refresh_rate / user_refresh_rate`（以及原本存在的 `secure miui_refresh_rate`），关闭、回到桌面、离开游戏、模块被禁用/卸载时先发 `1035 i32 -1` 退出 backdoor 再按备份还原（当前值已被用户手动改过则不覆盖）。
  - per-UID 1039 覆盖跟随前台游戏，切游戏清旧 uid，同一 uid 每 10 秒重压一次防被改写；全局强锁与游戏内锁帧统一走同一套引擎，不再互相清状态。
  - 修正 `service call SurfaceFlinger 1035` 的失败判定，失败日志 30 秒节流。
- **小米云控压制（默认开启）**：强锁/游戏锁帧生效期间执行 `am force-stop` + `pm clear` + `pm disable-user com.xiaomi.joyose`，阻断 Joyose 云控按温度/规则动态降帧；关闭强锁/游戏锁帧、卸载或模块被禁用时自动 `pm enable` 恢复。WebUI「强锁帧率」区新增「小米云控压制」开关（`DATA/.cloud_guard_off`），可随时关闭。
- **修「开着散热器还时不时掉帧」**：减少打游戏期间高频 Java 进程冷启动
  - 亮灭屏判断优先读背光 sysfs，不再高频 `dumpsys power`；
  - 锁定时用 `/proc/<pid>/oom_score_adj` 廉价确认游戏是否仍在前台，任务栈全量核对降为 12 秒兜底，未锁定时用 `/proc` 探测已配置游戏进程出现才查任务栈（15 秒兜底、最小间隔 1 秒）；
  - 方向核验 2.5 秒 → 8 秒（次数同步调整保持约 30 秒确认窗口）；`accelerometer_rotation` 核验 10 秒 → 30 秒；SurfaceFlinger 核验只在切档/60 秒时跑一次；
  - 1035/1039 全部走原生 `service` 二进制，不触发 ART VM 冷启动。
- **WebUI**：强锁帧率说明改为「硬锁显示模式 + 写系统刷新率设置」；烫死模式说明改为每 1.2 秒重压；强锁帧率区新增「小米云控压制」开关行并回读状态。
- **模块简介精简**：`module.prop` 只保留功能名（游戏方向锁定、全局与游戏强锁帧率、小米云控压制、WebUI 管理、看门狗守护、免重启热重载）。
- `uninstall.sh` 增加退出 1035 backdoor、按备份还原刷新率设置、恢复 Joyose；`lockd` 版本串 `v1.10.0`，`module.prop` versionCode 11000，`update.json` 同步。

## v1.9.1（2027-01-02）

#### 安装即生效（免重启）：KernelSU 热安装 + 旧管理器兜底 + 模块简介精简

- **修「装上还是显示要重启」**：v1.9.0 的热重载只能由「已经在跑的新版代码」触发，从旧版（v1.8.0 及更早，或 v1.9.0 首次升级）刷入时没人调用。现在由**新包自己的 `customize.sh`** 在安装时触发，不依赖手机里正在跑的旧版本：
  - **新版 KernelSU（支持热安装）**：`customize.sh` 声明 `MODULE_HOT_INSTALL_REQUEST=true` / `MODULE_HOT_RUN_SCRIPT=hot_reload.sh`，ksud 安装完直接把 `modules_update/axn_lock` 换到 `modules/axn_lock` 并执行 `hot_reload.sh`（新增 restart 模式：停旧 lockd、拉起新 lockd），ksud 输出「Module installed successfully, no reboot required!」。
  - **旧版 KernelSU / Magisk**：`customize.sh` 延迟 2 秒后台执行 `hot_reload.sh`（`AXN_HOT_KEEP_SRC=1` 保留 `modules_update` 目录，不跟 ksud 收尾抢文件），停旧 lockd、覆盖文件、拉起新 lockd；下次开机按正常更新流程再走一遍，无副作用。
  - 首次安装同样免重启直接生效；模块处于禁用（`disable`）或标记卸载（`remove`）时不触发，保持原流程。
- `hot_reload.sh` 支持两种模式：copy（从 `modules_update` 拷贝）与 restart（目录已被管理器换好，只重启 lockd）；两种情况都兼容 `setsid` 缺失（回退 KernelSU busybox / `nohup`），`service.sh` 同样加回退。
- **WebUI 兼容原生热安装**：`hotReloadPending()` 发现 `modules_update` 里的脚本已被 ksud 消费掉时，改为核对 live `module.prop` 版本是否到位，是则直接判定热重载成功并刷新界面，不再误报「重启后生效」。
- **模块简介精简**：`module.prop` 的 `description` 改为一句话只列功能（方向满帧锁定、四种方向、全局强锁帧率、烫死机主不掉帧、WebUI、自动更新、看门狗、免重启热重载），去掉说明性长文。
- `lockd` 版本串同步 `v1.9.1`，`module.prop` versionCode 10901，`update.json` 同步。
- 注意：旧版 WebUI 页面上的「重启手机后生效」是旧页面写死的文案；用 v1.9.1 触发热重载后实际已生效，关掉 WebUI 重新打开即为新版本界面（v1.9.1 起页面本身也会显示「热重载完成」并自动刷新）。

## v1.9.0（2027-01-01）

#### 自动热重载：刷入新版后免重启直接生效

- **新增 `hot_reload.sh`**：把 KernelSU 刷入但还没重启生效的新包（`/data/adb/modules_update/axn_lock`）直接热覆盖到运行中的模块目录 `/data/adb/modules/axn_lock`，停掉旧 `lockd-sup` + `lockd`，跑一遍新版的 `customize.sh`（保留 `games.conf` 等用户配置），再拉起新版 `lockd`，成功后删掉 `modules_update` 目录避免下次开机重复覆盖。脚本先把自己复制到 `/data/local/tmp/axn_hot_reload.sh` 再 `exec`，避免覆盖自身脚本文件。
- **两种自动触发**：
  - 运行中的 `lockd` supervisor 在等待 worker 的 20 秒巡检里检查 `modules_update/axn_lock`，发现 `versionCode` 高于当前版本就自动执行热重载（刷完 zip 不重启，最多 20 秒后新版本生效）；
  - WebUI 打开时若发现 `modules_update` 里有更高版本，自动热重载并刷新界面；「立即更新」安装完成后也直接热重载生效并自动刷新（`location.reload()`），失败才退回原来的「重启后生效」提示。
- 版本号严格递增才触发（热重载后新旧 `versionCode` 相等，新 supervisor 不会自己重载自己）；同一份失败包只尝试一次；热重载失败时保留 `modules_update`，重启后 KernelSU 仍会正常安装。
- `uninstall.sh` 与 WebUI 卸载流程同时清理 `modules_update/axn_lock` 与 `/data/local/tmp/axn_hot_reload.sh`；`customize.sh` 增加 `hot_reload.sh` 执行位，`mkzip.py` / `build.sh` 把它加入必需与可执行文件列表。
- 说明：从 v1.8.0 及更早版本首次升级到本版时，旧版还没有热重载代码，仍需重启一次；此后（v1.9.0 起）的更新全部免重启。旧版刷完 zip 未重启时也可以手动执行一次 `su -c "sh /data/adb/modules_update/axn_lock/hot_reload.sh"` 立即生效。
- `module.prop` 版本升至 `v1.9.0`（versionCode 10900），`update.json` 同步。

## v1.8.0（2027-01-01）

#### 修卡顿/电音、修卸载失败、内置看门狗、去掉「执行」按钮

- **修「打游戏卡、帧率不稳、卡出电音」（xaga 诊断定位）**：旧版主循环 60ms（锁定后 80ms）一轮，每轮 fork `dumpsys activity activities`，锁定时再叠加 `dumpsys power`、`dumpsys window displays`（×2）、`dumpsys SurfaceFlinger` 与 `settings get`（每次 `settings`/`wm` 都要冷启动一次 ART VM），峰值每秒 40+ 条重命令，把 system_server 压到掉帧、音频线程都抢不到调度。现在：
  - 主循环 600ms（未锁定）/ 800ms（锁定）
  - `dumpsys power` 结果缓存 6 秒（锁定时约 5 秒才真跑一次）；灭屏超过 10 秒降频到 2 秒一轮，亮屏后最迟 2 秒内恢复
  - 锁定时 `accelerometer_rotation` 核验节流 10 秒（原来每轮一次 `settings get`）
  - 方向核验 2.5 秒一次，删掉多余的 `front_pkg()` 与第二次 `dumpsys window displays`（角度直接从同一份 dump 解析）
  - 全局强锁：normal 核对 5 秒 / diehot 压一次 2 秒；游戏内锁帧核对 5 秒
  - 锁定时每轮只剩一次 `dumpsys activity activities`
- **Android 13 兼容（锁帧在旧系统上完全无效的根因）**：Android 13 的 `dumpsys SurfaceFlinger` 是 `activeModeId=N` 与 `{id=.., hwcId=.., resolution=.., refreshRate=120.00, ...}`，旧代码只认 Android 14+ 的 `activeMode={id=` / `vsyncRate=`，解析结果全空 → 支持档位为空、锁帧整段跳过、`current_mode_id` 永远 None。现在 `lockd` 与 WebUI（状态页/诊断包）两代格式都认。
- **修 `wm set-ignore-orientation-request reset` 报错（xaga 诊断 rc=255）**：Android 13 只认 true/1/false/0，`reset` 不生效且保留原值；启动探测时设的 `true` 因此留在系统里，导致每次启动后全系统 letterbox。`detect_env` 改为按探测前值写回，`cleanup_stale_lock` / `apply_unlock` / `service.sh` / `uninstall.sh` / WebUI 全部改发 `false`。
- **修 WebUI 卸载失败**：`doUninstall` 把 `MOD=... DATA=... touch ...` 用空格拼成一行，sh 的前缀赋值只对紧跟的那条命令生效，后面的 `$MOD` / `$DATA` 全是空 → `rm -rf $MOD` 变成 `rm -rf`，什么都没删。现在每个赋值单独 `;`、先 `cd /`，先停 supervisor 再停 worker、跑 `uninstall.sh`、兜底复位系统设置，再连续三次 `rm -rf` 删除模块目录 / `modules_update/axn_lock` / 数据目录 / 更新包缓存，删不掉时用 `ksud module uninstall` + `remove` 标记兜底。
- **内置看门狗（删除 watch.sh）**：`lockd` 自身拆成 supervisor（进程名 `lockd-sup`，flock 单实例，`oom_score_adj=-1000`）+ worker（`--worker`）。supervisor 阻塞 `waitpid`，平时 0 轮询 0 CPU；worker 退出 0.5 秒内自动重拉（指数退避至 5 秒），超过 120 秒没写心跳（`.beat` 每 30 秒更新）判定卡死并 kill 重拉；模块被禁用/标记卸载/lockd 被删时两者一起退出。worker 另有独立 flock 兜底单实例。旧 `watch.sh` 的 PID 文件跨重启复用、`sh` 进程易被 LMK 杀等问题一并消失。
- **去掉 KernelSU 模块页「执行」按钮**：删除 `module/action.sh` 及打包/校验脚本里的引用；管理入口只保留 WebUI「打开」按钮。`customize.sh` 与 `module.prop` 文案同步更新。
- WebUI：主页新增「看门狗」状态行；`restartLockdQuiet` 改为先杀 `lockd-sup` 再杀 `lockd`；`loadModuleState` / 诊断包各只 dump 一次 SurfaceFlinger，诊断包新增看门狗 PID 与 SF 档位原始输出。
- `module.prop` 版本升至 `v1.8.0`（versionCode 10800），`update.json` 同步。

## v1.7.0（2026-12-28）

#### 管理界面并入模块 WebUI，彻底去掉 APK；打开即检测更新并强制升级到最新版

- **管理 App 改为模块内置 WebUI**：删除 `module/manager.apk` 与旧管理 App 工程（`app/`），管理界面改为模块自带的 `module/webroot/`（`index.html` / `style.css` / `app.js`），UI 与原管理 App 一致：主页 / 应用 / 日志 / 设置 四个页签与底部毛玻璃导航、设备信息卡、开关、强锁帧率档位、应用筛选搜索、屏幕方向底部弹层、日志与诊断包导出、卸载确认弹窗（15 秒自动取消）、外观设置（主题 / 背景 / 模糊 / 不透明度 / 底部导航毛玻璃）与关于页全部保留。
- **功能保持一致**：方向锁定、退出后保持方向锁定、详细日志、强制锁帧与「烫死机主不掉帧」、games.conf 读写（含全部用户通配展开与原子写入）、重启守护进程、诊断包导出到 Download/HyperAxn、卸载模块等逻辑全部按原 App 移植，通过 KernelSU WebUI 的 root shell 桥（`window.ksu.exec`）执行；应用列表优先使用管理器的 `ksu.pm` 接口（真实应用名、系统标记、分身、`ksu://icon/<包名>` 真实图标），旧管理器无该接口时退回 `pm` 命令。
- **启动方式**：`module/action.sh` 不再安装/拉起 APK，改为直接拉起 KernelSU 管理器的 `WebUIActivity` 打开本模块 WebUI（自动识别 SukiSU Nova / SukiSU Ultra / ReSukiSU / KernelSU / KernelSU Next 的包名与 Activity，失败时回退 `ksu://webui` 深链）；`customize.sh` 不再安装 APK，刷入时自动卸载旧版 `com.Hyper.Axn` 管理 App 并清理旧的 `.manager_apk.md5`。
- **强制更新**：WebUI 每次打开先读取模块 `updateJson` 检查更新（raw.githubusercontent 与多个 jsDelivr 镜像并发请求，失败再用 root shell 的 curl / wget 兜底）。远端 `versionCode` 大于本机时弹出不可跳过的「发现新版本」界面，点击「立即更新」自动下载 zip 并调用 `ksud module install`（Magisk 回退 `magisk --install-module`），安装完成后要求重启手机才能继续；仅当更新检查本身因断网失败时提供「离线继续使用」。
- **打包脚本**：`build.sh` 改为校验 `webroot/index.html`、`app.js`、`style.css` 并用 `node --check` 检查脚本语法，检测到 `manager.apk` 直接拒绝打包；`scripts/gh_push_api.py` 支持同步时删除旧管理端文件（`app/`、`module/manager.apk`）。
- `module.prop` 版本升至 `v1.7.0`（versionCode 10700）。

## v1.6.2（2026-12-26）

#### 管理 App 并回模块包，刷一个 zip 即可

- **管理 App 重新并入模块包**：`module/manager.apk` 为管理 App v1.6.1 原版 APK（未改动任何代码与 UI，签名不变）；`customize.sh` 刷入时通过 `pm install -r` 自动安装，不再需要单独下载安装。
- **新增 `module/action.sh`**：KernelSU 模块详情页的「执行」按钮直接拉起 `com.Hyper.Axn/.MainActivity`，打开后的界面与桌面图标打开管理 App 完全一致；若 App 未安装、或内置 APK 与已安装版本不一致（如模块升级），会先静默安装再启动。
- **移除 `module/webroot/index.html`**：不再提供与 App 不同的模块 WebUI 介绍页，模块页只保留「执行」入口，没有任何单独的 UI。
- **打包脚本适配**：`mkzip.py` / `checkzip.py` 将 `action.sh` 纳入可执行位校验；`build.sh` 校验 `manager.apk` 与 `action.sh`；`release.sh` 不再单独上传 APK（已随模块 zip 一并发布）；`.gitignore` 放行 `module/manager.apk`（其余 apk 仍忽略）。
- `module.prop` 版本升至 `v1.6.2`（versionCode 10602），管理 App 保持 v1.6.1 不变。

## v1.6.1（2026-12-19）

#### 修复与完善（模块 v1.6.1 / 管理 App v1.6.1）

- **`watch.sh`**：检测 `$MODDIR/disable`、`$MODDIR/remove` 与 `lockd` 是否存在，模块被禁用或移除时自动退出并清理 PID 文件；为 `watchdog.log` 增加 512KB 自动截断保护；保留对 `.lock_enabled` 的独立性，确保关闭方向锁时全局强锁帧率仍可工作。
- **`uninstall.sh`**：补充清理 `compat_owned.conf` 中记录的 `am compat` 覆盖项（仍不写 `wm user-rotation lock 0`、使用 `pidof lockd` + `kill -9`）。
- **`lockd-rs/src/main.rs`**：
  - `main_display_dump()` 在无 `Display: mDisplayId=` 段头时回退到全文、空输出返回 `None`。
  - `enforce_rot()` 在 `main_display_dump()` 返回 `None` 时直接跳过本轮，避免拿空串误判 `broken=true` 触发高频 `wm` 重建。
  - `cleanup_stale_lock()` 尊重 `.keep_orient_lock` 开关，不再在启动阶段强行打开用户原本关闭的自动旋转。
  - 启动日志版本与模块统一为 `lockd v1.6.1 (rust)`，并已使用 `aarch64-unknown-linux-musl` 静态链接重新编译。
- **管理 App（`v1.6.1` / `versionCode = 10`）**：
  - 随本版一并打包发布（补齐 `v1.6.0` 未随 Release 上传 APK 的遗漏，包含 `AppState.kt` 并发互斥、`ModuleState.kt` 四方向解析、`Shell.kt` 分块原子写入、`Uninstaller.kt` 退出码校验、`Appearance.kt` 背景图 URI 时间戳刷新、`AppRoot.kt` Snackbar 提示等全部改动）。
  - 修复 `Shell.kt` 中 `writeText()` 临时文件名写死字面量 `$$` 的问题，改为带 PID 与纳秒时间戳的唯一文件名。
  - 修复 `AppRoot.kt` 中 `v1.6.0` 引入的编译报错：`miuix 0.9.5-rc03` 的 `SnackbarHost` 参数名为 `state` 而非 `hostState`。
  - `app/gradle.properties` 移除容器专用的 `/opt/tools/aapt2` 覆盖，原生 Windows / Linux 可直接构建。
- **换行符修复**：将 `module/service.sh`、`module/watch.sh`、`module/uninstall.sh`、`module/module.prop` 统一转为纯 LF，避免 Windows 打包后 Android `/system/bin/sh` 报 `\r` 错误。

## v1.6.0（2026-12-17）

#### 修复「打开游戏一直是竖屏，点两次重启守护才转横屏」

三个独立问题叠在一起，全部真机复现并逐项验证。

**1. 上锁条件里有个永远等不到的死锁**

旧判据是「屏幕到达目标角度才锁，超时后还要求当前与目标同朝向类才锁」。
但 `apply_lock` 锁的是**配置目标值**，根本不会锁错角度，那条「同朝向类」
的限制纯属多余，代价却很致命：屏幕被钉在竖屏（0）而目标是横屏（1）时，
两者不同朝向类，条件永远不成立，lockd 就永远不上锁。

真机日志原样：
```
diag fg=com.tencent.tmgp.cod rot=0 awake=1 locked=0 want=0 fps=0
```
游戏明明在前台，`locked` 一直 0，一条 `locked:` 都不打印，屏幕始终 `ROTATION_0`。

→ 改成等到超时就按配置值直接锁。实测同样的竖屏现场，3 秒内转成 `ROTATION_90`。

**2. `settings put user_rotation` 写完 100~150ms 会被系统写回旧值**

`rebuild_lock` 原来写完 settings 就固定睡 120ms，恰好落在这个窗口里：

| 写入后读取时刻 | `settings get user_rotation` |
|---|---|
| 0 / 50 / 100ms | 1（新值） |
| 150 / 200 / 300 / 500ms | 0（被写回旧值） |

`wm user-rotation lock N` 读到的还是 0，判定不一致就把 `mUserRotation` 归零，
屏幕卡在竖屏。三轮实测每轮都能复现。

→ 改成写完回读校验，不符就重写，最多 4 次，不再靠猜时长。

**3. 残留的 `fixed-to-user-rotation` 没人清**

`LOCK_STALE` 标记是在 fixed 开启**之后**才写的，进程在那几十毫秒里被杀就不会留下标记，
但系统那边 fixed 确实开着、屏幕确实被钉死。旧 `cleanup_stale_lock` 只看标记，
这种残留永远清不掉。

→ 启动时同时检查系统的 `wm fixed-to-user-rotation` 实际值，任一命中就复位。
运行中若检测到「fixed 开着但角度不是目标」，先解除束缚让游戏完成自转再上锁。

#### 另外两个稳定性修复

- **lockd 加单实例互斥**（flock）。App 的「重启守护」是 `pkill` + `setsid`，
  看门狗发现进程没了也会拉一个，两边几乎同时动手就会出现两个 lockd 并存
  （实测抓到 ppid 分别是看门狗与 init 的两个实例）。现在第二个直接退出，
  拿不到锁会重试 6 次 × 300ms，不会让「点一次重启」白点。
- **调试行 `want=` 不再等于 `locked`**：以前 diag 里 `want` 直接复用了 `locked` 的值，
  看着像「目标方向就是 0」，误导排查。现在 `want` 输出真实的 `applied_rot`。

#### 真机回归（Redmi K90，全部通过）

| 场景 | 结果 |
|---|---|
| 冷启动游戏 | 1 秒内 `ROTATION_90` |
| 热启动（后台回游戏） | `ROTATION_90` |
| 切到微信/QQ 再回游戏 | 正确恢复横屏 |
| 残留 fixed 钉死竖屏后开游戏 | 3 秒内恢复横屏 |
| 运行中被强行钉成竖屏 | 13 秒内自愈（enforce_rot 的 10 次判定） |
| kill lockd 让看门狗拉起 | 拉起后正常锁回目标方向 |
| 同时启动两个 lockd | 只有 1 个存活 |

## v1.4.0（2026-12）

#### 最重要的修复：上锁时机（这是抖动的真正根因）

**必须在游戏自己完成第一次「竖屏→横屏」转向之后才上锁。**

在它转完之前锁，会把那一瞬间的竖屏状态钉死，而 `fixed-to-user-rotation`
的设计目的就是「禁止应用自己转」，钉错了就再也转不回来。
用户看到的就是「打开游戏先跳几下，最后卡在竖屏」。

真机对照（同一台机器、同一个游戏、每次彻底复位）：

| 上锁时机 | 锁前角度 | 结果 |
|---|---|---|
| 启动后 0.0s | rot=0 | 失败，卡死竖屏 |
| 启动后 0.2s | rot=0 | 失败，卡死竖屏 |
| 启动后 0.4s | rot=90 | 成功，10 秒稳定 |
| 等游戏自己转到目标角度再锁 | rot=90 | 成功，多次复现都稳定 |

**只差 200ms，一个失败一个成功。** 所以不能靠固定延迟猜时机，
现在改成观察实际角度：`mCurrentRotation == 目标` 时才上锁，最多等 5 秒。
超时也不锁错角度，宁可继续等。

#### 第二个修复：锁完只读，不要反复写

早期把核验间隔压到 200ms 并在角度不符时立刻重发 `wm lock`，
结果 60 秒跳了 100+ 次。同一台机器手工只发一次序列，40 秒纹丝不动。

原因：方向锁定是 `DisplayRotation`（内存角度）、`SettingsProvider`（持久值）、
`RotationButtonController`（监听纠正）三方持续协商的结果，
从命令行每戳一次就触发一串连锁反应。**戳得越勤，跳得越欢。**

现在的策略：每 2 秒只读核验一次；结构坏了连续 2 次才重建；
只是角度偏要连续 10 次（约 20 秒）才重建。

#### 已排除的六个嫌疑（都做过对照实验）

`fixed` 清空状态、重复发 `wm lock`、`acc=0`、compat 覆盖、
锁帧 120Hz、游戏自己写 settings（COD 根本不写）—— 都不是原因。

### 方向锁定不再「玩着玩着翻一下」（本轮核心修复）

真机反复复现后定位到几个互相叠加的原因，全部修掉：

1. **`wm fixed-to-user-rotation enabled` 必须开（最关键）**
   它是唯一能把显示器「钉」在某个方向的手段。只关
   `accelerometer_rotation` 不够——游戏仍会按自己的逻辑（含陀螺仪）
   把画面转走，表现就是「一转手机就翻」。
   v1.3.0 的记忆里早有这条结论（`lockd_rotation_acc_override_rootcause`：
   「加上它之后即使 acc=1 也能稳住横屏，实测 30 秒稳在 ROTATION_90」）。
   本轮一度把它去掉，导致完全锁不住，现已恢复并加固。
2. **`user-rotation lock` 只在方向确实没到位时才发**
   游戏自己声明 `SCREEN_ORIENTATION_LANDSCAPE` 时天然就是 `rot=1`，
   此时无条件 `lock 1` 反而会把它打成竖屏（实测）。
   → 先读实际方向，已经对了就不发。
3. **锁屏后不再被主动放弃**
   灭屏时任务的 `visibleRequested` 会变 `false`，旧逻辑判定「没有前台全屏任务」，
   3 轮后主动 `unlock`；解锁回来屏幕停在竖屏。
   → 灭屏期间保持锁定不动（`on_unknown` 里加 `awake()` 判断）。
4. **降频逻辑导致解锁后迟钝 30 秒**
   `last_awake` 只在亮屏分支更新，一旦进入灭屏降频就再也不更新，
   解锁后要再等满 30 秒才恢复满速轮询。
   → 改成亮屏立即复位、灭屏每 20 轮才多睡一次。
5. **不因 `mRotation` 读数抖动而误纠正**
   `dumpsys window displays` 里 `mRotation=` 会出现多次（主屏 / 虚拟屏 /
   各 DisplayArea），取第一个可能拿到非主屏的值，导致误判「跑偏」并反复重发。
   → 额外用「`mFixedToUserRotation=true` 且 `user_rotation` 等于目标」
   作为已锁住的证据；读主屏方向改用 `mCurrentRotation`。

**实测（Redmi K90，全程不熄屏）**

| 场景 | 结果 |
|---|---|
| 进游戏 | `ROTATION_90` 横屏朝右 |
| **60 秒持续监测（0.5s 采样 120 次）** | **翻转 0 次** |
| 用 `user-rotation lock 3` 强转 | 转不动（`fixed=true` 钉死） |
| 切桌面 → 微信 → 回游戏 | 正确恢复 |
| 下拉 / 收起状态栏 | 不受影响 |

### 不再预置任何游戏

`preset_games.conf` 现在只有说明和注释，安装后 `games.conf` 为**空**，
请在管理 App 的「应用」页自己勾选。以前一打开就是「已配置（33）」的问题没有了。

老用户升级时，lockd 首次启动会剔除一遍「本机没装」的条目（写 `.pruned` 标记，只做一次）。

### 启动时自动清理遗留 compat

v1.3.x 曾把 33 条预置全量写进 `games.conf`，于是给所有包名都开了 compat。
升级后这些残留会污染别的游戏。现在 `prime_compat` **先清后设**：
扫 `dumpsys platform_compat` 里所有 `=true` 的 OVERRIDE_* 项关掉，
再按当前配置重设。实测清了 4 条残留。

### 修复 BOM 导致配置读不到

Windows 编辑器保存时带的 UTF-8 BOM 会让第一行包名前面多一个不可见字符，
整行匹配不上。`load_games` 现在会主动剥掉 BOM。

### 四种屏幕方向（与 Rotation 类应用对齐）

管理 App 的方向选择从原来的「充电口朝左/朝右」两项，扩成四项，配置值直接沿用
Android `Surface.ROTATION_*` 编号，读写和排查都不用换算：

| 值 | 方向 | 说明 |
|---|---|---|
| `0` | 竖屏 | 充电口朝下，正常竖持 |
| `1` | 横屏 | 充电口朝右，正常横持（ROTATION_90） |
| `2` | 反向竖屏 | 充电口朝上，倒着竖持 |
| `3` | 反向横屏 | 充电口朝左，反向横持（ROTATION_270） |

**真机实测结果（Redmi K90 / HyperOS V816）**

| 配置 | 实测 | 说明 |
|---|---|---|
| `0` 竖屏 | `rot=0` PORTRAIT | 通过 compat 实现 |
| `1` 横屏 | `rot=1` LANDSCAPE | 系统默认横屏 |
| `3` 反向横屏 | `rot=3` REVERSE_LANDSCAPE | 稳定 18 秒零翻转 |
| `2` 反向竖屏 | `rot=0`（降级为竖屏） | AOSP 无 per-app 反向竖屏 override |

### 竖屏/横屏走两条互斥路径（关键修复）

实测发现：**compat 与 `wm user-rotation lock` 在竖屏场景下会互相打架**。
只开 compat 能把 COD 强制成竖屏，但紧接着一条 `user-rotation lock` 会把它打回横屏。
所以现在按方向分流：

- **竖屏（0/2）**：纯 compat
  `OVERRIDE_ANY_ORIENTATION` + `OVERRIDE_UNDEFINED_ORIENTATION_TO_PORTRAIT`，
  **不发** `user-rotation lock`
- **横屏（1/3）**：`fixed-to-user-rotation` + `user-rotation lock`，
  其中 `3` 额外加 `OVERRIDE_LANDSCAPE_ORIENTATION_TO_REVERSE_LANDSCAPE` 翻转 180°

`OVERRIDE_ANY_ORIENTATION`（265464455）是关键：没有它，游戏自己声明的
`screenOrientation` 会挡住所有方向替换。

### 安装时只配置本机真装了的游戏

以前把预置 33 条全量写进 `games.conf`，导致一款没装也显示「已配置（33）」。
现在：

- `customize.sh` 刷入时用 `pm list packages` 只保留已装的
- `lockd` 首次启动还会再校一遍（老用户升级二进制不重跑安装脚本），
  剔除后写 `.pruned` 标记，只做一次
- 实测：33 条 → 1 条（本机只有 COD）

### 管理 App v1.5.0

- **首页新增设备信息卡**：品牌机型、系统版本、设备代号、安卓版本/SDK、
  平台与 ABI、ROM 家族，带 ROOT 标记
- **智能诊断包导出**：一次收集设备信息、方向与帧率状态、配置、最近日志，
  末尾自动附「自动诊断」段，把能从数据直接看出的问题写成人话。
  导出到 `Download/HyperAxn/`，报障只发一个文件
- **默认背景改为纯色**：原来默认三分色渐变压住玻璃卡片质感，
  纯色更干净也更省电（可在设置页切回渐变/图片）
- 改游戏方向后自动重启 lockd（compat 只在 lockd 启动时预置）

### lockd 其它

- 新增厂商自动识别（Xiaomi / OPPO / vivo / Samsung / Huawei / AOSP），
  按家族选择 `fixed-to-user-rotation` 的写法
- 启动时探测 `set-ignore-orientation-request` 是否真能改
  （HyperOS 上多数时候是空操作，探测到无效就跳过不浪费命令）
- 新增 1039 per-UID 帧率覆盖通道（`Backdoor={uid, fps}`），与 1035 叠加
- 桌面包名扩充到 9 家（含华为、荣耀、三星）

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
