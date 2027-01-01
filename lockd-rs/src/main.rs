//! lockd — 游戏方向/满帧锁定守护进程（Rust 重写）
//!
//! 判定锚点：主屏（Display #0）任务栈里「最前台可见全屏任务」，
//! 不是焦点窗口。焦点一变就判离开游戏会导致下拉状态栏/收小窗时页面乱转。
//!
//! ===================== 2026-12-12 真机复测修订 =====================
//! 设备：Redmi K90 / HyperOS V816 / Android 17 / OS4.0.7.0.XPKCNXM
//!
//! 实测推翻 / 修正了四条旧假设，每条都是「怎么修都有 bug」的真因：
//!
//! 1. `wm set-ignore-orientation-request true` 在本机**完全无效**。
//!    任何写法（true / 1 / -d 0 / reset / cmd window）之后
//!    `wm get-ignore-orientation-request` 恒为 `false`，
//!    `dumpsys window displays` 里 `mIgnoreOrientationRequest=null`。
//!    旧实现把它当「压住应用方向请求」的主力，等于整条锁没上。
//!    → 现在只用它做「尽力而为」，真正的锁靠 `fixed-to-user-rotation enabled`。
//!
//! 2. `mProposedRotation` 在本机**常态为 -1**（关自动旋转后被冻结，
//!    平放时也不出值）。旧 `dir_to_rotation(3, Some(-1))` 把 -1 当
//!    「非 3」→ 永远锁 1，用户反过来握就上下颠倒。这是「方向上下翻转」的真因。
//!    → 现在 -1 / 越界一律不采信，改读 `device_orient` 传感器（不随
//!      accelerometer_rotation 开关冻结）。
//!
//! 3. HyperOS 有 `MiuiRotationLockViolationHistory` / `RotationButtonController`：
//!    在**非横屏应用**（桌面/设置这类声明竖屏的）上把 screen 转成横屏后，
//!    约 0.4~0.6s 内会被 `RotationButtonController#onRotationWatcherChanged`
//!    把 `user_rotation` 重新写回 0。
//!    → 现在每轮都核验 `user_rotation`，被改回就立刻重写（`enforce_rot`）。
//!
//! 4. `wm user-rotation lock N` 会把 `accelerometer_rotation` 压回 0
//!    （旧版早已记录）。而 `fixed-to-user-rotation enabled_if_no_auto_rotation`
//!    在 acc=0 时才生效、且不会与 lock 打架，比 `enabled` 更稳。
//!    → 锁定用 `enabled_if_no_auto_rotation`，失败再退回 `enabled`。
//!
//! 锁帧实测（同机）：
//! - `service call SurfaceFlinger 1035 i32 <sfModeId>` 有效且能守住（8s 不回弹）
//! - `settings put secure miui_refresh_rate` / `system user_refresh_rate` 均无效
//! - 本机三档：120Hz=sfModeId 0、90Hz=sfModeId 1、60Hz=sfModeId 2
//! - `settings system peak_refresh_rate=60` 存在时，1035 仍能把 120 压上去守住
//!   → 所以锁帧只需要反复压 1035，不需要动 peak_refresh_rate

mod parse;

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

const DATA: &str = "/data/adb/rotate_lock_right";
const LOG: &str = "/data/adb/rotate_lock_right/rotate.log";
const CONF: &str = "/data/adb/rotate_lock_right/games.conf";
const DEBUG_FLAG: &str = "/data/adb/rotate_lock_right/debug";
const LOCK_ENABLED: &str = "/data/adb/rotate_lock_right/.lock_enabled";
/// 全局强锁帧率档位（60/90/120/144/165/185），0 或文件不存在 = 关闭。
/// 与方向锁定互相独立：开着就一直压，不看前台是不是游戏。
const FORCE_FPS: &str = "/data/adb/rotate_lock_right/force_fps";
/// 强锁模式：内容为 `diehot` 时是「烫死机主不掉帧」——无条件反复下发；
/// 其他值（或文件不存在）为正常模式——核对当前档位，被改掉才压回去。
const FPS_MODE: &str = "/data/adb/rotate_lock_right/fps_mode";
/// 退出游戏后是否自动开启控制中心的「方向锁定」。
/// 存在该文件即开启（默认关闭，按需由 App 或手动 touch 打开）。
const KEEP_LOCK_AFTER_EXIT: &str = "/data/adb/rotate_lock_right/.keep_orient_lock";
/// 手动锁定方向（App 的「锁定充电口朝右/朝左」）。
/// 内容 1 或 3；存在即对所有应用恒锁该方向，优先于游戏配置。
const MANUAL_LOCK: &str = "/data/adb/rotate_lock_right/manual_lock";
/// 本模块自己开启过的 compat 项，格式 `项名 包名` 每行一条。
///
/// 启动时只清这张表里记的项，不去扫全系统的 OVERRIDE_*：
/// 那个清扫会把用户或其他工具给无关应用设的兼容覆盖一起关掉，且无法恢复。
const OWNED_COMPAT: &str = "/data/adb/rotate_lock_right/compat_owned.conf";
/// 存在即表示上次退出时方向锁没来得及释放（断电、强杀、崩溃）。
///
/// 新进程默认 locked=false，不知道上一个进程把 `fixed-to-user-rotation`
/// 开成了 enabled。不处理的话，开机后屏幕会一直钉在旧方向，
/// 而守护进程以为自己是干净的，永远不会去退它。
const LOCK_STALE: &str = "/data/adb/rotate_lock_right/.lock_stale";
/// 锁定时长守卫：连这些轮都没能生效就换下一套命令重试
const LOCK_RETRY_ROUNDS: u32 = 4;

/// 未锁定时轮询间隔。
///
/// v1.8.0：原 60ms。每轮都要 fork 一次 `dumpsys activity activities`（全量文本，
/// system_server 侧几十毫秒 CPU），80ms 一轮时还在锁定期叠加 `dumpsys power`、
/// `dumpsys window displays`、`settings get`（每次都要冷启动一次 ART VM），
/// 每秒 40+ 条重命令 —— 这就是 xaga 诊断里「打游戏卡、帧率不稳、卡电音」的真凶。
/// 现在 600ms：进游戏上锁最多晚 0.6 秒，肉眼无感。
const LOOP_MS: u64 = 600;
/// 锁定后轮询间隔（原 80ms → 800ms，退出游戏回到桌面约 1 秒内解锁）
const LOOP_LOCKED_MS: u64 = 800;
/// 亮度状态缓存时长：`dumpsys power` 同样不便宜。
/// 6 秒 + 方向核验 2.5 秒一次 → 锁定时 `dumpsys power` 实际约 5 秒才跑一次；
/// 灭屏后最多晚 6 秒切到慢速轮询，期间 enforce_rot 的 10 次连续异常阈值（≈25 秒）
/// 远大于它，不会因缓存误判重建方向锁。
const AWAKE_TTL_MS: u64 = 6000;
/// 锁定时 `accelerometer_rotation` 核验间隔（`settings` 每次都是一次 JVM 启动）
const ACC_CHECK_MS: u64 = 10000;
/// 方向锁核验间隔
const ROT_CHECK_MS: u64 = 2500;
/// 全局强锁帧率：normal 核对间隔 / diehot 无条件下发间隔
const FORCE_NORMAL_MS: u64 = 5000;
const FORCE_DIEHOT_MS: u64 = 2000;
/// 游戏内锁帧核对间隔
const GAME_FPS_MS: u64 = 5000;

/// 二进制版本（写进启动日志，与 module.prop 对齐）
const VERSION: &str = "v1.9.1";
/// worker 心跳文件：每 30 秒写一次，supervisor 用它判断 worker 是否卡死
const BEAT: &str = "/data/adb/rotate_lock_right/.beat";
const BEAT_EVERY_MS: u64 = 30000;
/// worker 超过这么久没心跳就当卡死，杀掉重拉
const STALL_MS: u64 = 120000;
/// 连续这么多轮 unrecognized 才释放（短暂系统浮层不抖动）
const UNKNOWN_ROUNDS: u32 = 3;

/// 「无前台任务」的宽限时间（毫秒）。
///
/// 系统浮层、转场动画、掉帧都可能让某一帧读不到全屏任务。
/// 只有连续这么久都读不到，才认为真的离开游戏去解锁。
/// **用时间而不是轮数**：轮数会随主循环间隔变化，改间隔就会意外改宽限。
const UNKNOWN_GRACE_MS: u64 = 1200;

/// 最长等待上限：即使一直不稳定也强制上锁（毫秒）。
const STABLE_MAX_MS: u64 = 5000;

/// 写 system settings 后回读校验的等待时间（毫秒）。
///
/// 实测本机写入后约 100~150ms 会被系统写回旧值，所以必须跨过这个窗口再读。
const SETTINGS_VERIFY_MS: u64 = 200;

/// settings 写入后回读不符时的重试次数。
const SETTINGS_RETRY: u32 = 4;

/// 单实例锁的重试次数与间隔。
///
/// App 的「重启守护」是 pkill 后马上 setsid 拉起，旧进程释放锁需要一点时间。
/// 6 次 × 300ms = 最多等 1.8 秒，既不会误判也不拖慢开机。
const SINGLE_WAIT_TRIES: u32 = 6;
const SINGLE_WAIT_MS: u64 = 300;

// ============================ 日志 ============================

fn now_hms() -> String {
    // 只取时分秒：用 date 拉起太贵，这里用一次轻量 date 调用，每秒最多几次，可接受
    let out = Command::new("/system/bin/date").arg("+%H:%M:%S").output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        Err(_) => String::from("--:--:--"),
    }
}

struct Logger {
    debug: bool,
    fp: Option<fs::File>,
    /// 日志体积上限（字节），超过就截断重开，避免 rotate.log 无限膨胀
    limit: u64,
}

impl Logger {
    fn new() -> Self {
        let debug = std::path::Path::new(DEBUG_FLAG).exists();
        Logger { debug, fp: None, limit: 512 * 1024 }
    }

    fn refresh(&mut self) {
        let d = std::path::Path::new(DEBUG_FLAG).exists();
        if d != self.debug {
            self.debug = d;
            self.say(if d { "debug 输出 已开启" } else { "debug 输出 已关闭" });
        }
    }

    /// 超过上限就把旧日志截成后半段，防止无限增长
    fn rotate_if_needed(&mut self) {
        if let Ok(md) = fs::metadata(LOG) {
            if md.len() > self.limit {
                self.fp = None;
                if let Ok(txt) = fs::read_to_string(LOG) {
                    let keep: String = txt
                        .lines()
                        .rev()
                        .take(400)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect::<Vec<_>>()
                        .join("\n");
                    let _ = fs::write(LOG, format!("{}\n", keep));
                }
            }
        }
    }

    fn write(&mut self, s: &str) {
        self.rotate_if_needed();
        if self.fp.is_none() {
            self.fp = fs::OpenOptions::new().create(true).append(true).open(LOG).ok();
        }
        if let Some(f) = self.fp.as_mut() {
            let _ = writeln!(f, "{}", s);
            let _ = f.flush();
        }
    }

    fn info(&mut self, msg: &str) {
        let s = format!("{} {}", now_hms(), msg);
        self.write(&s);
    }

    /// 无条件写（状态迁移用，debug 关掉也记，方便用户看进/出游戏）
    fn say(&mut self, msg: &str) {
        self.info(msg);
    }
}

// ============================ 系统命令 ============================

struct Cmd {
    log: Logger,
}

impl Cmd {
    /// 阻塞等待若干毫秒。
    ///
    /// 用于 `rebuild_lock`：`settings put` 与 `wm user-rotation lock`
    /// 之间必须留间隔，否则 WindowManager 校验读到的还是旧 settings 值，
    /// 会把 `mUserRotation` 归零，屏幕闪一下弹回。
    fn wait_ms(&mut self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    /// 执行命令，返回退出码（-1 表示启动失败）。
    ///
    /// 只在**非 0** 时才写日志：正常成功的 `cmd[rc=0] ...` 会以 80ms 一轮
    /// 把 rotate.log 刷成几百行（实测 30 秒 123 行全是成功的 rc=0），
    /// 对排障毫无帮助还挤掉真正的关键行。
    fn run(&mut self, prog: &str, args: &[&str]) -> i32 {
        let out = Command::new(prog).args(args).output();
        match out {
            Ok(o) => {
                let rc = o.status.code().unwrap_or(-1);
                if rc != 0 {
                    let full = format!("{} {}", prog, args.join(" "));
                    self.log.write(&format!("cmd[rc={}] {}", rc, full));
                    let err = String::from_utf8_lossy(&o.stderr);
                    let err = err.trim();
                    if !err.is_empty() {
                        self.log.write(&format!("cmd: {}", err));
                    }
                }
                rc
            }
            Err(e) => {
                let full = format!("{} {}", prog, args.join(" "));
                self.log.write(&format!("cmd[spawn-err] {} => {}", full, e));
                -1
            }
        }
    }

    /// 执行并取 stdout（去首尾空白）
    fn capture(&mut self, prog: &str, args: &[&str]) -> Option<String> {
        match Command::new(prog).args(args).output() {
            Ok(o) if o.status.success() => {
                Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
            }
            _ => None,
        }
    }

    fn settings_get(&mut self, key: &str) -> Option<String> {
        self.capture("/system/bin/settings", &["get", "system", key])
    }

    /// 写 system settings 并回读校验，不符就重写。
    ///
    /// 不能写完固定 sleep 一段了事：实测本机在写入后约 100~150ms 会把
    /// `user_rotation` 写回旧值（RotationButtonController 在纠正「用户要解锁」的
    /// 假象）。固定睡 120ms 恰好落在这个窗口里，`wm user-rotation lock N` 读到
    /// 的还是旧值，于是判定不一致并把 `mUserRotation` 归零 —— 屏幕卡在竖屏。
    /// 所以改成写完回读、不符重写，不靠猜时长。
    fn settings_put_verified(&mut self, key: &str, val: &str) -> bool {
        for _ in 0..SETTINGS_RETRY {
            self.run("/system/bin/settings", &["put", "system", key, val]);
            self.wait_ms(SETTINGS_VERIFY_MS);
            if self.settings_get(key).as_deref() == Some(val) {
                return true;
            }
        }
        false
    }
}

// ============================ 配置 ============================

#[derive(Clone, Debug)]
struct GameCfg {
    pkg: String,
    /// 1 = 充电口朝左（ROTATION_270）；3 = 充电口朝右（ROTATION_90）；0 = 未配置
    dir: i32,
    /// 目标刷新率，0 = 跟随全局
    fps: i32,
    /// -1 = 所有用户
    user: i32,
}

fn load_games() -> HashMap<String, GameCfg> {
    // key = "pkg" 与 "pkg@user"，用于分身优先匹配
    let mut m: HashMap<String, GameCfg> = HashMap::new();
    let mut txt = match fs::read_to_string(CONF) {
        Ok(t) => t,
        Err(_) => return m,
    };
    // 去掉 UTF-8 BOM：Windows 上的编辑器保存时常带，会导致第一行
    // 包名前面多一个不可见字符、整行匹配不上（真机踩过）。
    if txt.starts_with('\u{feff}') {
        txt = txt.trim_start_matches('\u{feff}').to_string();
    }
    for line in txt.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // 去掉行尾注释
        let body = match line.find('#') {
            Some(i) => line[..i].trim(),
            None => line,
        };
        let f: Vec<&str> = body.split_whitespace().collect();
        if f.len() < 2 {
            continue;
        }
        let pkg = f[0].to_string();
        let dir = f.get(1).and_then(|s| s.parse::<i32>().ok()).unwrap_or(1);
        let fps = f.get(2).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
        let user = f.get(3).and_then(|s| s.parse::<i32>().ok()).unwrap_or(-1);
        // 方向语义：0=竖屏 1=横屏 2=反向竖屏 3=反向横屏
        // 0 现在是合法值（竖屏），不能再当「未配置」跳过；
        // 越界值归一化到 1，避免手改配置写错导致整行失效。
        let dir = parse::normalize_dir(dir);
        let cfg = GameCfg { pkg: pkg.clone(), dir, fps, user };
        if user < 0 {
            m.insert(pkg, cfg);
        } else {
            m.insert(format!("{}@{}", pkg, user), cfg);
        }
    }
    m
}

