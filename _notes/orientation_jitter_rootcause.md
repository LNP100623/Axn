# 方向锁定：抖动根因与正确实现（2026-12-13 真机定论）

设备：Redmi K90 `annibale` / HyperOS OS4.0.7.0.XPKCNXM / Android 17 / 游戏 com.tencent.tmgp.cod

## 一句话结论

**抖动不是系统不听话，是我们自己在不停地碰 `settings.system.user_rotation`。**
锁一次、之后别碰，就稳。所有「每 N 秒核验并重写」的做法都会制造抖动。

## 六个实测结论（全部真机验证）

### 1. `wm user-rotation lock N` 会立刻校验 `settings.user_rotation`

两条命令紧挨着发（无间隔）时，WindowManager 读到的还是旧 settings 值（通常 0），
判定「不一致」→ 立即把 `mUserRotation` 归零 → 屏幕闪一下弹回。

```
settings put system user_rotation 3
wm user-rotation lock 3              ← 紧挨着发：归零，抖动
```

两条之间留 300ms：

```
settings put system user_rotation 3
sleep 0.3
wm user-rotation lock 3              ← 正常，30 秒零变化
```

**这是「命令顺序对了但还是抖」的最后一个坑。**

### 2. 锁定期间反复写 settings 会触发 `RotationButtonController` 归零

HyperOS 的 `RotationButtonController` 监听 `settings.system.user_rotation`
的**变更事件**。哪怕写入的值和原来相同，也会触发它把 `mUserRotation` 归零。

```
锁定后每 2 秒 settings put user_rotation 1
  → 每 2 秒归零一次，屏幕 0↔90 反复跳，90 秒变 86 次
```

所以 `enforce_rot` 在正常状态下**一条写命令都不许发**，只做只读核验。

### 3. 游戏冷启动自己就能站稳，不需要我们插手

不干预时，COD 冷启动 1 秒后即到 `rot=90`，60 秒零变化。

所以「冷启动抖动」全部是模块自己造成的。上锁前先等游戏方向稳定 3 秒，
可以完全避开它写 settings 的窗口期。

### 4. `fixed-to-user-rotation enabled` 是有效的绝对锁，但只锁得住「已稳定」的状态

```
fixed=true 时：app 的方向请求被抹成 UNSPECIFIED，屏幕只认 mUserRotation
```

但前提是 `mUserRotation` 不被归零。而归零的触发条件就是第 1、2 条。

### 5. `enabled_if_no_auto_rotation` 在手机上等于没开

```java
case FIXED_TO_USER_ROTATION_IF_NO_AUTO_ROTATION:
    return false;    // isFixedToUserRotation() 直接返回 false
```
必须用 `enabled`。

### 6. `mIgnoreOrientationRequest=null` 与 `false` 等价

```java
final boolean ignoreOrientationRequest = settings.mIgnoreOrientationRequest != null
    ? settings.mIgnoreOrientationRequest : false;
```

核验判据必须写成「不是 true」，不能写成「等于 false」——
dump 里未显式设置过时显示 `null`，用「等于 false」会误判成状态丢失。

## 正确的锁定序列

```sh
wm fixed-to-user-rotation enabled
wm set-ignore-orientation-request false
settings put system accelerometer_rotation 0
settings put system user_rotation <N>
sleep 0.3                                # 必须
wm user-rotation lock <N>
# 之后：完全不碰，只读核验
```

## 核验判据（全部只读，2 秒一次）

1. `mFixedToUserRotation=true`
2. `mUserRotationMode=USER_ROTATION_LOCKED`
3. `mIgnoreOrientationRequest` 不是 `true`
4. `mCurrentRotation == 目标`

前三条任一不满足 → 结构被破坏，重建一次。
第 4 条连续 5 轮不满足 → 才重建（过滤瞬间波动）。

**重建必须走完整序列（含 settings + 间隔）**，只发 `wm lock` 会立刻被归零。

## 四种方向的实测结果

| dir | 含义 | 目标 | 实测 |
|---|---|---|---|
| 0 | 竖屏 | rot=0 | ✓ 15 秒零变化 |
| 1 | 横屏（充电口朝右） | rot=90 | ✓ 15 秒零变化 |
| 2 | 反向竖屏 | rot=180 | ✓ 15 秒零变化 |
| 3 | 反向横屏（充电口朝左） | rot=270 | ✓ 15 秒零变化 |

## 不要用的方案（都验证过无效）

- **compat `OVERRIDE_ANY_ORIENTATION`**：会把游戏请求改成 PORTRAIT，
  直接让游戏变竖屏。且需要重启游戏进程才生效。
- **compat `OVERRIDE_LANDSCAPE_ORIENTATION_TO_REVERSE_LANDSCAPE`**：
  实测让 COD 从 rot=90 变 rot=0，方向反了。
- **只写 settings 不发 wm lock**：`mUserRotation` 值会写对，但屏幕只跟随
  应用自己声明的方向（COD 是 LANDSCAPE=90），除 90 外都不生效。
- **`enabled_if_no_auto_rotation`**：手机上直接返回 false，等于没开。
