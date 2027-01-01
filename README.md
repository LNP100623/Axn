# Hyper Axn · 游戏方向满帧锁定

一个 KernelSU / Magisk 模块：**打开游戏自动锁横屏并锁满帧，退出游戏立即回竖屏**。

方向跟随实际持握方向，不会上下颠倒；支持任意高刷档位，设备不支持时自动回退到本机最高可用档。

> **核心守护进程 `lockd` 使用 Rust 重写**（v1.0.3 起）。静态链接为单个 aarch64 可执行文件，无任何动态库依赖，直接落地 `/data/adb/modules/axn_lock/lockd` 运行。

## 为什么用 Rust 重写

旧版 `lockd` 用 C 编写，在部分机型与系统版本上出现**所有 `wm` / `settings` / `SurfaceFlinger` 命令返回 -1** 的问题：进程能运行、能正确识别游戏，但下发的命令一条都不生效，表现为「锁了没效果、屏幕还是随便旋转」，而同样的命令在 shell 里手动执行却完全正常。排查证明与 SELinux 上下文、mount namespace、capability、环境变量均无关，缺陷位于旧二进制内部。

Rust 版本从头实现，实测命令全部 `rc=0`，方向锁定与锁帧真实生效。同时获得：

- **内存安全**：无缓冲区溢出 / 悬垂指针类隐患，守护进程长时间常驻更稳
- **零依赖**：静态链接（aarch64 musl），不挑 ROM 的 libc 版本
- **单文件**：约 450 KB，无运行时、无解释器，直接执行
- **易维护**：逻辑拆成可单测的解析模块，改动不再靠试


## 功能

- **方向锁定**：前台命中已勾选游戏时锁定横屏方向，退出后约 1 秒内恢复竖屏
- **强锁帧率**：SurfaceFlinger 1035 硬锁显示模式 + per-UID 1039 覆盖 + 系统刷新率设置三层写入，每 4 秒重压、60 秒回读核验，任何应用/系统改低或重置都会立刻压回；退出时自动还原设置
- **烫死机主不掉帧**：不看当前状态，每 1.2 秒无条件重压，压住温控/游戏降帧
- **小米云控压制**：强锁/游戏锁帧生效时冻结 Joyose 云控限帧，可在设置页开关，关闭或卸载自动恢复
- **轻量化守护**：打游戏时用 `/proc` 与背光 sysfs 替代高频 `dumpsys`，大幅降低 Java VM 冷启动，避免守护进程本身造成掉帧
- **持握感知**：横屏不再写死一侧，优先用 `device_orient` 传感器判断实际持握方向
- **应用方向跟随**：应用自己声明了横屏某一侧时跟随它（强行锁另一侧会被框架每轮拉回）
- **高刷自适应**：120 / 144 / 165 / 185 档位可选，超出设备能力自动回退
- **预置游戏**：内置 33 款热门游戏包名，开箱即用
- **多用户支持**：同一游戏的不同分身（应用分身）可各自独立配置
- **手动锁定**：写 `manual_lock` 可对所有应用恒锁指定方向
- **常驻守护**：由 `lockd` 实现（Rust 编写、静态编译），内置看门狗 supervisor + worker 双进程，worker 挂了/卡死自动拉起，平时 0 轮询、`oom_score_adj=-1000`，不修改 boot 分区
- **内置 WebUI 管理界面（无 APK）**：原管理 App 的 UI 与功能完整内置为模块 WebUI（`webroot/index.html`）；在 KernelSU 模块页点「打开 / WebUI」按钮直接打开（v1.8.0 起已移除「执行」按钮），无需安装任何 APK
- **打开即检查更新（强制）+ 自动热重载**：进入 WebUI 后先对比 `update.json` 的最新版本，有新版本时不可跳过，必须「立即更新」；v1.9.0 起安装完成后自动热重载（`hot_reload.sh`），无需重启手机直接生效并刷新界面。直接刷 zip 也会被运行中的看门狗自动热重载
- **任务栈判定**：锚定主屏最前台全屏任务，下拉状态栏 / 切小窗不会导致屏幕乱转
- **退出后锁定开关**（可选）：开启后退出游戏自动打开控制中心「方向锁定」，手机不会随手一晃就转屏

## 在 HyperOS 上踩过的坑（v1.3.0 已修）

以下都是 Redmi K90 / HyperOS V816 / Android 17 上的实测结论，改这个模块前务必先看：