fn find_game<'a>(
    games: &'a HashMap<String, GameCfg>,
    pkg: &str,
    user: i32,
) -> Option<&'a GameCfg> {
    // 分身配置优先
    if let Some(c) = games.get(&format!("{}@{}", pkg, user)) {
        return Some(c);
    }
    games.get(pkg)
}

/// 从设备支持的档位里挑一个：优先精确匹配，否则取不高于目标的最高档，
/// 目标比所有档都低时取最低档。`supported` 为降序。
fn pick_mode(supported: &[(i32, u32)], want: i32) -> Option<(i32, u32)> {
    if supported.is_empty() {
        return None;
    }
    if let Some(&(r, m)) = supported.iter().find(|(r, _)| *r == want) {
        return Some((r, m));
    }
    if let Some(&(r, m)) = supported.iter().find(|(r, _)| *r < want) {
        return Some((r, m));
    }
    supported.last().copied()
}

// ============================ 解析辅助 ============================

/// 从 `dumpsys window displays`（主屏段）里取 `mRotation=N`。
fn parse_display_rotation(dump: &str) -> Option<i32> {
    for line in dump.lines() {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("mRotation=") {
            // mRotation=1 mDeferredRotationPauseCount=0
            let v = rest.split_whitespace().next()?.parse::<i32>().ok()?;
            if (0..=3).contains(&v) {
                return Some(v);
            }
        }
    }
    None
}

// ============================ 状态机 ============================

struct Daemon {
    cmd: Cmd,
    games: HashMap<String, GameCfg>,
    games_mtime: Option<std::time::SystemTime>,
    locked: bool,
    /// 当前锁定的是哪个游戏（用于识别「离开游戏」）
    locked_pkg: String,
    /// 小窗保持：游戏变小窗时不释放，只保持
    window_hold: bool,
    unknown_rounds: u32,
    /// 已应用的刷新率，避免重复下发
    cur_fps: i32,
    /// 全局强锁档位（0 = 关），来自 FORCE_FPS
    force_fps: i32,
    /// 强锁模式，`diehot` = 无条件反复压住
    force_mode: String,
    force_mtime: Option<(Option<std::time::SystemTime>, Option<std::time::SystemTime>)>,
    /// 设备支持的 (帧率, mode id)，降序缓存
    supported: Vec<(i32, u32)>,
    /// 当前已强锁到的档位（0 = 没在强锁）
    force_applied: i32,
    /// 游戏内 fps 已应用到的档位（0 = 没应用）
    ///
    /// 必须与 `force_applied` 分开：两者共用一份状态时，全局强锁关着的那一侧
    /// 会在每轮把对方的记录清零，导致日志在「已关闭 / 120Hz」之间反复刷、
    /// 并让节流判断失效（每轮都重新下发命令）。
    game_fps_applied: i32,
    /// 游戏内锁帧的独立节流时刻（与全局强锁的 last_force 互不干扰）
    last_game_force: Option<Instant>,
    /// 当前前台游戏的 uid（用于 1039 per-UID 帧率覆盖）
    fg_game_uid: Option<i32>,
    /// 已下发的 per-UID 覆盖 uid -> fps。
    ///
    /// 必须用表而不是单个 (uid, fps)：切游戏时旧 UID 的 1039 覆盖不会自己消失，
    /// 只记最后一组的话，前一个游戏的覆盖永远追不回来、只能等 SurfaceFlinger 自己老化。
    uid_override: std::collections::HashMap<i32, i32>,
    /// 识别到的 ROM 家族（决定方向锁定的兜底顺序）
    rom: parse::RomFamily,
    /// 设备上 `set-ignore-orientation-request` 是否真的能改（启动时探测）
    ignore_ok: bool,
    /// 已下发的 compat 覆盖集合 (包名, 项名, 是否启用)
    compat_applied: std::collections::HashSet<(String, String, bool)>,
    /// 上次无条件下发时刻（diehot 限速）
    last_force: Option<Instant>,
    /// 当前锁定写入的 rotation 值（1 或 3），供每轮核验
    applied_rot: i32,
    /// 连续多少轮核验失败（HyperOS 把 user_rotation 顶回 0）
    rot_miss_rounds: u32,
    /// 上次核验/纠正时刻，避免每 80ms 都跑 dumpsys
    last_rot_check: Option<Instant>,
    /// 上次重新上锁时刻（重锁冷却，防止压不住时每轮重下一整套命令）
    last_relock: Option<Instant>,
    /// 检测到游戏但还没上锁时的「首次看到」时刻。
    ///
    /// 为什么要延迟上锁：游戏刚启动那几秒进程还在初始化，会自己往
    /// `settings.system.user_rotation` 写值（实测 COD 冷启动会写成 0）。
    /// 我们在它写之前就锁，写完就覆盖了锁定状态，于是每一轮校正都触发
    /// RotationButtonController 归零，屏幕 0↔90 反复跳。
    /// 等游戏稳定（约 3 秒不再变）再锁，一次就成。
    pending_since: Option<Instant>,
    /// 上一轮观察到的屏幕方向，用于判断游戏是否已稳定
    pending_rot: Option<i32>,
    /// 锁定前用户原本的自动旋转设置（"0"/"1"），退出时还原。
    /// v1.0.3 就有这个字段，删掉后退出游戏无法恢复用户原本的旋转偏好。
    orig_acc: Option<String>,
    /// diag 行节流时刻
    last_diag: Option<Instant>,
    /// 本次锁定开始时刻。用于「锁定初期允许补写 settings」的时间窗口。
    locked_at: Option<Instant>,
    /// 灭屏期间是否已经释放过 fixed（亮屏后需要重建）。
    screen_off_released: bool,
    /// 「第一次发现无前台任务」的时刻，用于按时间宽限。
    unknown_since: Option<Instant>,
    /// 「被浮层遮挡」日志节流时刻。
    /// 这条原本每 80ms 打一次，从状态栏下拉停留时会刷出几十行，
    /// 把真正的关键行挤掉，排查时毫无用处。
    last_obj_log: Option<Instant>,
    /// `dumpsys power` 结果缓存 (采样时刻, 是否亮屏)
    awake_cache: Option<(Instant, bool)>,
    /// 上次 `accelerometer_rotation` 核验时刻
    last_acc_check: Option<Instant>,
    /// 上次写心跳文件时刻
    last_beat: Option<Instant>,
}

impl Daemon {
    fn new() -> Self {
        Daemon {
            cmd: Cmd { log: Logger::new() },
            games: HashMap::new(),
            games_mtime: None,
            locked: false,
            locked_pkg: String::new(),
            window_hold: false,
            unknown_rounds: 0,
            cur_fps: 0,
            force_fps: 0,
            force_mode: String::new(),
            force_mtime: None,
            supported: Vec::new(),
            force_applied: 0,
            game_fps_applied: 0,
            last_game_force: None,
            fg_game_uid: None,
            uid_override: std::collections::HashMap::new(),
            rom: parse::RomFamily::Aosp,
            ignore_ok: false,
            compat_applied: std::collections::HashSet::new(),
            last_force: None,
            applied_rot: 0,
            rot_miss_rounds: 0,
            last_rot_check: None,
            last_relock: None,
            pending_since: None,
            pending_rot: None,
            orig_acc: None,
            last_diag: None,
            last_obj_log: None,
            locked_at: None,
            screen_off_released: false,
            unknown_since: None,
            awake_cache: None,
            last_acc_check: None,
            last_beat: None,
        }
    }

    /// 读全局强锁配置。两个文件都按 mtime 缓存，没变就不重读。
    fn reload_force_if_changed(&mut self) {
        let m1 = fs::metadata(FORCE_FPS).and_then(|m| m.modified()).ok();
        let m2 = fs::metadata(FPS_MODE).and_then(|m| m.modified()).ok();
        let key = (m1, m2);
        if self.force_mtime == Some(key) {
            return;
        }
        self.force_mtime = Some(key);

        let fps = fs::read_to_string(FORCE_FPS)
            .ok()
            .and_then(|s| s.trim().parse::<i32>().ok())
            .unwrap_or(0);
        let mode = fs::read_to_string(FPS_MODE)
            .ok()
            .map(|s| s.trim().to_string())
            .unwrap_or_default();

        if fps != self.force_fps || mode != self.force_mode {
            self.force_fps = fps;
            self.force_mode = mode;
            self.supported.clear();
            self.force_applied = 0;
            self.last_force = None;
            self.cmd.log.info(&format!(
                "强锁帧率 {} (mode={})",
                if fps > 0 { format!("{}Hz", fps) } else { "关闭".into() },
                if self.force_mode.is_empty() { "normal" } else { &self.force_mode }
            ));
        }
    }

    fn reload_config_if_changed(&mut self) {
        let mtime = fs::metadata(CONF).and_then(|m| m.modified()).ok();
        if mtime != self.games_mtime {
            self.games = load_games();
            self.games_mtime = mtime;
            self.cmd.log.info(&format!("conf 加载 {} 个应用", self.games.len()));
        }
    }

