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
/// 锁定时长守卫：连这些轮都没能生效就换下一套命令重试
const LOCK_RETRY_ROUNDS: u32 = 4;

/// 未锁定时轮询间隔。原 C 版是 350ms，这是「进游戏迟迟不锁」的主因
const LOOP_MS: u64 = 120;
/// 锁定后轮询间隔
const LOOP_LOCKED_MS: u64 = 80;
/// 连续这么多轮 unrecognized 才释放（短暂系统浮层不抖动）
const UNKNOWN_ROUNDS: u32 = 3;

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
    let txt = match fs::read_to_string(CONF) {
        Ok(t) => t,
        Err(_) => return m,
    };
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
        let dir = f.get(1).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
        let fps = f.get(2).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
        let user = f.get(3).and_then(|s| s.parse::<i32>().ok()).unwrap_or(-1);
        if dir == 0 {
            continue;
        }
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
    /// 上次无条件下发时刻（diehot 限速）
    last_force: Option<Instant>,
    /// 当前锁定写入的 rotation 值（1 或 3），供每轮核验
    applied_rot: i32,
    /// 连续多少轮核验失败（HyperOS 把 user_rotation 顶回 0）
    rot_miss_rounds: u32,
    /// 上次核验/纠正时刻，避免每 80ms 都跑 dumpsys
    last_rot_check: Option<Instant>,
    /// diag 行节流时刻
    last_diag: Option<Instant>,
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
            last_force: None,
            applied_rot: 0,
            rot_miss_rounds: 0,
            last_rot_check: None,
            last_diag: None,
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

    /// 屏幕是否亮着
    fn awake(&mut self) -> bool {
        match self.cmd.capture("/system/bin/dumpsys", &["power"]) {
            Some(s) => {
                for line in s.lines() {
                    if let Some(v) = line.trim().strip_prefix("mWakefulness=") {
                        return v.starts_with("Awake");
                    }
                }
                true
            }
            None => true,
        }
    }

    // ---------------- 方向读取 ----------------

    /// 读真实持握方向。
    ///
    /// 顺序：
    /// 1. `device_orient` 传感器（HyperOS 的 type 27）——不受 accelerometer_rotation
    ///    开关影响，是唯一在锁定状态下仍可信的来源
    /// 2. `mProposedRotation`——只在 0..3 时采信（本机常态 -1）
    ///
    /// 返回 0..3 的 rotation；读不到返回 None。
    fn read_hold_rotation(&mut self) -> Option<i32> {
        if let Some(v) = self.read_device_orient() {
            if let Some(r) = parse::device_orient_to_rotation(v) {
                return Some(r);
            }
        }
        self.read_proposed_rotation()
    }

    /// 读前台应用自己声明的方向（SCREEN_ORIENTATION_*）。
    ///
    /// 这是「锁 270 却被拽回 90」的真正原因：当应用声明了
    /// `SCREEN_ORIENTATION_LANDSCAPE`，Android 框架会**优先用应用的请求**，
    /// 并把 `user_rotation` 一起同步成应用方向；此时 `wm user-rotation lock 3`
    /// 无论怎么写都会被拉回 1（真机实测：mFixedToUserRotation=true 也没用）。
    ///
    /// 所以必须先看应用要什么，再决定是「让应用自己锁」还是「强行指定另一侧」。
    ///
    /// 连续读 3 次取最后一次有效值：刚切到游戏那一两百毫秒内，
    /// mCurrentAppOrientation 可能还是上一个应用（桌面）留下的值。
    fn read_app_orientation(&mut self) -> Option<parse::AppOrientation> {
        let mut last = None;
        for _ in 0..3 {
            if let Some(dump) = self.cmd.capture("/system/bin/dumpsys", &["window", "displays"]) {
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

    /// mProposedRotation 只在 0..3 时可信：本机（HyperOS + acc=0）常态 -1。
    fn read_proposed_rotation(&mut self) -> Option<i32> {
        let dump = self.cmd.capture("/system/bin/dumpsys", &["window", "displays"])?;
        for line in dump.lines() {
            let t = line.trim_start();
            if let Some(rest) = t.strip_prefix("mProposedRotation=ROTATION_") {
                let v = rest.trim().parse::<i32>().ok()?;
                return if (0..=3).contains(&v) { Some(v) } else { None };
            }
        }
        None
    }

    /// 读当前双屏实际 rotation（0..3），用于核验锁是否真的生效。
    fn read_display_rotation(&mut self) -> Option<i32> {
        let dump = self.cmd.capture("/system/bin/dumpsys", &["window", "displays"])?;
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

    // ---------------- 锁定/释放 ----------------

    /// 锁定横屏。
    ///
    /// 关键修正：
    /// - `set-ignore-orientation-request` 在 HyperOS 上无效，只作为「尽力而为」下发，
    ///   不再指望它压住应用的方向请求
    /// - 真正生效的是 `fixed-to-user-rotation enabled_if_no_auto_rotation`
    ///   + `accelerometer_rotation 0` + `wm user-rotation lock N`
    /// - `enabled_if_no_auto_rotation` 在 acc=0 时才生效且不与 lock 打架，比 `enabled` 稳；
    ///   万一 ROM 不认，退回 `enabled`
    fn apply_lock(&mut self, dir: i32) {
        // 必须在关自动旋转之前读真实持握方向（acc=0 之后传感器可能被冻结）
        let hold = self.read_hold_rotation();
        let app = self
            .read_app_orientation()
            .unwrap_or(parse::AppOrientation::Unspecified);
        let (rot, conflict) = parse::decide_rotation(dir, app, hold);

        if conflict {
            self.cmd.log.info(&format!(
                "应用自己要 {:?}，与配置冲突；强制锁 rot={}",
                app, rot
            ));
        }

        // 1) 先关自动旋转，让固定方向能生效
        self.cmd.run("/system/bin/settings", &["put", "system", "accelerometer_rotation", "0"]);
        // 2) 固定到用户旋转（enabled_if_no_auto_rotation 是本机实测更稳的写法）
        let rc = self.cmd.run(
            "/system/bin/wm",
            &["fixed-to-user-rotation", "enabled_if_no_auto_rotation"],
        );
        if rc != 0 {
            self.cmd.run("/system/bin/wm", &["fixed-to-user-rotation", "enabled"]);
        }
        // 3) 尽力压住应用自身的方向请求（本机无效，但不影响，留着兼容其它 ROM）
        self.cmd.run("/system/bin/wm", &["set-ignore-orientation-request", "false"]);
        // 4) 写 user_rotation 并用 wm 锁
        let rs = rot.to_string();
        self.cmd.run("/system/bin/settings", &["put", "system", "user_rotation", &rs]);
        self.cmd.run("/system/bin/wm", &["user-rotation", "lock", &rs]);

        self.applied_rot = rot;
        self.rot_miss_rounds = 0;
        self.last_rot_check = Some(Instant::now());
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
    fn enforce_rot(&mut self) {
        if !self.locked || self.applied_rot == 0 {
            return;
        }
        // 节流：最多每 300ms 核验一次，避免每 80ms 跑一遍 dumpsys
        let due = self
            .last_rot_check
            .map(|t| t.elapsed() >= Duration::from_millis(300))
            .unwrap_or(true);
        if !due {
            return;
        }
        self.last_rot_check = Some(Instant::now());

        // 1) 先看 settings（很便宜），被改回就立刻重写
        let want = self.applied_rot.to_string();
        let cur = self.cmd.settings_get("user_rotation");
        let acc = self.cmd.settings_get("accelerometer_rotation");
        if cur.as_deref() != Some(want.as_str()) || acc.as_deref() != Some("0") {
            self.rot_miss_rounds += 1;
            self.cmd
                .run("/system/bin/settings", &["put", "system", "accelerometer_rotation", "0"]);
            self.cmd.run("/system/bin/settings", &["put", "system", "user_rotation", &want]);
            self.cmd.run("/system/bin/wm", &["user-rotation", "lock", &want]);
            if self.rot_miss_rounds <= 3 || self.rot_miss_rounds % 50 == 0 {
                self.cmd.log.info(&format!(
                    "方向被顶掉，已重写 rot={} (第{}次)",
                    want, self.rot_miss_rounds
                ));
            }
            if self.rot_miss_rounds == LOCK_RETRY_ROUNDS {
                self.cmd.run("/system/bin/wm", &["fixed-to-user-rotation", "enabled"]);
                self.cmd.run("/system/bin/wm", &["user-rotation", "lock", &want]);
            }
            return;
        }

        // 2) settings 已正确，再核对屏幕真实方向（必查，不再挂在计数条件上）
        let actual = match self.read_display_rotation() {
            Some(a) => a,
            None => return,
        };
        if actual == self.applied_rot {
            // 真正到位了，把连败计数清掉
            if self.rot_miss_rounds > LOCK_RETRY_ROUNDS * 3 {
                self.cmd.log.info(&format!("方向已稳定在 rot={}", actual));
            }
            self.rot_miss_rounds = 0;
            return;
        }

        self.rot_miss_rounds += 1;

        // 连续压不住：说明前台应用在用自己声明的方向（典型是
        // SCREEN_ORIENTATION_LANDSCAPE 的游戏，框架每轮把方向拉回它要的那侧）。
        // 此时继续硬拗只会空转 + 刷日志，改为跟应用走并说清原因。
        if self.rot_miss_rounds >= LOCK_RETRY_ROUNDS {
            if let Some(app) = self.read_app_orientation() {
                let follow = match app {
                    parse::AppOrientation::Landscape => Some(1),
                    parse::AppOrientation::Seascape => Some(3),
                    _ => None,
                };
                if let Some(f) = follow {
                    if f != self.applied_rot {
                        self.cmd.log.info(&format!(
                            "应用要求横屏 {:?}，系统拒绝转到 rot={}；改为跟随应用 rot={}（避免上下颠倒）",
                            app, self.applied_rot, f
                        ));
                        self.applied_rot = f;
                        let fs = f.to_string();
                        self.cmd
                            .run("/system/bin/settings", &["put", "system", "user_rotation", &fs]);
                        self.cmd.run("/system/bin/wm", &["user-rotation", "lock", &fs]);
                        self.rot_miss_rounds = 0;
                        return;
                    }
                }
            }
            if self.rot_miss_rounds % 30 == 0 {
                self.cmd.log.info(&format!(
                    "屏幕未转到 rot={}（当前 {}），应用方向未声明，继续重试",
                    self.applied_rot, actual
                ));
            }
        }
        self.cmd.run("/system/bin/wm", &["user-rotation", "lock", &want]);
    }

    fn apply_unlock(&mut self) {
        // 退出游戏后是否继续保持「方向锁定」（控制中心自动旋转开关 = 关）由开关决定：
        //   .keep_orient_lock 存在 -> accelerometer_rotation=0，屏幕锁竖屏不乱转
        //   不存在（默认）        -> accelerometer_rotation=1，恢复正常自动旋转
        let keep = std::path::Path::new(KEEP_LOCK_AFTER_EXIT).exists();
        self.cmd.run("/system/bin/wm", &["user-rotation", "lock", "0"]);
        self.cmd.run("/system/bin/settings", &["put", "system", "user_rotation", "0"]);
        // 先退 fixed-to-user-rotation 再改 acc，否则会被压回 0
        self.cmd.run("/system/bin/wm", &["fixed-to-user-rotation", "default"]);
        self.cmd.run("/system/bin/wm", &["set-ignore-orientation-request", "reset"]);
        let acc = if keep { "0" } else { "1" };
        self.cmd.run("/system/bin/settings", &["put", "system", "accelerometer_rotation", acc]);
        self.cur_fps = 0;
        self.applied_rot = 0;
        self.rot_miss_rounds = 0;
        self.last_rot_check = None;
    }

    /// 锁定期间确保自动旋转处于关闭状态
    fn enforce_acc_off(&mut self) {
        match self.cmd.settings_get("accelerometer_rotation").as_deref() {
            Some("0") => {}
            _ => {
                self.cmd.run("/system/bin/settings", &["put", "system", "accelerometer_rotation", "0"]);
                let rot = if self.locked {
                    match self.cmd.settings_get("user_rotation").as_deref() {
                        Some("3") => "3",
                        _ => "1",
                    }
                } else {
                    "0"
                };
                self.cmd.run("/system/bin/wm", &["user-rotation", "lock", rot]);
            }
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
    fn enforce_fps_to(&mut self, want: i32, diehot: bool) {
        if want <= 0 {
            return;
        }
        let gap = if diehot { 1500 } else { 1000 };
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

        if !diehot && self.current_mode_id() == Some(pick.1) {
            if self.force_applied != pick.0 {
                self.force_applied = pick.0;
                self.cmd
                    .log
                    .info(&format!("强锁帧率 {}Hz (mode {})", pick.0, pick.1));
            }
            return;
        }
        self.last_force = Some(Instant::now());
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

    /// 游戏内锁帧：与全局强锁同一套压制逻辑（normal 模式）。
    /// 不再是「设一次就撒手」，每轮都会核对一次，被游戏自己改回去就压回来。
    ///
    /// 状态刻意与全局强锁分开（`game_fps_applied`），否则两边互相清零，
    /// 日志会在「已关闭 / 120Hz」之间反复刷、节流也失效。
    fn apply_fps(&mut self, fps: i32) {
        if fps <= 0 {
            self.game_fps_applied = 0;
            return;
        }
        // 必须节流 + 先核对当前档位：
        // 旧实现每轮无条件重发 `service call SurfaceFlinger 1035`，
        // 80ms 一轮会把 log 刷成几百行、也白白耗电。
        let due = self
            .last_game_force
            .map(|t| t.elapsed() >= Duration::from_millis(1000))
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
            if !line.contains("vsyncRate=") || !line.contains("id=") {
                continue;
            }
            let rate = line
                .split("vsyncRate=")
                .nth(1)
                .and_then(|r| r.split(|c: char| c == '.' || c == ' ').next())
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
    fn current_mode_id(&mut self) -> Option<u32> {
        let out = self.cmd.capture("/system/bin/dumpsys", &["SurfaceFlinger"])?;
        for line in out.lines() {
            if let Some(pos) = line.find("activeMode={id=") {
                let rest = &line[pos + "activeMode={id=".len()..];
                let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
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
            // 同 handle_foreground：只看「是否已锁 + 锁的是 manual」，
            // 不拿配置值和 applied_rot 比（apply_lock 会因应用冲突改写它）
            if !self.locked || self.locked_pkg != "@manual" {
                self.apply_lock(dir);
                self.locked = true;
                self.locked_pkg = "@manual".to_string();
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
                    if self.cmd.log.debug {
                        self.cmd.log.say(&format!("obj:{} 被浮层遮挡，按该任务处理", t.pkg));
                    }
                    let pkg = t.pkg.clone();
                    let user = t.user;
                    self.handle_foreground(&pkg, user);
                    return;
                }
                self.on_unknown("无全屏任务");
                return;
            }
        };

        let pkg = top.pkg.clone();
        let user = top.user;
        self.handle_foreground(&pkg, user);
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

    /// 按「当前前台包名」做锁定/释放决策。正常前台与被浮层遮挡两种情况共用。
    fn handle_foreground(&mut self, pkg: &str, user: i32) {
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
            self.unknown_rounds = 0;
            self.debug_line(&pkg, 0, false, 0);
            return;
        }

        match find_game(&self.games, &pkg, user).cloned() {
            Some(cfg) => {
                let dir = cfg.dir;
                let fps = cfg.fps;
                self.unknown_rounds = 0;
                self.window_hold = false;

                // 注意：判定「是否需要重新上锁」不能拿配置值 != applied_rot，
                // 因为 apply_lock 会因应用方向冲突而改写 applied_rot（跟随应用）。
                // 那样会导致每轮都判成「不一致」→ 反复重锁 + 日志刷屏（实测 98 行/30 秒）。
                // 正确做法：只按「是否已锁 + 锁的是不是这个包」判断，
                // 方向是否还在由 enforce_rot 持续核验。
                if !self.locked || self.locked_pkg != pkg {
                    self.apply_lock(dir);
                    self.locked = true;
                    self.locked_pkg = pkg.clone();
                    self.cmd
                        .log
                        .say(&format!("locked:{} rotation={}", pkg, self.applied_rot));
                }
                // 全局强锁优先：开了就不按游戏配置另外锁（tick 开头已压住全局档位）
                if self.force_fps <= 0 {
                    self.apply_fps(fps);
                }
                self.enforce_acc_off();
                self.enforce_rot();
                self.debug_line(&pkg, self.applied_rot, true, fps);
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
                self.unknown_rounds = 0;
                self.debug_line(&pkg, 0, false, 0);
            }
        }
    }

    fn on_unknown(&mut self, why: &str) {
        // 查询失败或无全屏任务：短暂宽限，避免系统浮层/转场造成方向抖动。
        // 计数不清零，攒够 UNKNOWN_ROUNDS 才放手。
        self.unknown_rounds += 1;
        if self.unknown_rounds >= UNKNOWN_ROUNDS && self.locked && !self.window_hold {
            let p = self.locked_pkg.clone();
            self.apply_unlock();
            self.locked = false;
            self.locked_pkg.clear();
            self.cmd.log.say(&format!("unlocked:{} ({})", p, why));
            self.unknown_rounds = 0;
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
        let line = format!(
            "diag fg={} rot={} awake=1 locked={} want={} fps={}",
            fg,
            rot,
            if locked { 1 } else { 0 },
            if locked { 1 } else { 0 },
            fps
        );
        self.cmd.log.write(&line);
    }
}

/// 配置方向 → rotation 的映射已移到 `parse::decide_rotation`，
/// 因为现在还要考虑「应用自己声明的方向」和「真实持握」。
/// 这里故意不留只取配置值的简化版，避免以后被误用。

// ============================ 启动 ============================

fn ensure_data_dir() {
    let _ = fs::create_dir_all(DATA);
}

fn main() {
    ensure_data_dir();
    let mut d = Daemon::new();
    d.cmd.log.say(&format!("lockd v2.1.0 (rust) 启动 pid={}", std::process::id()));

    // 启动时不要盲改系统状态：只在确实知道自己在锁的时候才复位。
    // 旧实现这里写 `if d.locked` 而 d.locked 初值恒 false，等于没做事，
    // 但会让人误以为已经复位。这里明确只做数据目录准备。
    let _ = std::path::Path::new(&format!("{}/.started", DATA));

    let mut last_awake = Instant::now();
    loop {
        d.tick();
        let wait = if d.locked { LOOP_LOCKED_MS } else { LOOP_MS };
        thread::sleep(Duration::from_millis(wait));
        // 长时间不亮屏就降频，省电
        if !d.awake() && last_awake.elapsed() > Duration::from_secs(30) {
            thread::sleep(Duration::from_millis(1500));
        } else {
            last_awake = Instant::now();
        }
    }
}