| 现象 | 真因 | 现在的做法 |
|---|---|---|
| 锁了完全不生效 | `wm set-ignore-orientation-request` 在 HyperOS 上是空操作，任何写法之后 `get` 恒为 `false` | 只当尽力而为；真正靠 `fixed-to-user-rotation enabled_if_no_auto_rotation` |
| 打开游戏先跳两下、最后卡竖屏 | **在游戏自己完成首次「竖屏→横屏」转向之前就上锁**，把瞬间的竖屏钉死了。`fixed-to-user-rotation` 的作用就是禁止应用自转，钉错就再也转不回来 | 观察 `mCurrentRotation`，**等它等于目标角度再上锁**（最多等 5 秒）；超时也不锁错角度 |
| 锁住后来回抖 | 锁定期间反复写 settings / 重发 `wm lock`。方向是 `DisplayRotation`、`SettingsProvider`、`RotationButtonController` 三方持续协商的结果，戳得越勤跳得越欢 | **锁一次就撒手**：每 2 秒只读核验；结构坏了连续 2 次才重建；只是角度偏要连续 10 次才重建 |
| 游戏内方向上下颠倒 | `mProposedRotation` 常态为 `-1`，旧代码把 -1 当成「非 3」→ 永远锁 90 | -1/越界不采信；改读 `device_orient` 传感器 |
| 配置 270 却被钉在 90 | 应用声明 `SCREEN_ORIENTATION_LANDSCAPE`，框架优先服从应用 | 先读 `mCurrentAppOrientation`，跟应用走并记日志 |
| 锁帧日志刷屏、命令狂发 | 全局强锁与游戏内锁帧共用一份状态互相清零 | 拆成两份状态 + 各自节流 |
| `rotate.log` 涨到几 MB | 成功的 `cmd[rc=0]` 也全部写入 | 只记非 0；文件超 512KB 自动截断 |

## 安装

### 方式一：KernelSU / Magisk 管理器（推荐）