    /// 清理旧版遗留的预置列表（只做一次）。
    ///
    /// 背景：v1.3.x 及更早的 `customize.sh` 会把 `preset_games.conf` 里
    /// 33 条全量拷进 `games.conf`，用户一款没装也显示「已配置（33）」。
    /// v1.4.0 起默认不再预置任何游戏，但**老用户升级**不会重跑安装脚本，
    /// 那份 33 条会一直留着，所以这里补一刀。
    ///
    /// 判定很保守：只有当条目全部命中「预置列表里的包名」且**本机都没装**
    /// 时才删。用户自己加过的游戏、或确实装了的，一律不动。
    fn prune_uninstalled_once(&mut self) {
        let marker = format!("{}/.pruned", DATA);
        if std::path::Path::new(&marker).exists() {
            return;
        }
        let _ = fs::write(&marker, "1");

        // 拿本机已装包名集合
        let out = match self.cmd.capture("/system/bin/pm", &["list", "packages"]) {
            Some(s) => s,
            None => return,
        };
        let installed: std::collections::HashSet<String> = out
            .lines()
            .filter_map(|l| l.trim().strip_prefix("package:").map(|s| s.to_string()))
            .collect();
        if installed.is_empty() {
            return;
        }

        let txt = match fs::read_to_string(CONF) {
            Ok(t) => t,
            Err(_) => return,
        };
        let mut kept: Vec<String> = Vec::new();
        let mut dropped = 0usize;
        for line in txt.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                kept.push(line.to_string());
                continue;
            }
            let pkg = t.split_whitespace().next().unwrap_or("");
            if pkg.is_empty() || installed.contains(pkg) {
                kept.push(line.to_string());
            } else {
                dropped += 1;
            }
        }
        if dropped > 0 {
            let body = kept.join("\n") + "\n";
            if fs::write(CONF, body).is_ok() {
                self.cmd.log.info(&format!(
                    "已清理 {} 条本机未安装的游戏配置（旧版预置残留，只做一次）",
                    dropped
                ));
                self.games = load_games();
                self.games_mtime = fs::metadata(CONF).and_then(|m| m.modified()).ok();
            }
        }
    }

    /// 读取当前任务栈
    fn tasks(&mut self) -> Option<Vec<parse::Task>> {
        let dump = self
            .cmd
            .capture("/system/bin/dumpsys", &["activity", "activities"])?;
        if !dump.contains("Display #0") {
            return None;
        }
        Some(parse::parse_tasks(&dump))
    }

    /// 当前前台全屏任务包名（轻量：只给 enforce_rot 的闸门用）。
    ///
    /// 与 tick 里的完整判断不同，这里不需要 uid/user，只要能回答
    /// 「前台是不是还锁着那个应用」。
    fn front_pkg(&mut self) -> Option<String> {
        let tasks = self.tasks()?;
        if let Some(t) = parse::top_fullscreen(&tasks) {
            return Some(t.pkg.clone());
        }
        // 被状态栏/浮层遮挡时，任务仍在栈首，按它算
        parse::obscured_fullscreen(&tasks).map(|t| t.pkg.clone())
    }

    /// 屏幕是否亮着（AWAKE_TTL_MS = 6 秒缓存）。
    ///
    /// v1.7.0 及以前每个主循环、每次 enforce_rot 都跑一次 `dumpsys power`，
    /// 80ms 一轮时等于每秒 20+ 次，纯属白烧 CPU。这里缓存 AWAKE_TTL_MS，
    /// 亮灭屏最多晚 2 秒感知，足够。
    fn awake(&mut self) -> bool {
        if let Some((t, v)) = self.awake_cache {
            if t.elapsed() < Duration::from_millis(AWAKE_TTL_MS) {
                return v;
            }
        }
        let v = match self.cmd.capture("/system/bin/dumpsys", &["power"]) {
            Some(s) => {
                let mut r = true;
                for line in s.lines() {
                    if let Some(v) = line.trim().strip_prefix("mWakefulness=") {
                        r = v.starts_with("Awake");
                        break;
                    }
                }
                r
            }
            None => true,
        };
        self.awake_cache = Some((Instant::now(), v));
        v
    }

    // ---------------- 方向读取 ----------------

    /// 读前台应用自己声明的方向（SCREEN_ORIENTATION_*）。
    ///
    /// 应用硬声明 `SCREEN_ORIENTATION_LANDSCAPE` 时，Android 框架会优先用
    /// 应用的请求，并把 `user_rotation` 同步成应用方向；此时单靠
    /// `wm user-rotation lock 3` 会被拉回 90（真机实测）。
    ///
    /// 另有 `SCREEN_ORIENTATION_NOSENSOR`：**从锁屏/后台回来时**，
    /// 框架会把声明重置成这个值，屏幕于是回到默认方向。
    /// 这就是「玩着玩着突然翻一下」的真正来源——必须在检测到它时
    /// 主动重建一次锁定，光靠 `enforce_rot` 重写 settings 不够。
    ///
    /// 连续读 3 次取最后一次有效值：刚切到游戏那一两百毫秒内，
    /// mCurrentAppOrientation 可能还是上一个应用（桌面）留下的值。
    fn read_app_orientation(&mut self) -> Option<parse::AppOrientation> {
        let mut last = None;
        for _ in 0..3 {
            if let Some(dump) = self.main_display_dump() {
                for line in dump.lines() {
                    let t = line.trim_start();
                    if let Some(rest) = t.strip_prefix("mCurrentAppOrientation=") {
                        let v = rest.split_whitespace().next().unwrap_or("");
                        last = Some(parse::AppOrientation::parse(v));
                        break;
                    }
                }
            }
            if last != Some(parse::AppOrientation::Unspecified) {
                break;
            }
            thread::sleep(Duration::from_millis(60));
        }
        last
    }

    /// 从 sensorservice 的最近事件里读 `device_orient` 的最新值。
    ///
    /// 输出形如：
    /// ```text
    /// device_orient  Non-wakeup: last 705 events
    /// 	 1 (ts=..., wall=...) 2.00,
    /// ```
    /// 取该段里序号最大的一行（即最新事件）。
    fn read_device_orient(&mut self) -> Option<i32> {
        let dump = self.cmd.capture("/system/bin/dumpsys", &["sensorservice"])?;
        let mut in_sect = false;
        let mut latest: Option<i32> = None;
        for line in dump.lines() {
            if line.contains("device_orient") && line.contains("last") {
                in_sect = true;
                latest = None;
                continue;
            }
            if in_sect {
                let t = line.trim();
                if t.is_empty() {
                    continue;
                }
                // 事件行：序号 (ts=... wall=...) 值,
                if t.contains("(ts=") {
                    if let Some(paren) = t.find(')') {
                        let rest = t[paren + 1..].trim();
                        let v = rest
                            .split(|c: char| c == ',' || c.is_whitespace())
                            .find(|s| !s.is_empty())
                            .and_then(|s| s.parse::<f64>().ok());
                        if let Some(v) = v {
                            latest = Some(v as i32);
                        }
                        continue;
                    }
                }
                // 遇到非事件行就结束该段
                if !t.starts_with(char::is_numeric) {
                    in_sect = false;
                }
            }
        }
        latest
    }

    /// 只取主屏（displayId=0）那一段的 display dump。
    ///
    /// `dumpsys window displays` 会把所有 display 都打出来：影子屏 / 副屏的
    /// 段在前，主屏段在后（真机实测：影子屏 displayId=2 排在第一个）。
    /// 不切段就取第一个匹配，会拿副屏的 mRotation 当主屏方向 ——
    /// 锁 270 而副屏停 0 时，enforce_rot 会误判「方向没生效」反复重建。
    fn main_display_dump(&mut self) -> Option<String> {
        let dump = self.cmd.capture("/system/bin/dumpsys", &["window", "displays"])?;
        if dump.trim().is_empty() {
            return None;
        }
        let mut out = String::new();
        let mut in_main = false;
        let mut saw_header = false;
        for line in dump.lines() {
            let t = line.trim_start();
            // 段头：`Display: mDisplayId=N (organized)`
            if let Some(rest) = t.strip_prefix("Display: mDisplayId=") {
                saw_header = true;
                let id: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                in_main = id == "0";
                continue;
            }
            if in_main {
                out.push_str(line);
                out.push('\n');
            }
        }
        if !saw_header {
            // 某些系统版本的 dumpsys 没有该段头：回退到全文，避免返回空引发误判
            return Some(dump);
        }
        if out.is_empty() {
            None
        } else {
            Some(out)
        }
    }

    /// mProposedRotation 只在 0..3 时可信：本机（HyperOS + acc=0）常态 -1。
    fn read_proposed_rotation(&mut self) -> Option<i32> {
        let dump = self.main_display_dump()?;
        for line in dump.lines() {
            let t = line.trim_start();
            if let Some(rest) = t.strip_prefix("mProposedRotation=ROTATION_") {
                let v = rest.trim().parse::<i32>().ok()?;
                return if (0..=3).contains(&v) { Some(v) } else { None };
            }
        }
        None
    }

    /// 读主屏实际 rotation（0..3），用于核验锁是否真的生效。
    fn read_display_rotation(&mut self) -> Option<i32> {
        let dump = self.main_display_dump()?;
        parse_display_rotation(&dump)
    }

    /// 主屏当前是否处于 `fixed-to-user-rotation` 钉死状态。
    ///
    /// 只在「上次异常退出留下脏锁」的判定里用，不能拿去当核验依据：
    /// 正常锁定期间它一直为 true。
    fn is_fixed_to_user_rotation_on(&mut self) -> bool {
        let out = match self
            .cmd
            .capture("/system/bin/wm", &["fixed-to-user-rotation"])
        {
            Some(s) => s,
            None => return false,
        };
        // 输出形如 `fixed-to-user-rotation enabled` / `default`
        out.trim_end().ends_with("enabled")
    }

    // ---------------- 锁定/释放 ----------------

    /// 锁定横屏。
    ///
    /// 关键修正：
    /// - `set-ignore-orientation-request` 在 HyperOS 上无效，只作为「尽力而为」下发，
    ///   不再指望它压住应用的方向请求
    /// - 真正生效的是 `fixed-to-user-rotation enabled_if_no_auto_rotation`
    ///   + `accelerometer_rotation 0` + `wm user-rotation lock N`
     /// 应用方向锁定（横竖屏统一，一套命令搞定）。
    ///
    /// 依据 AOSP 源码 `DisplayRotation.rotationForOrientation`：
    /// ```java
    /// int rotationForOrientation(int orientation, int lastRotation) {
    ///     if (isFixedToUserRotation()) {
    ///         return mUserRotation;    // 直接返回，忽略应用请求/传感器/一切
    ///     }
    ///     ...
    /// ```
    /// 所以 `fixed-to-user-rotation enabled` 本身就是绝对锁，四种方向全适用，
    /// 不需要 compat，也不需要按横竖屏分两条路径。
    ///
    /// 三个源码级细节（都是之前踩过的坑）：
    ///
    /// 1. **只能用 `enabled`，不能 `enabled_if_no_auto_rotation`**
    ///    ```java
    ///    case FIXED_TO_USER_ROTATION_IF_NO_AUTO_ROTATION:
    ///        return false;    // 支持自动旋转的机器上等于没开
    ///    ```
    /// 2. **`set-ignore-orientation-request` 必须是 `false`**
    ///    设 `true` 会让显示层「忽略应用方向请求并把固定方向应用放进 letterbox」，
    ///    结果是黑边而不是全屏。我们要全屏 + 方向钉死，所以 false。
    /// 3. **`wm user-rotation lock N` 必须紧跟 `settings put system user_rotation N`**
    ///
    ///    这是 2026-12-13 真机排查出的**最关键一条**，也是之前反复抖动的真正根因。
    ///
    ///    HyperOS 的 `RotationButtonController` 会校验 settings 与内存是否一致：
    ///    发 `wm user-rotation lock 3` 时，如果 `settings.user_rotation` 还是 0，
    ///    它会认为「用户想解锁」，在 1 秒内把 `mUserRotation` 归 0，
    ///    屏幕转一下又弹回，看起来就是「竖横来回跳」。
    ///
    ///    实测对照（同一台机器、同一个游戏）：
    ///    ```
    ///    # 反例：settings 还是 0
    ///    wm user-rotation lock 3        → mUserRot=270，1 秒后归 0，抖动
    ///
    ///    # 正例：先对齐 settings
    ///    settings put system user_rotation 3
    ///    wm user-rotation lock 3        → mUserRot=270，60 秒零变化
    ///    ```
    ///
    ///    所以**顺序不能改**：settings 在前，wm lock 在后。
    ///    核验时也不必看 settings，只看屏幕实际角度和 fixed 开关即可
    ///    （settings 只是给 RotationButtonController 对齐用的）。
    fn apply_lock(&mut self, dir: i32) {
        let rot = parse::normalize_dir(dir);

        // 记录原始 acc，退出时还原
        if self.orig_acc.is_none() {
            self.orig_acc = self.cmd.settings_get("accelerometer_rotation");
        }

        // compat 那套会引入 letterbox、且与 fixed 方案重复，全部关掉
        if let Some(pkg) = self.locked_pkg_for_compat() {
            let pkg = pkg.as_str();
            self.set_compat("OVERRIDE_ANY_ORIENTATION", pkg, false);
            self.set_compat("OVERRIDE_UNDEFINED_ORIENTATION_TO_PORTRAIT", pkg, false);
            self.set_compat(
                "OVERRIDE_LANDSCAPE_ORIENTATION_TO_REVERSE_LANDSCAPE",
                pkg,
                false,
            );
        }

        // 锁定序列统一走 rebuild_lock（顺序与 enforce_rot 的校正共用一份实现）
        self.rebuild_lock(rot);
        // 记录锁定起点，供 enforce_rot 判断「是否还在初期窗口内」
        self.locked_at = Some(Instant::now());

        self.applied_rot = rot;
        self.rot_miss_rounds = 0;
        self.last_rot_check = Some(Instant::now());
        // 刚锁完，让下一轮立刻核验一次 acc（之后按 ACC_CHECK_MS 节流）
        self.last_acc_check = None;
    }

    /// 当前要应用 compat 的包名（游戏配置值；manual 模式返回当前前台游戏）。
    fn locked_pkg_for_compat(&self) -> Option<String> {
        if self.locked_pkg.is_empty() || self.locked_pkg.starts_with("@manual") {
            None
        } else {
            Some(self.locked_pkg.clone())
        }
    }

    /// 给指定包开/关某一项 compat 方向覆盖。
    ///
    /// 用到的三项（都在 AOSP 官方文档里）：
    /// - `OVERRIDE_ANY_ORIENTATION`（265464455）：允许下面两项突破活动自身的
    ///   `screenOrientation` 声明。没有它，声明了 LANDSCAPE 的游戏改不动。
    /// - `OVERRIDE_UNDEFINED_ORIENTATION_TO_PORTRAIT`（265452344）：强制竖屏。
    /// - `OVERRIDE_LANDSCAPE_ORIENTATION_TO_REVERSE_LANDSCAPE`（266124927）：横屏翻 180°。
    ///
    /// **重要**：compat 变化对**已在运行的进程**不生效（实测：不重启游戏
    /// 仍是原方向；`am force-stop` 后再启动才变）。所以启动时会预置一遍，
    /// 运行中再改则需重启游戏。这里按 (包名, 项名) 记录已下发状态，避免重复。
    fn set_compat(&mut self, name: &str, pkg: &str, enable: bool) {
        let want = (pkg.to_string(), name.to_string(), enable);
        if self.compat_applied.contains(&want) {
            return;
        }
        let act = if enable { "enable" } else { "disable" };
        let rc = self.cmd.run("/system/bin/am", &["compat", act, name, pkg]);
        if rc == 0 {
            self.compat_applied.insert(want);
            // 自己开启的项写进自有名单，卸载/清理时只动这些
            if enable {
                self.record_owned_compat(name, pkg);
            } else {
                self.forget_owned_compat(name, pkg);
            }
            if self.cmd.log.debug {
                self.cmd
                    .log
                    .write(&format!("compat {} {} {}", act, name, pkg));
            }
        } else {
            self.cmd
                .log
                .info(&format!("compat {} {} 失败 rc={}", act, name, rc));
        }
    }

    /// 记录 / 移除本模块开启的 compat 项（追加去重，避免每次全量重写）。
    fn record_owned_compat(&mut self, name: &str, pkg: &str) {
        let line = format!("{} {}", name, pkg);
        let cur = fs::read_to_string(OWNED_COMPAT).unwrap_or_default();
        if cur.lines().any(|l| l.trim() == line) {
            return;
        }
        let mut next = cur;
        if !next.is_empty() && !next.ends_with('\n') {
            next.push('\n');
        }
        next.push_str(&line);
        next.push('\n');
        let _ = fs::write(OWNED_COMPAT, next);
    }

    fn forget_owned_compat(&mut self, name: &str, pkg: &str) {
        let line = format!("{} {}", name, pkg);
        let cur = match fs::read_to_string(OWNED_COMPAT) {
            Ok(s) => s,
            Err(_) => return,
        };
        let kept: Vec<&str> = cur.lines().filter(|l| l.trim() != line).collect();
        let mut next = kept.join("\n");
        if !next.is_empty() {
            next.push('\n');
        }
        let _ = fs::write(OWNED_COMPAT, next);
    }

    /// 退出游戏时清掉所有 compat 覆盖，避免残留影响其它应用。
    fn clear_compat(&mut self) {
        let items: Vec<_> = self.compat_applied.iter().cloned().collect();
        for (pkg, name, enable) in items {
            if enable {
                let rc = self.cmd.run(
                    "/system/bin/am",
                    &["compat", "disable", &name, &pkg],
                );
                if rc == 0 {
                    self.compat_applied.remove(&(pkg, name, true));
                }
            }
        }
    }

    /// 每轮核验锁是否还在。
    ///
    /// 要解决的两个独立问题：
    /// 1. HyperOS 的 RotationButtonController 会在 0.4~0.6s 内把 `user_rotation`
    ///    写回 0（非横屏应用上尤其明显）→ 核对 settings 并重写
    /// 2. **settings 写对了但屏幕就是没转**（应用声明 SCREEN_ORIENTATION_LANDSCAPE
    ///    时框架会强制 90）→ 必须核对真实 mRotation，不能只看 settings
    ///
    /// 第 2 条是之前漏掉的：旧代码只在 `rot_miss_rounds > 0` 时才查真实方向，
    /// 而 settings 正确时计数一直是 0，检查被跳过 → 「锁了 270 却停在 90」永远发现不了。
     /// 每轮核验锁定状态。
    ///
    /// **设计原则：只在「真的丢了」时才重建，平时一条命令都不发。**
    ///
    /// 之前这里每 300ms 核对 `settings get user_rotation` 并重写，
    /// 是「竖横来回跳」的直接原因：
    /// - `mUserRotation` 是 WindowManager 内存里的值，`wm user-rotation lock N`
    ///   才改它；`settings` 里的 `user_rotation` 只是持久化副本，
    ///   对 default display 的 `restoreSettings` 直接 return，**不生效**。
    /// - 而 HyperOS 的 RotationButtonController 会不时把 settings 那个值写回 0，
    ///   于是我们「看到 0 → 重写 → 又被写回 0 → 再重写」，
    ///   每轮都在发命令，屏幕在两个角度之间来回切。
    ///
    /// 现在只看三件事，且都不看 settings：
    /// 1. `mFixedToUserRotation=true`（锁的总开关还在）
    /// 2. `mIgnoreOrientationRequest=false`（没被切成 letterbox 模式）
    /// 3. `mCurrentRotation == 目标`
    /// 三者都对就什么都不做；有一个不对才整套重下发。
    ///
    /// 核验间隔 3 秒：足够快（用户感知不到），又不会和系统抢。
     /// 每轮核验锁定状态。
    ///
    /// **核心策略：只补 settings，不轻易重下发 wm 命令。**
    ///
    /// ## 抖动的真正机制（2026-12-13 真机定位）
    ///
    /// 冷启动游戏时，游戏进程会自己写 `settings.user_rotation = 0`。
    /// 此时 WindowManager 内存里的 `mUserRotation` 还是我们设的目标值，
    /// 两者不一致 → HyperOS 的 `RotationButtonController` 判定
    /// 「用户在要求解锁」，就把 `mUserRotation` 也归 0。
    /// 我们下一轮又把 `mUserRotation` 拉回目标值，它再归零 ——
    /// 于是每 3 秒一轮，用户看到的就是「竖横来回跳」。
    ///
    /// 实测证据（同一台机器、同一个游戏）：
    /// ```
    /// 冷启动后 lockd 锁定：rot 0→90→0→90 … 60 秒变化 38 次
    /// 游戏运行稳定后再锁： rot=90 恒定，90 秒变化 0 次
    /// ```
    /// 唯一差别就是「游戏启动期间在写 settings」。
    ///
    /// ## 解法
    ///
    /// 每轮只做低成本的一致性修复，**按代价从小到大**：
    ///
    /// 1. `settings.user_rotation` 被改了 → 写回目标值（不碰 wm，不引起屏幕变化）
    ///    AOSP 的 `restoreSettings` 对 default display 直接 return，
    ///    写 settings 不会改变屏幕，但能让 RotationButtonController 判定一致。
    /// 2. `accelerometer_rotation` 被开了 → 关掉（同上，代价极低）
    /// 3. `fixed-to-user-rotation` 丢了 → 重设（这条会引起一次方向校正，仅在真丢时做）
    /// 4. 屏幕实际角度不符且**连续多轮**不符 → 才整套重下发，且带退避
    ///
    /// 第 4 条带阈值的原因：冷启动那几秒游戏自己在动，
    /// 我们一看到不符就重下发，只会加剧抖动。
    /// 等它自己稳定下来，往往就对了。
     /// 每轮核验锁定状态。
    ///
    /// ## 最重要的一条：**绝不在锁定期间反复写 settings**
    ///
    /// HyperOS 的 `RotationButtonController` 监听 `settings.system.user_rotation`
    /// 的**变更事件**：只要这个值被写入（哪怕写的是同一个值），它就认为
    /// 「用户在动方向」，随即把 WindowManager 内存里的 `mUserRotation` 归 0。
    ///
    /// 实测（2026-12-13，Redmi K90 / HyperOS）：
    /// ```
    /// 锁定后每 2 秒 settings put user_rotation 1
    ///   → 每 2 秒 mUserRotation 被归 0，屏幕 0↔90 反复跳，90 秒变 86 次
    ///
    /// 锁定后只写一次，之后完全不碰
    ///   → rot=90 / 270 恒定，30 秒零变化
    /// ```
    ///
    /// 所以这个函数在正常情况下**一条写命令都不发**，只做只读核验。
    ///
    /// ## 另一个结论：游戏冷启动自己就能站稳
    ///
    /// 不干预时，COD 冷启动 1 秒后即到 `rot=90`，60 秒零变化。
    /// 之前「冷启动抖动」全是本模块自己写 settings 造成的。
    ///
    /// ## 只在真丢了才重建
    ///
    /// 判据（全部只读）：
    /// 1. `mFixedToUserRotation=true`
    /// 2. `mUserRotationMode=USER_ROTATION_LOCKED`
    /// 3. `mIgnoreOrientationRequest` 不是 true（null 与 false 等价）
    /// 4. `mCurrentRotation == 目标`
    ///
    /// 前三条任一不满足 → 说明锁定被外部重置了，重下发一次。
    /// 第 4 条连续 5 轮（约 10 秒）不满足 → 才重下发，避免瞬时波动误判。
     /// 每轮核验锁定状态。**响应速度优先**。
    ///
    /// ## 核心原则
    ///
    /// - `fixed-to-user-rotation enabled` 时，重复发 `wm user-rotation lock N`
    ///   是**安全**的（实测重复发仍 30 秒零变化，因为值没变时 WM 直接返回）。
    /// - 真正会触发 `RotationButtonController` 归零的只有**写 settings**。
    /// - 所以在结构完好时可以高频、单条校正，不用等好几轮。
    ///
    /// ## 三档响应
    ///
    /// | 情况 | 判据 | 动作 | 延迟 |
    /// |---|---|---|---|
    /// | 结构被破坏 | `fixed=false` / `mode!=LOCKED` / letterbox | 完整重建 | 立即 |
    /// | 结构完好但角度偏 | `mCurrentRotation != 目标` | 单发 `wm lock` | 立即 |
    /// | 一切正常 | 全部符合 | 什么都不做 | — |
    ///
    /// 之前这里有三个叠加延迟（等稳定 3s + 核验 2s + 连续 5 轮），
    /// 冷启动到真正锁上要十几秒，退后台回来也要等很久。
    /// 现在改成 300ms 核验一次，角度一偏就立刻单条校正。
     /// 校核锁定是否还在。**只读判断，确认真的丢了才重建。**
    ///
    /// ## 血的教训（2026-12-13，Redmi K90 / HyperOS）
    ///
    /// 这版之前把核验间隔压到 200ms 并在角度不符时立刻重发 `wm lock`，
    /// 结果屏幕每 0.5 秒竖横跳一次，60 秒跳了 100+ 次。
    /// 同一台机器、手工只发一次锁定序列，40 秒纹丝不动。
    ///
    /// 原因：方向锁定不是「设一个值就完事」的静态状态，而是
    /// `DisplayRotation`（内存角度）、`SettingsProvider`（持久值）、
    /// `RotationButtonController`（监听并纠正）三方持续协商的结果。
    /// 我们用命令行从外面戳，每戳一次就触发一串连锁反应。
    /// **戳得越勤，跳得越欢。**
    ///
    /// 所以正确做法只有一条：**锁一次，然后彻底撒手。**
    ///
    /// ## 现在的策略
    ///
    /// - 每 2 秒读一次 `dumpsys`（纯只读，不写任何东西）
    /// - 判据全部取自同一次 dump，避免抖动时读到不同瞬间的假象
    /// - 连续 3 次（约 6 秒）都认为「锁定丢了」才重建一次
    /// - 重建后重新计时，给它足够的观察窗口
    ///
    /// 判据「锁定丢了」= 以下任一：
    /// 1. `mFixedToUserRotation != true`（总开关没了）
    /// 2. `mUserRotationMode != USER_ROTATION_LOCKED`（锁模式没了）
    /// 3. `mIgnoreOrientationRequest == true`（被切进 letterbox）
    fn enforce_rot(&mut self) {
        if !self.locked {
            return;
        }

        // 灭屏期间不干预（屏幕本来就是 rot=0，改它只会白刷命令）
        if !self.awake() {
            return;
        }

        // 每 2.5 秒核验一次。**这是唯一允许的写入触发点，且必须低频。**
        //
        // 注意：以前这里还有一次 front_pkg()（又一次 dumpsys activity）和
        // 一次 read_display_rotation()（第二次 dumpsys window displays），
        // 每 2 秒白跑两条重命令。调用方（tick 的 manual 分支 / handle_foreground_full
        // 的游戏分支）已经确认前台就是锁定目标，不需要再查；角度也从下面这份
        // dump 里直接解析。
        let due = self
            .last_rot_check
            .map(|t| t.elapsed() >= Duration::from_millis(ROT_CHECK_MS))
            .unwrap_or(true);
        if !due {
            return;
        }
        self.last_rot_check = Some(Instant::now());

        let want = self.applied_rot;
        // dumpsys 失败或返回空时直接跳过本轮：不要拿空串去判定 fixed/mode，
        // 否则会把正常锁定误判成结构损坏，引发高频重建和桌面闪动。
        let dump = match self.main_display_dump() {
            Some(d) => d,
            None => return,
        };

        // 三个判据**全部从同一次 dump 读**。
        // 分开多次 dumpsys 读会在抖动时拿到不同瞬间的值，误判成「方向不对」。
        let fixed_on = dump.contains("mFixedToUserRotation=true");
        let mode_locked = dump.contains("mUserRotationMode=USER_ROTATION_LOCKED");
        let letterboxed = dump.contains("mIgnoreOrientationRequest=true");

        // 结构判据 + 实际角度判据。
        //
        // 光看 fixed/mode 不够：实测会出现「fixed=true、mode=LOCKED 都在，
        // 但 mUserRotation 被系统清成 0，屏幕停在竖屏」的僵死状态。
        // 这时只读核验如果只看结构，就永远发现不了问题，屏幕会一直卡错方向。
        //
        // 所以还要比对**实际角度**。但角度不能一偏就重发（那正是抖动的来源），
        // 必须连续确认多次，远超系统重排的时间尺度。
        let actual = parse_display_rotation(&dump);
        let angle_wrong = actual != Some(want);

        let broken = !fixed_on || !mode_locked || letterboxed;
        if !broken && !angle_wrong {
            // 一切正常 —— 什么都不做，这是不抖的前提
            self.rot_miss_rounds = 0;
            return;
        }

        // 结构坏了：2 次（约 4 秒）就能确认，立即修。
        // 只是角度偏：要 10 次（约 20 秒）才动手 —— 这个时间尺度远大于
        // 系统重排、游戏切场景的波动周期，不会误判、不会制造抖动。
        let need = if broken { 2 } else { 10 };
        self.rot_miss_rounds += 1;
        if self.rot_miss_rounds < need {
            return;
        }

        if self.rot_miss_rounds <= 5 {
            self.cmd.log.info(&format!(
                "锁定丢失（fixed={} locked={} letterbox={} rot={:?} want={}），重建",
                fixed_on, mode_locked, letterboxed, actual, want
            ));
        }
        self.rebuild_lock(want);
        self.locked_at = Some(Instant::now());
        self.rot_miss_rounds = 0;
    }

    /// 重建完整的锁定结构（fixed + ignore + settings + lock）。
    ///
    /// **顺序不能改**：settings 必须在 `wm user-rotation lock` 之前写好。
    /// 因为 `wm user-rotation lock N` 之后 HyperOS 会校验
    /// `settings.user_rotation == N`，不一致就归零。
     /// 重建完整的锁定结构。
    ///
    /// ## 顺序：settings → wm lock → **fixed 放最后**
    ///
    /// 这个顺序是 2026-12-13 真机反复验证出来的，两个约束同时成立：
    ///
    /// ### 约束一：`settings` 必须在 `wm user-rotation lock` 之前，且留间隔
    ///
    /// `settings put` 走 SettingsProvider 异步落盘，`wm user-rotation lock N`
    /// 会立刻读 settings 校验一致性。两条紧挨着发，WindowManager 读到的还是
    /// 旧值（通常 0），判定「不一致」→ 立即把 `mUserRotation` 归零。
    ///
    /// ### 约束二：`fixed-to-user-rotation enabled` 必须放在 `wm lock` 之后
    ///
    /// 这是修「打开游戏先闪一下竖屏」的关键。
    ///
    /// `fixed=enabled` 一开启，显示层就立刻只认内存里的 `mUserRotation`。
    /// 如果这时 `mUserRotation` 还是 0（还没被 `wm lock` 改过），
    /// 屏幕会**先闪成竖屏**，等 300ms 后 `wm lock N` 到了才转回目标角度 ——
    /// 用户看到的就是「跳了两下」。
    ///
    /// 反过来，先 `wm lock N`（此时 fixed 未开，屏幕仍跟随应用自己的方向）、
    /// 最后再开 fixed，屏幕就直接从应用角度落到 N，只跳一次。
    ///
    /// 真机对照：
    /// ```
    /// # 旧顺序（fixed 先开）：打开游戏 90 → 闪 0 → 90，跳两下
    /// # 新顺序（fixed 后开）：打开游戏 90 → 270，跳一下
    /// ```
    fn rebuild_lock(&mut self, rot: i32) {
        let rs = rot.to_string();

        // 1) 关自动旋转（最轻量，先做）
        self.cmd
            .run("/system/bin/settings", &["put", "system", "accelerometer_rotation", "0"]);
        // 2) 写 settings 并**回读确认落定**：让 settings 与目标一致，供 WM 校验。
        //
        // 这里不能“写完睡固定时间”了事：实测本机在写入后 100~150ms 内
        // 会把 user_rotation 写回旧值，睡 120ms 正好落在窗口里。
        if !self.cmd.settings_put_verified("user_rotation", &rs) {
            self.cmd
                .log
                .info(&format!("user_rotation 写入后反复被回退，目标 {}", rs));
        }
        // 4) 设 mUserRotation。此时 fixed 还没开，屏幕仍跟随应用方向，
        //    不会因为 mUserRotation 变化而闪
        self.cmd
            .run("/system/bin/wm", &["user-rotation", "lock", &rs]);
        // 5) **最后**才开 fixed：屏幕直接落到目标角度，只跳一次
        self.cmd
            .run("/system/bin/wm", &["fixed-to-user-rotation", "enabled"]);
        // 记一笔：fixed 已开启。进程被强杀/断电时这个标记会留下来，
        // 下次启动据此先把脏锁退掉，不会让屏幕钉在旧方向。
        let _ = fs::write(LOCK_STALE, rot.to_string());
        // 6) 不要 letterbox（放在 fixed 之后也没问题，两者独立）
        self.cmd
            .run("/system/bin/wm", &["set-ignore-orientation-request", "false"]);
        // 7) 等显示层完成旋转，避免紧接着的核验读到旧角度误判
        self.cmd.wait_ms(80);
    }


    /// 按「目标 rot 值」重建锁定状态（不经过配置层）。
    ///
    /// 用于锁屏 / 后台回来后恢复：直接复用 rebuild_lock 即可，
    /// 不需要重新读配置或应用声明。
    ///
    /// 注意顺序：**settings 在前、wm lock 在后**，且两者之间必须留间隔，
    /// 理由见 rebuild_lock 的注释。
     /// 按「目标 rot 值」重建锁定状态（不经过配置层）。
    ///
    /// 直接复用 rebuild_lock，保证与 apply_lock / enforce_rot 完全同一套顺序，
    /// 避免多处实现漂移（曾经这里 fixed 在前，导致恢复时闪一下竖屏）。
    fn reapply_for_rot(&mut self, rot: i32, _pkg: &str) {
        self.rebuild_lock(rot);
        self.applied_rot = rot;
    }

    /// 查某个 compat 项对某包当前是否开着。
    /// 直接用 `dumpsys platform_compat` 的 packageOverrides 判断。
    fn compat_is_on(&mut self, name: &str, pkg: &str) -> bool {
        let dump = match self
            .cmd
            .capture("/system/bin/dumpsys", &["platform_compat"])
        {
            Some(d) => d,
            None => return false,
        };
        for line in dump.lines() {
            if !line.contains(&format!("name={}", name)) {
                continue;
            }
            // packageOverrides={pkg=true, ...}
            if let Some(seg) = line.split("packageOverrides={").nth(1) {
                let body = seg.split('}').next().unwrap_or("");
                for item in body.split(',') {
                    let item = item.trim();
                    if let Some((p, v)) = item.split_once('=') {
                        if p.trim() == pkg {
                            return v.trim() == "true";
                        }
                    }
                }
            }
            return false;
        }
        false
    }

    /// 启动时清掉上个进程遗留的方向锁。
    ///
    /// 只在 `.lock_stale` 存在时动作：那是 `rebuild_lock` 开启 fixed 后写的标记，
    /// 正常退出会删掉。它还在就说明上次是断电/强杀/崩溃，系统里可能还留着
    /// `fixed-to-user-rotation enabled`，不退掉的话屏幕会一直钉在旧方向。
    ///
    /// 不要无条件复位：没锁定过就写这些命令，会把用户自己开的方向锁也关掉。
    fn cleanup_stale_lock(&mut self) {
        let has_stale = std::path::Path::new(LOCK_STALE).exists();
        // 除了 LOCK_STALE，还要看系统里实际残留的 fixed 开关。
        //
        // 这个标记只在 `rebuild_lock` 写完 fixed 后才落，进程在
        // `wm fixed-to-user-rotation enabled` 与写标记之间的几十毫秒里被杀，
        // 就不会留下标记 —— 但系统那边 fixed 确实开着，屏幕被钉死。
        // 只看标记的话这种残留永远清不掉，用户遇到的就是「一打开游戏
        // 就是竖屏、怎么点都不转」。
        let fixed_on = self.is_fixed_to_user_rotation_on();
        if !has_stale && !fixed_on {
            return;
        }
        let prev = fs::read_to_string(LOCK_STALE)
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        self.cmd
            .run("/system/bin/wm", &["fixed-to-user-rotation", "default"]);
        // 不能再写 `reset`：Android 13 的 wm 只认 true/1/false/0，传 reset 直接
        // rc=255 且值原样保留（xaga 上就是这样把 ignore 卡死在 true）。
        self.cmd
            .run("/system/bin/wm", &["set-ignore-orientation-request", "false"]);
        // 自动旋转还回去：尊重「退出后保持方向锁定」开关，避免开机/重启守护
        // 把用户原本关闭的自动旋转强行打开。
        let keep = std::path::Path::new(KEEP_LOCK_AFTER_EXIT).exists();
        if !keep {
            self.cmd.run(
                "/system/bin/settings",
                &["put", "system", "accelerometer_rotation", "1"],
            );
        }
        let _ = fs::remove_file(LOCK_STALE);
        self.cmd.log.say(&format!(
            "清理遗留的方向锁（标记={} fixed={} 上次方向={}）",
            has_stale,
            fixed_on,
            if prev.is_empty() { "未知" } else { prev.as_str() }
        ));
    }

    fn apply_unlock(&mut self) {
        // 退出游戏后是否继续保持「方向锁定」（控制中心自动旋转开关 = 关）由开关决定：
        //   .keep_orient_lock 存在 -> accelerometer_rotation=0，屏幕锁竖屏不乱转
        //   不存在（默认）        -> 还原用户原本的设置（v1.0.3 的做法）
        let keep = std::path::Path::new(KEEP_LOCK_AFTER_EXIT).exists();
        self.cmd.run("/system/bin/wm", &["user-rotation", "lock", "0"]);
        self.cmd.run("/system/bin/settings", &["put", "system", "user_rotation", "0"]);
        // 先退 fixed-to-user-rotation 再改 acc，否则会被压回 0
        self.cmd.run("/system/bin/wm", &["fixed-to-user-rotation", "default"]);
        // 与 cleanup_stale_lock 同理：Android 13 不认 reset（rc=255 不生效），发 false
        self.cmd.run("/system/bin/wm", &["set-ignore-orientation-request", "false"]);
        // 固定锁已退出，把残留标记一并消掉
        let _ = fs::remove_file(LOCK_STALE);
        // 优先还原用户原本的自动旋转设置，没有记录才按 keep 开关决定
        let acc = if keep {
            "0".to_string()
        } else {
            self.orig_acc.clone().unwrap_or_else(|| "1".to_string())
        };
        self.cmd
            .run("/system/bin/settings", &["put", "system", "accelerometer_rotation", &acc]);
        // 一并清掉 per-UID 帧率覆盖与 compat 方向覆盖，避免残留影响其它应用
        self.clear_uid_override();
        self.clear_compat();
        self.cur_fps = 0;
        self.applied_rot = 0;
        self.rot_miss_rounds = 0;
        self.last_rot_check = None;
        self.last_acc_check = None;
        self.locked_at = None;
        self.screen_off_released = false;
        self.pending_since = None;
        self.pending_rot = None;
        self.orig_acc = None;
    }

    /// 锁定期间确保自动旋转处于关闭状态。
    ///
    /// **只动 `accelerometer_rotation`，绝不碰 `user-rotation`**。
    ///
    /// 早期版本这里还顺手发了 `wm user-rotation lock <猜的 rot>`，
    /// 而那个 rot 是「猜」的（读不到就默认 1），会和 `apply_lock` 设的目标
    /// 打架；每轮都发一次 → 屏幕在两个角度之间来回跳，
    /// 用户看到的就是「竖横横竖乱跳」。方向由 apply_lock / enforce_rot 负责，
    /// 这个函数只管 acc。
    fn enforce_acc_off(&mut self) {
        // 节流 10 秒。`settings get` 是一次完整的 app_process（ART VM）冷启动，
        // 以前每 80ms 一次 = 每秒 12 次 JVM 启动，光这一条就能把游戏卡成幻灯片。
        let due = self
            .last_acc_check
            .map(|t| t.elapsed() >= Duration::from_millis(ACC_CHECK_MS))
            .unwrap_or(true);
        if !due {
            return;
        }
        self.last_acc_check = Some(Instant::now());
        if self.cmd.settings_get("accelerometer_rotation").as_deref() != Some("0") {
            self.cmd
                .run("/system/bin/settings", &["put", "system", "accelerometer_rotation", "0"]);
            self.last_acc_check = Some(Instant::now());
        }
    }

    // ---------------- 锁帧 ----------------

    /// 全局强锁：只看 FORCE_FPS，不看当前前台是什么。
    ///
    /// normal：核对当前 mode，被系统/游戏改掉才重新下发。
    /// diehot：不看当前状态，按固定间隔无条件重发（压住温控/自适应刷新）。
    fn enforce_force_fps(&mut self) {
        if self.force_fps <= 0 {
            if self.force_applied != 0 {
                self.force_applied = 0;
                self.clear_uid_override();
                self.cmd.log.info("强锁帧率 已关闭");
            }
            return;
        }
        let want = self.force_fps;
        let diehot = self.force_mode == "diehot";
        self.enforce_fps_to(want, diehot);
    }

    /// 把帧率压到 want（不支持则回退）。diehot = 无条件重发。
    /// 节流：normal 1s 核对一次，diehot 1.5s 压一次，避免 80ms 一轮狂刷命令。
    ///
    /// 双通道（2026-12-12 真机实测确认）：
    /// - **1035** 全局切 display mode（改整屏刷新率）
    /// - **1039** per-UID 帧率覆盖（`Backdoor={uid, fps}`），只影响该应用，
    ///   不动整屏。两者可叠加：1035 定面板档位，1039 给游戏一个明确投票，
    ///   部分 ROM 上能让游戏进高帧模式而不用把整屏拖下来。
    fn enforce_fps_to(&mut self, want: i32, diehot: bool) {
        if want <= 0 {
            return;
        }
        let gap = if diehot { FORCE_DIEHOT_MS } else { FORCE_NORMAL_MS };
        let due = self
            .last_force
            .map(|t| t.elapsed() >= Duration::from_millis(gap))
            .unwrap_or(true);
        // 先看节流再看当前档位：current_mode_id 要跑一次 dumpsys，
        // 不拦在节流后面就是每 80ms 拉一遍，白白耗电。
        if !due {
            return;
        }
        self.ensure_supported();
        let pick = match pick_mode(&self.supported, want) {
            Some(p) => p,
            None => return,
        };

        // 节流时刻必须在查 current_mode_id 之前就记下：那个查询要跑一次
        // dumpsys SurfaceFlinger，档位本来就对时会在下面提前 return，
        // 放在 return 后更新等于没限频，每轮都白拉一次全量 dumpsys。
        self.last_force = Some(Instant::now());

        // per-UID 投票：有前台游戏 uid 时一并下发，帮助游戏识别高帧档
        self.apply_uid_override(pick.0);

        if !diehot && self.current_mode_id() == Some(pick.1) {
            if self.force_applied != pick.0 {
                self.force_applied = pick.0;
                self.cmd
                    .log
                    .info(&format!("强锁帧率 {}Hz (mode {})", pick.0, pick.1));
            }
            return;
        }
        let ms = pick.1.to_string();
        self.cmd.run("/system/bin/service", &["call", "SurfaceFlinger", "1035", "i32", &ms]);
        if self.force_applied != pick.0 {
            self.force_applied = pick.0;
            let tag = if diehot { "烫死模式" } else { "已压回" };
            self.cmd
                .log
                .info(&format!("强锁帧率 {}Hz (mode {}) {}", pick.0, pick.1, tag));
        }
    }

    /// 给当前前台游戏的 uid 下发 1039 帧率覆盖（per-UID，不动整屏）。
    ///
    /// `service call SurfaceFlinger 1039 i32 <uid> f <fps>` 写的是
    /// `FrameRateOverrideMappings::mFrameRateOverridesFromBackdoor`，
    /// 是 per-app 精度最高的通道；传 0 表示删除。
    /// 没有前台游戏 uid 时不下发，避免误伤系统界面。
    fn apply_uid_override(&mut self, fps: i32) {
        let uid = match self.fg_game_uid {
            Some(u) if u > 0 => u,
            _ => return,
        };
        // 切到别的游戏时，旧 UID 的覆盖不会自己消失，这里顺手清掉。
        // 只留当前前台这一个，避免 SurfaceFlinger 侧越积越多。
        let stale: Vec<i32> = self
            .uid_override
            .keys()
            .copied()
            .filter(|u| *u != uid)
            .collect();
        for u in stale {
            let us = u.to_string();
            self.cmd.run(
                "/system/bin/service",
                &["call", "SurfaceFlinger", "1039", "i32", &us, "f", "0.0"],
            );
            self.uid_override.remove(&u);
            if self.cmd.log.debug {
                self.cmd.log.write(&format!("uid_override 清理旧 uid={}", u));
            }
        }
        if self.uid_override.get(&uid) == Some(&fps) {
            return;
        }
        let fs = format!("{}.0", fps);
        let us = uid.to_string();
        self.cmd.run(
            "/system/bin/service",
            &["call", "SurfaceFlinger", "1039", "i32", &us, "f", &fs],
        );
        self.uid_override.insert(uid, fps);
        if self.cmd.log.debug {
            self.cmd.log.write(&format!(
                "uid_override uid={} fps={}Hz",
                uid, fps
            ));
        }
    }

    /// 清除全部 per-UID 覆盖（退出游戏时调用，避免残留影响桌面）。
    ///
    /// 逐条清、逐条删记录：某一条清失败时保留在表里，下轮还会重试。
    fn clear_uid_override(&mut self) {
        let uids: Vec<i32> = self.uid_override.keys().copied().collect();
        for uid in uids {
            let us = uid.to_string();
            let rc = self.cmd.run(
                "/system/bin/service",
                &["call", "SurfaceFlinger", "1039", "i32", &us, "f", "0.0"],
            );
            if rc == 0 {
                self.uid_override.remove(&uid);
            } else {
                self.cmd
                    .log
                    .info(&format!("uid_override 清理失败 uid={} rc={}", uid, rc));
            }
        }
    }

    /// 游戏内锁帧：与全局强锁同一套压制逻辑（normal 模式）。
    /// 不再是「设一次就撒手」，每轮都会核对一次，被游戏自己改回去就压回来。
    ///
    /// 状态刻意与全局强锁分开（`game_fps_applied`），否则两边互相清零，
    /// 日志会在「已关闭 / 120Hz」之间反复刷、节流也失效。
    fn apply_fps(&mut self, fps: i32) {
        if fps <= 0 {
            if self.game_fps_applied != 0 || !self.uid_override.is_empty() {
                self.game_fps_applied = 0;
                self.clear_uid_override();
            }
            return;
        }
        // 必须节流 + 先核对当前档位：
        // 旧实现每轮无条件重发 `service call SurfaceFlinger 1035`，
        // 80ms 一轮会把 log 刷成几百行、也白白耗电。
        let due = self
            .last_game_force
            .map(|t| t.elapsed() >= Duration::from_millis(GAME_FPS_MS))
            .unwrap_or(true);
        if !due {
            return;
        }
        self.last_game_force = Some(Instant::now());

        self.ensure_supported();
        let pick = match pick_mode(&self.supported, fps) {
            Some(p) => p,
            None => return,
        };
        // 同步下发 per-UID 覆盖：这是各厂商（含 OPPO/vivo/三星）最能识别的通道，
        // 只影响该应用、不动整屏刷新率，比只靠 1035 温和得多。
        self.apply_uid_override(pick.0);
        // 已经是目标档位就不动
        if self.current_mode_id() == Some(pick.1) {
            if self.game_fps_applied != pick.0 {
                self.game_fps_applied = pick.0;
                self.cmd
                    .log
                    .info(&format!("游戏帧率 {}Hz", pick.0));
            }
            return;
        }
        let ms = pick.1.to_string();
        self.cmd.run("/system/bin/service", &["call", "SurfaceFlinger", "1035", "i32", &ms]);
        if self.game_fps_applied != pick.0 {
            self.game_fps_applied = pick.0;
            let note = if pick.0 != fps {
                format!("（配置 {}，本机最高支持 {}）", fps, pick.0)
            } else {
                String::new()
            };
            self.cmd
                .log
                .info(&format!("游戏帧率 {}Hz{}", pick.0, note));
        }
    }

    /// 读一次设备支持的 (帧率, mode id) 列表，降序。设备不变就不重读。
    ///
    /// 注意：这里的 mode id 必须是 SurfaceFlinger 那套（sfModeId），
    /// 不能拿 `cmd display get-active-mode` 的 DisplayManager Mode ID 来比。
    ///
    /// 兼容两代 dump 格式（xaga / Android 13 上曾整段解析失败，supported 为空
    /// → 锁帧完全失效）：
    ///   Android 14+：`{id=0, hwcId=0, ..., vsyncRate=120.00, ...}`
    ///   Android 13 ：`{id=0, hwcId=0, resolution=1080x2400, refreshRate=120.00, dpi=..., group=0}`
    fn ensure_supported(&mut self) {
        if !self.supported.is_empty() {
            return;
        }
        let dump = match self.cmd.capture("/system/bin/dumpsys", &["SurfaceFlinger"]) {
            Some(d) => d,
            None => return,
        };
        let mut list: Vec<(i32, u32)> = Vec::new();
        for line in dump.lines() {
            let rate_key = if line.contains("vsyncRate=") && line.contains("id=") {
                "vsyncRate="
            } else if line.contains("refreshRate=") && line.contains("hwcId=") {
                "refreshRate="
            } else {
                continue;
            };
            let rate = line
                .split(rate_key)
                .nth(1)
                .and_then(|r| r.split(|c: char| c == '.' || c == ' ' || c == ',').next())
                .and_then(|v| v.parse::<i32>().ok());
            let mid = line.split("id=").nth(1).and_then(|r| {
                r.trim_start()
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>()
                    .parse::<u32>()
                    .ok()
            });
            if let (Some(r), Some(m)) = (rate, mid) {
                if !list.iter().any(|(x, _)| *x == r) {
                    list.push((r, m));
                }
            }
        }
        list.sort_by(|a, b| b.0.cmp(&a.0));
        self.supported = list;
    }

    /// 读当前实际生效的 mode id。
    ///
    /// 必须用 SurfaceFlinger 的 activeMode：`cmd display get-active-mode` 返回的是
    /// DisplayManager 那套 Mode ID（60Hz=3、90Hz=2、120Hz=1），与 SurfaceFlinger 1035
    /// 要求的 id（60Hz=2、90Hz=1、120Hz=0）不是一套，拿来比会每轮都误判成「没锁上」。
    ///
    /// Android 14+ 输出 `activeMode={id=N, ...}`；Android 13 输出 `activeModeId=N`。
    fn current_mode_id(&mut self) -> Option<u32> {
        let out = self.cmd.capture("/system/bin/dumpsys", &["SurfaceFlinger"])?;
        for line in out.lines() {
            if let Some(pos) = line.find("activeMode={id=") {
                let rest = &line[pos + "activeMode={id=".len()..];
                let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                if let Ok(n) = digits.parse::<u32>() {
                    return Some(n);
                }
            } else if let Some(pos) = line.find("activeModeId=") {
                let rest = &line[pos + "activeModeId=".len()..];
                let digits: String = rest
                    .trim_start()
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                if let Ok(n) = digits.parse::<u32>() {
                    return Some(n);
                }
            }
        }
        None
    }

    // ---------------- 主循环一步 ----------------

    fn tick(&mut self) {
        self.cmd.log.refresh();
        self.reload_config_if_changed();
        self.reload_force_if_changed();

        // 灭屏：不读任务栈、不压帧率（屏幕都关了，压刷新率没意义还费电）。
        // 已锁定的状态保持不动，亮屏后由 enforce_rot 核验，不会掉方向锁。
        // awake 有 6 秒缓存，灭屏后最多多跑 6 秒正常逻辑就进入慢速待机。
        if !self.awake() {
            return;
        }

        // 全局强锁帧率：独立开关，不看总开关也不看前台是哪个应用。
        // 放在所有 return 之前，保证每轮都会核对一次。
        self.enforce_force_fps();

        // 总开关：没有 .lock_enabled 就只待机
        if !std::path::Path::new(LOCK_ENABLED).exists() {
            if self.locked {
                self.apply_unlock();
                self.locked = false;
                self.locked_pkg.clear();
                self.cmd.log.say("unlocked (总开关已关)");
            }
            return;
        }

        // 手动锁定优先：App 的「锁定充电口朝右/朝左」，对所有应用生效
        if let Some(dir) = self.manual_dir() {
            // 把方向编进 locked_pkg：只比「是不是 @manual」的话，
            // 用户从「朝右」改成「朝左」不会重新下发，屏幕就一直停在旧方向。
            let tag = format!("@manual:{}", dir);
            if !self.locked || self.locked_pkg != tag {
                self.apply_lock(dir);
                self.locked = true;
                self.locked_pkg = tag;
                self.cmd
                    .log
                    .say(&format!("locked:@manual rotation={}", self.applied_rot));
            }
            self.enforce_rot();
            return;
        }

        let tasks = match self.tasks() {
            Some(t) => t,
            None => {
                // 查询失败：不要盲锁横屏，短暂宽限后释放
                self.on_unknown("查询失败");
                return;
            }
        };

        let top = match parse::top_fullscreen(&tasks) {
            Some(t) => t,
            None => {
                // 没有「可见且被请求可见」的全屏任务。两种可能：
                // 1) 被系统浮层（状态栏/来电/悬浮通知）临时遮挡 —— 任务仍在栈首，保持锁定；
                // 2) 真的退到后台/空栈 —— 走宽限计数后释放。
                if let Some(t) = parse::obscured_fullscreen(&tasks) {
                    // 被状态栏/悬浮通知/来电遮挡：把被遮挡的任务当作当前前台继续判断，
                    // 这样「从状态栏直接进游戏」也能正常锁上，已锁定时则保持不动。
                    self.unknown_rounds = 0;
            self.unknown_since = None;
                    // 节流：每 5 秒最多一条。原来每轮都打，几十行刷屏。
                    let should_log = self
                        .last_obj_log
                        .map(|t| t.elapsed() >= Duration::from_secs(5))
                        .unwrap_or(true);
                    if should_log && self.cmd.log.debug {
                        self.last_obj_log = Some(Instant::now());
                        self.cmd
                            .log
                            .say(&format!("obj:{} 被浮层遮挡，按该任务处理", t.pkg));
                    }
                    let pkg = t.pkg.clone();
                    let user = t.user;
                    let uid = t.uid;
                    self.handle_foreground_full(&pkg, user, uid);
                    return;
                }
                self.on_unknown("无全屏任务");
                return;
            }
        };

        let pkg = top.pkg.clone();
        let user = top.user;
        let uid = top.uid;
        self.handle_foreground_full(&pkg, user, uid);
    }

    /// 读手动锁定方向（manual_lock 文件内容 1 或 3）。
    fn manual_dir(&self) -> Option<i32> {
        let s = fs::read_to_string(MANUAL_LOCK).ok()?;
        let v = s.trim().parse::<i32>().ok()?;
        if v == 1 || v == 3 {
            Some(v)
        } else {
            None
        }
    }

    /// 启动时按 games.conf 预置 compat 方向覆盖。
    ///
    /// 为什么必须在启动时做而不是进游戏时做：
    /// `am compat` 的改动对**已在运行的进程**无效（真机实测），
    /// 进游戏那一刻再 enable，当前这局方向还是旧的；必须让游戏带着
    /// 这个覆盖启动才会生效。所以启动时先把状态同步好，
    /// 之后玩家进游戏天然就是想要的方向，不需要重启游戏、不打断对局。
    ///
    /// **先清后设**：v1.3.x 曾把 33 条预置全量写进 games.conf，
    /// 于是给所有包名都开了 compat。用户升级到 v1.4.0 后这些残留
    /// 会污染别的游戏（明明没配置却被强制反横屏）。所以启动时先把
    /// platform_compat 里所有 `=true` 的 OVERRIDE_* 项关掉，再按当前
    /// 配置重设。
    ///
    /// 方向语义（与 App 下拉、games.conf 完全一致）：
    ///   0 = 竖屏、1 = 横屏(90)、2 = 反向竖屏(180)、3 = 反向横屏(270)
    /// 对应 compat 组合：
    ///   0/2 → ANY + TO_PORTRAIT（ARM 反向竖屏无 per-app override，按竖屏处理）
    ///   1   → 三个全关（系统默认横屏就是 90）
    ///   3   → 只开 LANDSCAPE_TO_REVERSE_LANDSCAPE
    fn prime_compat(&mut self) {
        // ---- 第一步：清掉本模块自己遗留的 true 覆盖 ----
        //
        // 只清 compat_owned.conf 里记过的项。原先的做法是扫整个
        // `dumpsys platform_compat`，把所有 `name=OVERRIDE_*` 且含 `=true`
        // 的包全关一遍 —— 那些可能是用户自己或其它工具给无关应用设的，
        // 关掉后没有任何恢复途径。
        let mut stale = 0usize;
        if let Ok(cur) = fs::read_to_string(OWNED_COMPAT) {
            for line in cur.lines() {
                let mut it = line.split_whitespace();
                let (name, pkg) = match (it.next(), it.next()) {
                    (Some(n), Some(p)) => (n, p),
                    _ => continue,
                };
                let rc = self
                    .cmd
                    .run("/system/bin/am", &["compat", "disable", name, pkg]);
                if rc == 0 {
                    stale += 1;
                }
            }
            // 全部处理完再清空名单，下一轮的 set_compat 会重新写入
            if stale > 0 {
                let _ = fs::write(OWNED_COMPAT, "");
                self.cmd
                    .log
                    .info(&format!("已清理 {} 条自建 compat 覆盖", stale));
            }
        }

        // ---- 第二步：按当前配置重设 ----
        let games = self.games.clone();
        let mut n_portrait = 0usize;
        let mut n_reverse = 0usize;
        let mut n_normal = 0usize;
        for (_k, c) in games.iter() {
            // 只处理「主用户、无分身限定」的条目；分身 uid 不同，另行处理更复杂
            if c.user >= 0 {
                continue;
            }
            let rot = parse::normalize_dir(c.dir);
            let p = &c.pkg;
            match rot {
                0 | 2 => {
                    self.set_compat("OVERRIDE_ANY_ORIENTATION", p, true);
                    self.set_compat("OVERRIDE_UNDEFINED_ORIENTATION_TO_PORTRAIT", p, true);
                    self.set_compat(
                        "OVERRIDE_LANDSCAPE_ORIENTATION_TO_REVERSE_LANDSCAPE",
                        p,
                        false,
                    );
                    n_portrait += 1;
                }
                3 => {
                    self.set_compat("OVERRIDE_ANY_ORIENTATION", p, false);
                    self.set_compat("OVERRIDE_UNDEFINED_ORIENTATION_TO_PORTRAIT", p, false);
                    self.set_compat(
                        "OVERRIDE_LANDSCAPE_ORIENTATION_TO_REVERSE_LANDSCAPE",
                        p,
                        true,
                    );
                    n_reverse += 1;
                }
                _ => {
                    self.set_compat("OVERRIDE_ANY_ORIENTATION", p, false);
                    self.set_compat("OVERRIDE_UNDEFINED_ORIENTATION_TO_PORTRAIT", p, false);
                    self.set_compat(
                        "OVERRIDE_LANDSCAPE_ORIENTATION_TO_REVERSE_LANDSCAPE",
                        p,
                        false,
                    );
                    n_normal += 1;
                }
            }
        }
        self.cmd.log.info(&format!(
            "compat 预置：竖屏 {} / 反向横屏 {} / 普通横屏 {}",
            n_portrait, n_reverse, n_normal
        ));
    }

    /// 启动时探测一次 ROM 家族与关键能力，避免每轮重复问系统。
    ///
    /// - `getprop` 全量输出 → 识别厂商
    /// - `wm get-ignore-orientation-request` 前后对比 → 判断这个开关是否真能改
    ///   （HyperOS 上恒为 false，其它 ROM 才能指望它）
    fn detect_env(&mut self) {
        let props = self
            .cmd
            .capture("/system/bin/getprop", &[])
            .unwrap_or_default();
        self.rom = parse::RomFamily::detect(&props);

        // 探测 set-ignore-orientation-request 是否真的会变。
        //
        // 判据必须严格：HyperOS 上这个命令会返回成功但值恒为 false，
        // 而且 `wm get-ignore-orientation-request` 的输出形如
        //   ignoreOrientationRequest false for displayId=0
        // 所以不能只看输出是否含 "true" 字样（reset 的提示里也带 false），
        // 必须精确匹配末尾的布尔值。
        let read_flag = |d: &mut Daemon| -> Option<bool> {
            let s = d
                .cmd
                .capture("/system/bin/wm", &["get-ignore-orientation-request"])
                .unwrap_or_default();
            parse_ignore_flag(&s)
        };
        let before = read_flag(self);
        self.cmd
            .run("/system/bin/wm", &["set-ignore-orientation-request", "true"]);
        let after = read_flag(self);
        self.ignore_ok = matches!((before, after), (Some(false), Some(true)));
        // 恢复原状：一律写回 false（模块要的是全屏，不要 letterbox）。
        // 老代码写 `reset`，Android 13 的 wm 直接 rc=255 不生效 —— 探测时设的
        // true（或旧版留下的 true）就留在系统里了（xaga 诊断：每次启动后
        // ignore=true 直到第一次锁定），期间所有应用被迫 letterbox。
        // true/1/false/0 是所有 Android 版本都认的参数。
        self.cmd
            .run("/system/bin/wm", &["set-ignore-orientation-request", "false"]);

        self.cmd.log.say(&format!(
            "ROM={} ignore_orientation_usable={} before={:?} after={:?}",
            self.rom.name(),
            self.ignore_ok,
            before,
            after
        ));
    }

    /// 按「当前前台包名」做锁定/释放决策。正常前台与被浮层遮挡两种情况共用。
    fn handle_foreground(&mut self, pkg: &str, user: i32) {
        self.handle_foreground_full(pkg, user, 0)
    }

    /// 带 uid 的版本：uid 用于 1039 per-UID 帧率覆盖。
    fn handle_foreground_full(&mut self, pkg: &str, user: i32, uid: i32) {
        let pkg = pkg.to_string();

        // 桌面：快通道立即释放，绕开 MIUI 按 Home 后 visible 仍为 true 的拖沓
        if parse::is_launcher(&pkg) {
            if self.locked {
                let old = self.locked_pkg.clone();
                self.apply_unlock();
                self.locked = false;
                self.locked_pkg.clear();
                self.window_hold = false;
                self.cmd.log.say(&format!("unlocked:{} (回到桌面)", old));
            }
            // 回桌面必须清掉 per-UID 覆盖，否则 1039 会把桌面也限在那个帧率
            self.fg_game_uid = None;
            self.clear_uid_override();
            self.unknown_rounds = 0;
            self.unknown_since = None;
            self.debug_line(&pkg, 0, false, 0);
            return;
        }

        match find_game(&self.games, &pkg, user).cloned() {
            Some(cfg) => {
                let dir = cfg.dir;
                let fps = cfg.fps;
                self.unknown_rounds = 0;
            self.unknown_since = None;
                self.window_hold = false;
                // 记录前台游戏 uid，供 1039 per-UID 覆盖使用
                self.fg_game_uid = if uid > 0 { Some(uid) } else { None };

                // 注意：判定「是否需要重新上锁」不能拿配置值 != applied_rot，
                // 因为 apply_lock 会因应用方向冲突而改写 applied_rot（跟随应用）。
                // 那样会导致每轮都判成「不一致」→ 反复重锁 + 日志刷屏（实测 98 行/30 秒）。
                //
                // 只在「还没锁」或「换了游戏」时上锁。
                //
                // 不要在每轮比较「屏幕方向 != 目标就重锁」：apply_lock 自己会
                // 维护 applied_rot，那样会每轮判定不一致 → 反复重锁 → 抖动。
                // 方向是否还在由 enforce_rot 每 3 秒核验（只在真丢了才重建）。
                if !self.locked || self.locked_pkg != pkg {
                    // 从另一款已锁定游戏直接切入时，先释放旧锁，否则 fixed-to-user-rotation
                    // 会阻止新游戏完成首次自转，导致永远等不到目标角度。
                    //
                    // 这里**不能**走 apply_unlock()：它会 clear_compat()，而 prime_compat()
                    // 只在进程启动时跑一次，切走后重新锁定时那些预置 compat 不会再建立。
                    // 只退方向锁，compat 和 orig_acc 都保留。
                    if self.locked && self.locked_pkg != pkg {
                        let old = self.locked_pkg.clone();
                        self.cmd
                            .run("/system/bin/wm", &["fixed-to-user-rotation", "default"]);
                        self.applied_rot = 0;
                        self.rot_miss_rounds = 0;
                        self.last_rot_check = None;
                        self.locked_at = None;
                        self.locked = false;
                        self.locked_pkg.clear();
                        self.window_hold = false;
                        self.pending_since = None;
                        self.pending_rot = None;
                        self.cmd.log.say(&format!("unlocked:{} (切换游戏 -> {})", old, pkg));
                    }
                    // 上锁时机：**必须等游戏自己完成第一次转向之后再锁。**
                    //
                    // 这是 2026-12-13 真机定位的根因，之前所有抖动都源于此。
                    //
                    // 实测对照（同一台机器、同一个游戏，cold start）：
                    // ```
                    // 启动后 0.0s 锁 → 锁前 rot=0（游戏还没转）
                    //                 → 锁成竖屏，fixed=true 又禁止应用自转
                    //                 → 屏幕卡死竖屏，怎么都不转
                    // 启动后 0.2s 锁 → 同样卡在 rot=0
                    // 启动后 0.4s 锁 → 锁前 rot=90，成功，10 秒稳定
                    // 等游戏自己转到 90 再锁 → 成功，两次复现都稳定
                    // ```
                    //
                    // 原因：游戏启动后要先自己完成一次「竖屏 → 横屏」的转向，
                    // 这个转向由它自己的 `screenOrientation` 驱动。
                    // 如果我们在它转完之前就 `fixed-to-user-rotation enabled`，
                    // 就把那个瞬间的竖屏状态钉死了 —— 而且 fixed 生效后
                    // 应用再想自己转也转不了（这是 fixed 的设计目的）。
                    //
                    // 所以判据不是「等固定时间」，而是**等屏幕到达目标角度**。
                    // 自适应的好处：游戏加载快就早锁，加载慢就多等，不会误锁。
                    let now = Instant::now();
                    let cur = self.read_display_rotation();
                    let want_rot = parse::normalize_dir(dir);

                    // 记录观察起点
                    if self.pending_since.is_none() {
                        self.pending_since = Some(now);
                    }

                    // 游戏是否已经自己转到目标角度？
                    let landed = cur == Some(want_rot);
                    // 兜底：等太久（游戏一直不转，比如锁的就是竖屏）也照锁
                    let timeout = self
                        .pending_since
                        .map(|t| t.elapsed() >= Duration::from_millis(STABLE_MAX_MS))
                        .unwrap_or(false);

                    // 残留固定锁判断：上次异常退出把 `fixed-to-user-rotation`
                    // 留在了 enabled，屏幕被钉在竖屏 —— 这时代码会一边等「游戏自己
                    // 转到目标角度」，fixed 又禁止它转，等到超时也还卡在竖屏。
                    // 用户看到的就是「一打开就是竖屏，怎么都不转」。
                    //
                    // 判据：fixed 已开 且 当前角度不是目标 —— 束缚残留，必须先解除。
                    let pinned = self.is_fixed_to_user_rotation_on()
                        && cur.map(|c| c != want_rot).unwrap_or(false);

                    // 上锁条件：已经在目标角度，或等超时。
                    //
                    // 旧写法要求「超时后当前与目标还得同朝向类才锁」，理由是怕锁错
                    // 角度。但 `apply_lock` 锁的是**配置目标值**而非当前角度，这个
                    // 顾虑不成立；那条限制的真实后果是：屏幕被钉在竖屏时（0 与 1
                    // 不同类）条件永不成立，lockd 永远不上锁 —— 用户看到的就是
                    // 「打开游戏一直竖屏，怎么点都不转」。
                    //
                    // 真机实测：游戏在前台但屏幕停在竖屏时，直接下发锁 1 的完整序列，
                    // 1 秒内就转成 ROTATION_90，不会锁错方向。
                    if pinned {
                        // 只退 fixed，不动 settings、不锁 —— 让游戏有机会完成自己那次
                        // 「竖屏 → 横屏」转向，下一轮 landed 成立后再正常上锁。
                        self.cmd
                            .run("/system/bin/wm", &["fixed-to-user-rotation", "default"]);
                        let _ = fs::remove_file(LOCK_STALE);
                        self.cmd.log.info(&format!(
                            "检测到残留固定锁（rot={:?} want={}），已解除",
                            cur, want_rot
                        ));
                    }
                    if landed || timeout {
                        if timeout && !landed {
                            self.cmd.log.info(&format!(
                                "等待超时（rot={:?} want={}），直接锁到目标方向",
                                cur, want_rot
                            ));
                        }
                        self.last_relock = Some(now);
                        self.apply_lock(dir);
                        self.cmd
                            .log
                            .say(&format!("locked:{} rotation={}", pkg, self.applied_rot));
                        self.locked = true;
                        self.locked_pkg = pkg.clone();
                        self.pending_since = None;
                    }
                } else {
                    self.pending_since = None;
                }
                // 全局强锁优先：开了就不按游戏配置另外锁（tick 开头已压住全局档位）
                if self.force_fps <= 0 {
                    self.apply_fps(fps);
                }
                // 只在**真正锁定后**才动 acc。
                //
                // 待锁定期（游戏方向还没稳定、尚未 apply_lock）不能碰 acc：
                // 否则 enforce_acc_off 会把 acc 抢先写成 0，等 apply_lock 记录
                // 「用户原始 acc」时读到的已经是 0，退出游戏就还原成 0 ——
                // 用户原本开着的自动旋转再也回不来（实测踩过）。
                if self.locked {
                    self.enforce_acc_off();
                    self.enforce_rot();
                }
                self.debug_line(&pkg, self.applied_rot, self.locked, fps);
            }
            None => {
                // 非游戏全屏应用：保持自动旋转关闭，但不锁方向
                if self.locked {
                    let p = self.locked_pkg.clone();
                    self.apply_unlock();
                    self.locked = false;
                    self.locked_pkg.clear();
                    self.window_hold = false;
                    self.cmd.log.say(&format!("unlocked:{} (离开游戏)", p));
                }
                self.fg_game_uid = None;
                self.clear_uid_override();
                self.unknown_rounds = 0;
            self.unknown_since = None;
                self.debug_line(&pkg, 0, false, 0);
            }
        }
    }

    fn on_unknown(&mut self, why: &str) {
        // **按时间宽限，不按轮数。**
        //
        // 早期用固定轮数（UNKNOWN_ROUNDS=3），但主循环间隔从 120ms 调到 60ms 后，
        // 宽限时间就从 360ms 缩成 180ms —— 短到游戏转场/掉一帧就会误判成
        // 「已离开游戏」，于是解锁；下一帧又识别成全屏，重新锁定。
        // 结果就是 settings 里 user_rotation 每 0.5 秒在 0↔1 反复跳，
        // 屏幕跟着来回闪（实测 30 秒 50 次）。
        //
        // 改成按时间判断后，无论主循环多快，宽限始终是 UNKNOWN_GRACE_MS，
        // 不会因为调参而意外变短。
        // 查询失败或无全屏任务：短暂宽限，避免系统浮层/转场造成方向抖动。
        // 计数不清零，攒够 UNKNOWN_ROUNDS 才放手。
        //
        // 但「锁屏」是例外：灭屏时任务的 visibleRequested 会变 false
        // （真机实测：锁屏后 COD 的 `visible=true visibleRequested=false`），
        // 若照常释放，解锁后屏幕就停在竖屏、游戏也不会自己拉回横屏——
        // 表现正是「玩着玩着锁屏一下，回来方向就翻了」。
        // 所以灭屏期间保持锁定不动。
        if !self.awake() {
            self.unknown_rounds = 0;
            self.unknown_since = None;
            return;
        }

        // 记录「第一次发现无前台任务」的时刻，之后按时间判断
        let now = Instant::now();
        if self.unknown_since.is_none() {
            self.unknown_since = Some(now);
        }
        let elapsed = self
            .unknown_since
            .map(|t| t.elapsed() >= Duration::from_millis(UNKNOWN_GRACE_MS))
            .unwrap_or(false);
        if elapsed && self.locked && !self.window_hold {
            let p = self.locked_pkg.clone();
            self.apply_unlock();
            self.locked = false;
            self.locked_pkg.clear();
            self.cmd.log.say(&format!("unlocked:{} ({})", p, why));
            self.unknown_rounds = 0;
            self.unknown_since = None;
        }
    }

    fn debug_line(&mut self, fg: &str, rot: i32, locked: bool, fps: i32) {
        if !self.cmd.log.debug {
            return;
        }
        // diag 行按秒节流：80ms 一轮会把日志刷成每秒十几行，排障时反而看不清
        if let Some(t) = self.last_diag {
            if t.elapsed() < Duration::from_secs(5) {
                return;
            }
        }
        self.last_diag = Some(Instant::now());
        // want 取真实的 applied_rot：以前这里直接复用 locked 的布尔值，
        // 导致 diag 永远是 `locked=1 want=1` 或 `locked=0 want=0`，
        // 看上去像「目标方向就是 0」，排查时把人带到沟里。
        let line = format!(
            "diag fg={} rot={} awake=1 locked={} want={} fps={}",
            fg,
            rot,
            if locked { 1 } else { 0 },
            if locked { self.applied_rot } else { 0 },
            fps
        );
        self.cmd.log.write(&line);
    }
}

