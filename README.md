# Hyper Axn · 游戏方向满帧锁定

一个 KernelSU / Magisk 模块：**打开游戏自动锁横屏并锁满帧，退出游戏立即回竖屏**。

方向跟随实际持握方向，不会上下颠倒；支持任意高刷档位，设备不支持时自动回退到本机最高可用档。

## 功能

- **方向锁定**：前台命中已勾选游戏时锁定横屏方向，退出后零延迟恢复竖屏
- **满帧锁定**：通过 SurfaceFlinger 硬锁刷新率，跳过系统自动降帧
- **持握感知**：横屏不再写死一侧，跟随传感器判断实际持握方向
- **高刷自适应**：120 / 144 / 165 / 185 档位可选，超出设备能力自动回退
- **预置游戏**：内置 33 款热门游戏包名，开箱即用
- **多用户支持**：同一游戏的不同分身（应用分身）可各自独立配置
- **常驻守护**：由 `lockd` 后台进程实现，不修改 boot 分区
- **配套 App**：图形化管理界面，刷入模块时自动安装

## 安装

### 方式一：KernelSU / Magisk 管理器（推荐）

1. 从 [Releases](https://github.com/LNP100623/Axn/releases) 下载最新的 `HyperAxn游戏方向满帧锁定_v*.zip`
2. 在 KernelSU 或 Magisk 管理器中「从本地安装」选择该 zip
3. 刷入后重启生效；App 会自动安装

### 方式二：命令行

```sh
su -c "sh /path/to/install.sh /path/to/HyperAxn游戏方向满帧锁定_v1.0.2.zip"
```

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
├── customize.sh         # 刷入时执行：建数据目录、装 App
├── service.sh           # 开机自启：等 boot_completed，复位旋转，拉起 lockd
├── uninstall.sh         # 卸载：停 lockd，恢复系统旋转与刷新率
├── preset_games.conf    # 预置热门游戏列表
├── lockd                # 核心守护进程（aarch64 ELF）
├── webroot/index.html   # 模块 WebUI 介绍页
└── webui/webui.apk      # 配套管理 App
scripts/
├── build.sh             # 打包成可刷入的 zip
└── release.sh           # 打 tag 并发布到 GitHub Release
```

设备侧路径：

| 用途 | 路径 |
|---|---|
| 模块目录 | `/data/adb/modules/axn_lock` |
| 数据目录 | `/data/adb/rotate_lock_right` |
| 配置 | `/data/adb/rotate_lock_right/games.conf` |
| 运行日志 | `/data/adb/rotate_lock_right/rotate.log` |
| 管理 App 包名 | `com.axn.lock` |

## 配置格式

`games.conf` 每行一条，格式：

```
包名 方向 档位 用户ID
```

- **方向**：`1` = 充电口朝左（ROTATION_270），`3` = 充电口朝右（ROTATION_90）
- **档位**：`120` / `144` / `165` / `185`，`0` 或留空表示跟随全局默认
- **用户ID**：缺省 `-1` 表示对所有用户生效

示例：

```
com.tencent.tmgp.sgame 3 0      # 王者荣耀，充电口朝右，全局档位
com.miHoYo.Yuanshen 1 120 -1    # 原神，充电口朝左，锁 120Hz
```

## 构建与发布

```sh
# 打包（产物在 dist/ 下）
sh scripts/build.sh

# 发布到 GitHub Release（需要 GH_TOKEN 环境变量）
GH_TOKEN=xxx sh scripts/release.sh
```

`scripts/build.sh` 会校验 `module.prop` 与 `webroot/index.html` 中的版本号是否一致，不一致直接退出。

## 更新日志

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
- 卸载时会尝试恢复安装前的旋转与刷新率设置
- 部分 ROM 可能限制 `service call SurfaceFlinger`，此时锁帧功能可能不生效
- 请勿与其他方向锁定类模块同时使用，两者会互相抢占

## 作者

李桑乂

## 许可证

见 [LICENSE](LICENSE)。
