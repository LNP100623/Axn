---
name: axn_orientation_lock_aosp_truth
description: "改 Axn/Hyper Axn 方向锁定前必读：AOSP 源码层面 fixed-to-user-rotation 与 ignore-orientation-request 的真实语义、以及三个导致「竖横来回跳」的坑"
type: fact
keywords: ["fixed-to-user-rotation", "set-ignore-orientation-request", "mUserRotation", "rotationForOrientation", "isFixedToUserRotation", "方向锁定", "抖动", "letterbox", "axn", "Hyper Axn"]
---

# 方向锁定：AOSP 源码层面的真实语义（2026-12-13 查证）

来源：`frameworks/base/services/core/java/com/android/server/wm/DisplayRotation.java`、
`DisplayArea.java`、`IWindowManager.aidl`、`WindowManagerShellCommand.java`。

## 结论一：`fixed-to-user-rotation enabled` 是绝对锁

```java
int rotationForOrientation(int orientation, int lastRotation) {
    if (isFixedToUserRotation()) {
        return mUserRotation;    // ← 直接返回，忽略应用请求 / 传感器 / 一切
    }
    ...
}
```

所以它是**唯一**能把屏幕钉死在某个角度的手段。四种方向（竖/横/反竖/反横）全适用，
不需要 per-app compat，也不需要按横竖屏分不同路径。

## 结论二：`enabled_if_no_auto_rotation` 在手机上等于没开

```java
boolean isFixedToUserRotation() {
    switch (mFixedToUserRotation) {
        case FIXED_TO_USER_ROTATION_DISABLED:  return false;
        case FIXED_TO_USER_ROTATION_ENABLED:   return true;
        case FIXED_TO_USER_ROTATION_IF_NO_AUTO_ROTATION: return false;  // ← 关键
        default: return mDefaultFixedToUserRotation;
    }
}
```

`IF_NO_AUTO_ROTATION` 直接返回 false，只在「不支持自动旋转的设备」（车机/TV/PC 模式）
才有别的分支。所以手机上必须用 `enabled`。

## 结论三：`set-ignore-orientation-request` 必须设 `false`

```java
// DisplayArea.java
// Whether this DisplayArea should ignore fixed-orientation request.
// If {@code true}, it can never specify orientation, but shows the
// fixed-orientation apps below it in the letterbox
```

设 `true` 会把固定方向的应用塞进 **letterbox（黑边）**，不是全屏铺满。
要全屏 + 方向钉死，必须设 `false`。

## 结论四（最容易踩）：`settings` 里的 `user_rotation` 是噪声，不是状态

```java
void restoreSettings(int userRotationMode, int userRotation, int fixedToUserRotation) {
    mFixedToUserRotation = fixedToUserRotation;
    if (isDefaultDisplay) {
        return;    // ← 主屏直接 return，不拿 settings 覆盖 mUserRotation
    }
    ...
}
```

- `mUserRotation`（内存值）才是真正决定屏幕的角度，只有 `wm user-rotation lock N` 能改
- `settings get system user_rotation` 只是持久化副本，**对主屏不生效**
- HyperOS 的 `RotationButtonController` 会不时把 settings 里那个值写回 0

**所以核验时绝对不能看 `settings user_rotation`。**
看到 0 就重写 → 系统又写回 0 → 再重写 …… 每轮发命令，
屏幕在两个角度之间来回切，用户看到的就是「竖横来回跳」。
这是 2026-12-12~13 反复踩的最大坑。

## 正确的核验判据（三个都不看 settings）

1. `dumpsys window displays | grep mFixedToUserRotation=true`
2. `dumpsys window displays | grep mIgnoreOrientationRequest=false`
3. `mCurrentRotation == 目标值`

三者都对 → 什么都不做（不抖动的前提）。
有一个不对 → 整套重下发（见下方序列）。

## 正确的锁定序列（顺序不能改）

```sh
wm fixed-to-user-rotation enabled
wm set-ignore-orientation-request false
settings put system accelerometer_rotation 0
settings put system user_rotation <0|1|2|3>
wm user-rotation lock <0|1|2|3>
```

解锁序列（退出游戏 / 回桌面）：

```sh
wm user-rotation lock 0
settings put system user_rotation 0
wm fixed-to-user-rotation default
wm set-ignore-orientation-request reset
settings put system accelerometer_rotation <用户原值>
```

## 反面教材：compat 那套只适合特定场景

`am compat enable OVERRIDE_*` 系列确实能让某些应用转 180°，
但它依赖「进程重启后才生效」，且会引入 letterbox / 与其他锁冲突。
既然 `fixed-to-user-rotation enabled` 已经能锁死任意角度，**不必用 compat**。
本模块现已把 compat 全部关掉。

## 验收标准（真机）

- 进游戏：目标角度，`fixed=true`、`ignore=false`
- 手动 `wm user-rotation lock <另一个角度>` 应该**转不动**（证明钉死）
- 持续 60 秒 0.5s 采样：0 次变化
- 回桌面：自动恢复 `rot=0`、`fixed=false`、`acc` 还原