/// 配置方向 → rotation 的映射已移到 `parse::decide_rotation`，
/// 因为现在还要考虑「应用自己声明的方向」和「真实持握」。
/// 这里故意不留只取配置值的简化版，避免以后被误用。

// ============================ 启动 ============================

/// 从 `wm get-ignore-orientation-request` 的输出里取布尔值。
/// 形如 `ignoreOrientationRequest false for displayId=0`。
fn parse_ignore_flag(s: &str) -> Option<bool> {
    let t = s.split_whitespace().collect::<Vec<_>>();
    for (i, w) in t.iter().enumerate() {
        if *w == "ignoreOrientationRequest" {
            if let Some(v) = t.get(i + 1) {
                return match *v {
                    "true" => Some(true),
                    "false" => Some(false),
                    _ => None,
                };
            }
        }
    }
    // 有些 ROM 输出成 `... = true`
    if s.contains("true") && !s.contains("false") {
        Some(true)
    } else if s.contains("false") {
        Some(false)
    } else {
        None
    }
}

fn ensure_data_dir() {
    let _ = fs::create_dir_all(DATA);
}

/// 模块目录：lockd 二进制自己所在的目录（正常是 /data/adb/modules/axn_lock）。
fn module_dir() -> &'static str {
    static DIR: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_string_lossy().to_string()))
            .unwrap_or_default()
    })
}