1. 从 [Releases](https://github.com/LNP100623/Axn/releases) 下载最新的 `HyperAxn_v*.zip`
2. 在 KernelSU 或 Magisk 管理器中「从本地安装」选择该 zip
3. 刷入后自动热重载生效，无需重启（v1.9.1 起：新版 KernelSU 走原生热安装，旧版 KernelSU/Magisk 由 `customize.sh` 后台拉起 `hot_reload.sh`；模块被禁用或标记卸载时保持原流程，重启后生效）

模块刷入后方向锁定即可工作；管理界面已内置为模块 WebUI，**无需安装 APK**（旧版刷入的 `com.Hyper.Axn` 会在刷入 v1.7.0 时自动卸载）。之后在 KernelSU 模块页点「打开 / WebUI」按钮即可进入管理界面，界面与功能与原管理 App 一致。

### 方式二：命令行

```sh
su -c "sh /path/to/install.sh /path/to/HyperAxn_v1.0.3.zip"
```

### 强制更新说明

WebUI 每次打开都会检查模块根目录 `module.prop` 的 `updateJson`（即 GitHub 上的 `update.json`）：远端 `versionCode` 大于本机时，会弹出不可跳过的更新界面，必须点击「立即更新」——自动下载新版 zip 并调用 `ksud module install`（Magisk 回退 `magisk --install-module`）安装；v1.9.0 起安装完成后自动调用新版 `hot_reload.sh` 热重载，停旧 `lockd`、覆盖模块文件、拉起新 `lockd`，界面自动刷新，无需重启手机（热重载失败才退回重启生效）。更新检查并发尝试 raw.githubusercontent 与多个 jsDelivr 镜像，失败再用 root shell 的 curl / wget 兜底；只有在所有地址都连不上时才会给出「离线继续使用」。

## 支持的设备与系统

- **系统：仅支持 HyperOS**（小米 / Redmi），其他系统暂未适配
- 架构：`arm64-v8a`（aarch64）
- Root 方案：KernelSU / SukiSU / ReSukiSU / Magisk
- 已在 Redmi K90（HyperOS，Android 17 / SDK 37）上验证

> 目前只在 HyperOS 上完成适配与验证。MIUI 旧版、原生 Android、其他定制 ROM 暂未适配，刷入后可能不生效或表现异常。

## 目录结构

```
module/                  # 模块打包内容（会被整体打成 zip）
├── module.prop          # 模块信息与版本
├── customize.sh         # 刷入时执行：建数据目录、卸载旧版管理 App
├── webroot/             # 内置管理界面（原 App 同款 UI 与功能）
│   ├── index.html       # WebUI 入口
│   ├── style.css        # Miuix / HyperOS 风格样式
│   └── app.js           # 页面逻辑 + root shell 调用 + 强制更新
├── service.sh           # 开机自启：等 boot_completed，复位旋转，拉起 lockd（含内置看门狗）
├── uninstall.sh         # 卸载：停 lockd，恢复系统旋转与刷新率
├── preset_games.conf    # 预置热门游戏列表
├── lockd                # 核心守护进程（Rust 编译产物，静态链接 aarch64 ELF）
lockd-rs/                # lockd 的 Rust 源码
├── Cargo.toml
├── src/main.rs          # 主循环、命令下发、配置加载、状态机
├── src/parse.rs         # 任务栈解析与方向决策（纯逻辑，可单测）
└── tests/parse_test.rs  # 单元测试（含真实 dumpsys 抓包夹具）
scripts/
├── build.sh             # 打包成可刷入的 zip
├── build-lockd.sh       # 编译 Rust lockd 并放入 module/
└── release.sh           # 打 tag 并发布到 GitHub Release
```

设备侧路径：

| 用途 | 路径 |
|---|---|
| 模块目录 | `/data/adb/modules/axn_lock` |
| 数据目录 | `/data/adb/rotate_lock_right` |
| 配置 | `/data/adb/rotate_lock_right/games.conf` |
| 运行日志 | `/data/adb/rotate_lock_right/rotate.log` |
| 管理界面 | `webroot/index.html`（KernelSU 模块页「打开 / WebUI」进入） |

## 配置格式

### 退出游戏后保持方向锁定（可选开关）

默认**关闭**：退出游戏后恢复自动旋转（`accelerometer_rotation=1`）。

开启后在 `/data/adb/rotate_lock_right/` 下新建一个空文件 `.keep_orient_lock`，退出游戏时会把控制中心的自动旋转置为关闭（`accelerometer_rotation=0`），屏幕保持竖屏不跟随重力转动：

```sh
su -c "touch /data/adb/rotate_lock_right/.keep_orient_lock"    # 开启
su -c "rm -f /data/adb/rotate_lock_right/.keep_orient_lock"    # 关闭
```

立即生效，无需重启 lockd。

### games.conf

`games.conf` 每行一条，格式：

```
包名 方向 档位 用户ID
```

### 方向

方向值直接沿用 Android `Surface.ROTATION_*` 编号，和管理界面里底部弹层的方向选项一一对应：

| 值 | 方向 | 说明 |
|---|---|---|
| `0` | 竖屏 | 充电口朝下 |
| `1` | 横屏 | 充电口朝右（ROTATION_90） |
| `2` | 反向竖屏 | 充电口朝上 |
| `3` | 反向横屏 | 充电口朝左（ROTATION_270） |

- **档位**：`120` / `144` / `165` / `185`，`0` 或留空表示跟随全局默认
- **用户ID**：缺省 `-1` 表示对所有用户生效

> 关于 `2`（反向竖屏）：AOSP 没有提供「按应用强制反向竖屏」的 compat 覆盖，
> 所以本机会降级按竖屏（`0`）处理，不会假装成功。

> 关于横屏翻转：多数横屏手游自己声明了 `SCREEN_ORIENTATION_LANDSCAPE`，
> 单靠 `wm user-rotation lock` 拉不到 270。lockd 用系统 compat
> `OVERRIDE_LANDSCAPE_ORIENTATION_TO_REVERSE_LANDSCAPE` 让系统把该应用的
> 横屏请求翻 180°，实测能让 COD 稳定停在 `rot=3`。
> 该 compat **只对未运行的进程生效**，所以 lockd 启动时会预置，
> 之后进游戏天然就是想要的那一侧。

示例：

```
com.tencent.tmgp.sgame 3 0      # 王者荣耀，反向横屏（充电口朝左），全局档位
com.miHoYo.Yuanshen 1 120 -1    # 原神，横屏，锁 120Hz
com.tencent.tmgp.cod 0 0        # 使命召唤，强制竖屏
```

## 构建与发布

### 编译 lockd（Rust）

要求 Rust 工具链（已在 aarch64 Linux 上验证）。**必须带静态链接标志**，否则产物会依赖 musl 动态加载器，在 Android 上会报 `No such file or directory`：

```sh
sh scripts/build-lockd.sh
# 等价于：
#   RUSTFLAGS="-C target-feature=+crt-static" cargo build --release
#   cp lockd-rs/target/release/lockd module/lockd
```

跑单元测试（含真实 `dumpsys` 抓包的夹具）：

```sh
cd lockd-rs && RUSTFLAGS="-C target-feature=+crt-static" cargo test --release
```

### 打包与发布

```sh
# 打包（产物在 dist/ 下）
sh scripts/build.sh

# 发布到 GitHub Release（需要 GH_TOKEN 环境变量）
GH_TOKEN=xxx sh scripts/release.sh
```

`scripts/build.sh` 会校验 `module.prop` 的版本号，并确认 `webroot/index.html`、`app.js`、`style.css`、`customize.sh`、`service.sh`、`uninstall.sh`、`lockd` 等必需文件齐全、脚本与二进制带可执行位且 `webroot/app.js` 通过 `node --check`。

## 更新日志

### v1.4.0（2026-12）

- **四种屏幕方向**：竖屏 / 横屏 / 反向竖屏 / 反向横屏，与 Rotation 类应用对齐
- **修「游戏内方向上下颠倒」**：横屏翻转改用系统 compat
  `OVERRIDE_LANDSCAPE_ORIENTATION_TO_REVERSE_LANDSCAPE`，不再硬拗 `user-rotation`
- **修「强制竖屏不生效」**：竖屏走纯 compat 路径（`OVERRIDE_ANY_ORIENTATION`
  + `OVERRIDE_UNDEFINED_ORIENTATION_TO_PORTRAIT`），不再与 `user-rotation lock` 打架
- **只配置本机真装了的游戏**：安装时与首次启动各筛一次，不再一打开就是「已配置（33）」
- 新增厂商自动识别、1039 per-UID 帧率通道、桌面包名扩到 9 家
- **管理 App v1.5.0**：首页设备信息卡、智能诊断包导出、默认纯色背景

### v1.3.0（2026-12）

真机重测后的方向锁定与锁帧修复，详见 [CHANGELOG.md](CHANGELOG.md)。要点：

- 修「锁了不生效」：`wm set-ignore-orientation-request` 在 HyperOS 上是空操作，不再依赖它
- 修「锁住又自己弹回」：每 300ms 核验并重写 `user_rotation`
- 修「游戏内方向上下颠倒」：`mProposedRotation` 常态 -1，改用 `device_orient` 传感器
- 修「配置 270 被钉在 90」：跟随应用自己声明的方向，不再硬拗
- 修锁帧状态互相清零、日志被成功命令刷满、`rotate.log` 无限增长
- 新增手动锁定与 12 个单元测试

### v1.0.3（2026-11）

- **lockd 改用 Rust 重写**：修复旧版所有 `wm` / `settings` 命令返回 -1、方向锁定完全失效的问题
- 修「还是会自动旋转」：命令真实生效，`accelerometer_rotation` 能正确置 0 并在游戏顶掉时压回
- 修下拉状态栏 / 收小窗时屏幕乱转：判定锚点由焦点窗口改为主屏最前台全屏任务
- 修正锁帧：`service call SurfaceFlinger 1035` 传的是 **mode id**，不是刷新率数值
- 降低响应延迟：轮询间隔 350ms → 120ms（锁定后 80ms）

### v1.0.2（2026-11）

- 更名：模块显示名由 Axn 改为 Hyper Axn（模块 ID `axn_lock`、App 包名 `com.axn.lock`、数据目录不变，已安装版本可直接升级）
- 说明：管理 App 的应用名本次未随改，仍为 Axn（沿用原 APK，功能与签名不变）

### v1.0.1（2026-11）

- 修复偶尔不锁屏：放宽前台识别判定，桌面 / 系统界面 / 小窗状态下不再误判为未知
- 修复启动闪退：去掉与 miuix 0.9.5 包名冲突的 material-kolor 依赖，改用 miuix 自带取色
- 修复游戏内方向上下颠倒：横屏不再写死一侧，跟随传感器判断实际持握方向
- 修复锁住不放手：小窗保持增加超时上限，游戏异常退出后能正常释放

### v1.0.0

- 全新版本重启：模块与管理器版本号归零，从 v1.0.0 重新开始

## 注意事项

- **仅支持 HyperOS**：其他系统暂未适配，请勿在非 HyperOS 机型上使用
- 本模块通过 `wm` / `settings` / `service call SurfaceFlinger` 修改系统运行时状态，**不修改 boot 分区**
- `lockd` 为静态链接的 Rust 二进制，无需任何运行时依赖
- 卸载时会尝试恢复安装前的旋转与刷新率设置
- 锁帧依赖 `service call SurfaceFlinger 1035`（传 display mode id），部分 ROM 可能限制该调用，此时方向锁定不受影响、仅锁帧不生效
- 请勿与其他方向锁定类模块同时使用，两者会互相抢占

## 作者

李桑乂

## 许可证

见 [LICENSE](LICENSE)。
