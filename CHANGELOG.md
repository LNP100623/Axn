# 更新日志

## 兼容性说明

- 仅支持 HyperOS（小米 / Redmi），其他系统暂未适配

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