/// 模块被禁用（disable）、标记卸载（remove）或 lockd 被删 —— 都该退出。
fn module_gone() -> bool {
    let dir = module_dir();
    if dir.is_empty() {
        return false;
    }
    let p = std::path::Path::new(dir);
    p.join("disable").exists() || p.join("remove").exists() || !p.join("lockd").exists()
}

/// 写 /proc/self/comm（进程名）：supervisor 叫 lockd-sup，
/// 这样 `pgrep -x lockd` / `pidof lockd` 永远只命中 worker 一个 PID。
fn set_comm(name: &str) {
    let _ = fs::write("/proc/self/comm", name);
}

/// 尽量把 oom_score_adj 调到最低，降低被 LMK 杀掉的概率；没权限就算了。
fn protect_oom(adj: i32) {
    let _ = fs::write("/proc/self/oom_score_adj", adj.to_string());
}

/// 写一次心跳（更新 .beat 的 mtime）。每 30 秒一次，不是每轮都写，省闪存。
fn write_beat() {
    let _ = fs::write(BEAT, "1");
}

/// 心跳是否还新鲜（STALL_MS 内写过于 .beat）。
fn beat_is_fresh() -> bool {
    match fs::metadata(BEAT).and_then(|m| m.modified()) {
        Ok(t) => t
            .elapsed()
            .map(|d| d.as_millis() < STALL_MS as u128)
            .unwrap_or(true),
        Err(_) => false,
    }
}

/// 用 flock 拿锁：supervisor 用 lockd.lock，worker 用 lockd.worker.lock。
fn acquire_file_lock(path: &str, tries: u32, wait_ms: u64) -> Option<fs::File> {
    use std::os::unix::io::AsRawFd;
    let f = fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .open(path)
        .ok()?;
    for i in 0..tries.max(1) {
        // LOCK_EX(2) | LOCK_NB(4)：非阻塞排他锁
        let rc = unsafe { libc_flock(f.as_raw_fd(), 2 | 4) };
        if rc == 0 {
            return Some(f);
        }
        if i + 1 < tries.max(1) {
            thread::sleep(Duration::from_millis(wait_ms));
        }
    }
    None
}

/// 用 flock 保证同一时刻只有一个 supervisor 在跑。
///
/// WebUI 的「重启守护」是 pkill 后立刻 setsid 拉起，旧进程释放锁需要一点时间，
/// 所以等一会儿再放弃（SINGLE_WAIT_TRIES × SINGLE_WAIT_MS）。
fn acquire_single_instance() -> Option<fs::File> {
    let path = format!("{}/lockd.lock", DATA);
    acquire_file_lock(&path, SINGLE_WAIT_TRIES, SINGLE_WAIT_MS)
}

/// 直接声明 `flock(2)`，不引入 libc crate（当前工程零依赖）。
///
/// Android 上 bionic 与 musl 都提供同名符号，按名字链接即可。
extern "C" {
    #[link_name = "flock"]
    fn libc_flock(fd: i32, operation: i32) -> i32;
}

// ============================ worker / supervisor ============================

/// worker：真正干活的监视循环（方向锁 + 帧率锁）。
fn run_worker() {
    // 单 worker 锁：防止旧 supervisor 被单独 kill 后遗留的 worker 和新 worker 并存。
    let _worker_lock = match acquire_file_lock(&format!("{}/lockd.worker.lock", DATA), 1, 0) {
        Some(f) => f,
        None => return,
    };

    let mut d = Daemon::new();
    d.cmd.log.say(&format!(
        "lockd {} (rust) 启动 pid={}",
        VERSION,
        std::process::id()
    ));
    d.detect_env();
    d.cleanup_stale_lock();
    d.prune_uninstalled_once();
    d.reload_config_if_changed();
    d.prime_compat();

    let _ = std::path::Path::new(&format!("{}/.started", DATA));

    write_beat();
    let mut last_awake = Instant::now();
    loop {
        if module_gone() {
            d.cmd.log.say("模块已禁用/卸载，lockd 退出");
            return;
        }
        let beat_due = d
            .last_beat
            .map(|t| t.elapsed() >= Duration::from_millis(BEAT_EVERY_MS))
            .unwrap_or(true);
        if beat_due {
            d.last_beat = Some(Instant::now());
            write_beat();
        }

        d.tick();

        // 睡眠间隔：
        // - 锁定中 800ms / 未锁定 600ms（v1.8.0 起，原 80/60ms 会把系统卡爆）
        // - 灭屏超过 10 秒再放慢到 2 秒；亮屏立刻恢复（awake 有 2 秒缓存）
        let awake_now = d.awake();
        if awake_now {
            last_awake = Instant::now();
        }
        let base = if d.locked { LOOP_LOCKED_MS } else { LOOP_MS };
        let wait = if !awake_now && last_awake.elapsed() > Duration::from_secs(10) {
            2000
        } else {
            base
        };
        thread::sleep(Duration::from_millis(wait));
    }
}

/// 读 module.prop 里的 versionCode。
fn read_version_code(path: &std::path::Path) -> Option<i64> {
    let txt = fs::read_to_string(path).ok()?;
    for line in txt.lines() {
        if let Some(v) = line.trim().strip_prefix("versionCode=") {
            if let Ok(n) = v.trim().parse::<i64>() {
                return Some(n);
            }
        }
    }
    None
}

/// 检查是否有刚刷入、还没重启生效的更新包（KernelSU 刷 zip 时先解压到
/// `/data/adb/modules_update/axn_lock`）。有则返回 (签名, hot_reload.sh 路径)。
///
/// 只认 `versionCode` 严格大于当前运行版本的包：热重载脚本把文件覆盖进
/// `/data/adb/modules/axn_lock` 后，新旧版本号相等，新建的 supervisor
/// 就不会再触发一次，避免自己重载自己。
fn pending_update() -> Option<(String, String)> {
    let dir = module_dir();
    if dir.is_empty() {
        return None;
    }
    let cur = std::path::Path::new(dir);
    let adb = cur.parent()?.parent()?;
    let pending = adb.join("modules_update").join("axn_lock");
    let script = pending.join("hot_reload.sh");
    if !pending.join("module.prop").is_file() || !script.is_file() {
        return None;
    }
    let cur_code = read_version_code(&cur.join("module.prop"))?;
    let new_code = read_version_code(&pending.join("module.prop"))?;
    if new_code <= cur_code {
        return None;
    }
    // 签名带 versionCode + 脚本 mtime：同一份包只尝试一次，失败不反复刷
    let mt = fs::metadata(&script)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Some((
        format!("{}:{}", new_code, mt),
        script.to_string_lossy().to_string(),
    ))
}

/// supervisor：内置看门狗。
///
/// 取代旧的 watch.sh（每 2 秒 pgrep 一次、PID 文件跨重启 PID 复用会误判
/// 「已有看门狗」而直接退出、sh 进程没人保护容易被 LMK 杀）。
/// 这里用 waitpid/try_wait 阻塞等子进程退出 —— 平时 0 轮询、0 CPU；
/// worker 挂了 0.5 秒内重拉，指数退避到 5 秒；worker 卡死（超过 STALL_MS
/// 没写心跳）也会被 kill 掉重拉。自身 oom_score_adj=-1000。
fn run_supervisor() {
    let mut log = Logger::new();
    log.say(&format!(
        "lockd {} 看门狗启动 pid={}（内置 supervisor，自动拉起 worker）",
        VERSION,
        std::process::id()
    ));
    set_comm("lockd-sup");
    protect_oom(-1000);

    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(_) => std::path::PathBuf::from(format!("{}/lockd", module_dir())),
    };

    let mut backoff_ms: u64 = 500;
    let mut tried_pending: Option<String> = None;
    loop {
        if module_gone() {
            log.say("模块已禁用/卸载，看门狗退出");
            return;
        }
        // 自动热重载：用户刚在管理器里刷了新版 zip（已在 modules_update/axn_lock），
        // 不需要重启手机 —— 直接调新版的 hot_reload.sh 热覆盖文件并重启 lockd。
        // 该脚本会先 `pkill -x lockd-sup` 杀掉本进程，正常情况下走不到它返回。
        if let Some((sig, script)) = pending_update() {
            if tried_pending.as_deref() != Some(sig.as_str()) {
                tried_pending = Some(sig);
                log.say(&format!("发现待生效更新，自动热重载：{}", script));
                let _ = std::process::Command::new("/system/bin/sh")
                    .arg(&script)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
                if module_gone() {
                    log.say("模块已禁用/卸载，看门狗退出");
                    return;
                }
                if pending_update().is_none() {
                    // 脚本已删掉待生效目录（说明拷贝成功并拉起了新 lockd）
                    log.say("热重载完成，旧看门狗退出让位");
                    return;
                }
                log.say("热重载未完成，继续由旧看门狗接管");
            }
        }
        // 清掉上一轮的心跳，避免 worker 刚起来被误判成「卡死」
        let _ = fs::remove_file(BEAT);
        let spawn_at = Instant::now();
        let mut child = match std::process::Command::new(&exe)
            .arg("--worker")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                log.say(&format!(
                    "拉起 worker 失败：{}，{}ms 后重试",
                    e, backoff_ms
                ));
                thread::sleep(Duration::from_millis(backoff_ms));
                backoff_ms = (backoff_ms * 2).min(5000);
                continue;
            }
        };
        let pid = child.id();
        log.say(&format!("worker 已启动 pid={}", pid));

        // 阻塞等待 worker 退出；每 20 秒醒一次做三项轻量检查：
        // 模块是否被卸载 / worker 是否卡死（心跳过期）/ 是否有待热重载的更新包。
        let code: String = loop {
            match child.try_wait() {
                Ok(Some(st)) => break format!("{}", st),
                Ok(None) => {}
                Err(_) => break "wait-err".to_string(),
            }
            thread::sleep(Duration::from_secs(20));
            if module_gone() {
                let _ = child.kill();
                let _ = child.wait();
                log.say("模块已禁用/卸载，停止 worker 并退出");
                return;
            }
            if let Some((sig, _)) = pending_update() {
                if tried_pending.as_deref() != Some(sig.as_str()) {
                    let _ = child.kill();
                    let _ = child.wait();
                    break "update".to_string();
                }
            }
            if spawn_at.elapsed() > Duration::from_millis(STALL_MS) && !beat_is_fresh() {
                let _ = child.kill();
                let _ = child.wait();
                break "stalled（超过 120 秒没心跳，判定卡死）".to_string();
            }
        };
        if code == "update" {
            // 回到外层循环顶部：那里会触发自动热重载
            continue;
        }
        if module_gone() {
            log.say("模块已禁用/卸载，看门狗退出");
            return;
        }
        let alive = spawn_at.elapsed();
        log.say(&format!(
            "worker(pid={}) 退出（{}，运行 {} 秒），{}ms 后自动拉起",
            pid, code, alive.as_secs(), backoff_ms
        ));
        // 退避：稳定跑过 30 秒又挂 → 当偶发，500ms 就拉；刚起就挂 → 指数退避到 5 秒
        if alive < Duration::from_secs(30) {
            backoff_ms = (backoff_ms * 2).min(5000);
        } else {
            backoff_ms = 500;
        }
        thread::sleep(Duration::from_millis(backoff_ms));
    }
}

fn main() {
    ensure_data_dir();

    // worker 子进程模式：不抢 supervisor 的 flock，由 supervisor 负责单实例
    if std::env::args().any(|a| a == "--worker") {
        protect_oom(-1000);
        run_worker();
        return;
    }

    // supervisor 模式：单实例 flock，拿不到说明已有实例在跑
    let _lock = match acquire_single_instance() {
        Some(f) => f,
        None => return,
    };
    run_supervisor();
}
