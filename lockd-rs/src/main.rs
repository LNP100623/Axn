//! lockd — 游戏方向/满帧锁定守护进程（Rust 重写）
//!
//! 判定锚点：主屏（Display #0）任务栈里「最前台可见全屏任务」，
//! 不是焦点窗口。焦点一变就判离开游戏会导致下拉状态栏/收小窗时页面乱转。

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

/// 未锁定时轮询间隔。原 C 版是 350ms，这是「进游戏迟迟不锁」的主因
const LOOP_MS: u64 = 120;
/// 锁定后轮询间隔
const LOOP_LOCKED_MS: u64 = 80;
/// 连续这么多轮 unrecognized 才释放（短暂系统浮层不抖动）
const UNKNOWN_ROUNDS: u32 = 3;

// ============================ 日志 ============================

fn now_hms() -> String {
    // 只取时分秒：用 date 拉起太贵，直接读 /proc/uptime 换算不现实，
    // 这里用一次轻量 date 调用，每秒最多几次，可接受
    let out = Command::new("/system/bin/date").arg("+%H:%M:%S").output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        Err(_) => String::from("--:--:--"),
    }
}

struct Logger {
    debug: bool,
    fp: Option<fs::File>,
}

impl Logger {
    fn new() -> Self {
        let debug = std::path::Path::new(DEBUG_FLAG).exists();
        Logger { debug, fp: None }
    }

    fn refresh(&mut self) {
        let d = std::path::Path::new(DEBUG_FLAG).exists();
        if d != self.debug {
            self.debug = d;
            self.info(if d { "debug 输出 已开启" } else { "debug 输出 已关闭" });
        }
    }

    fn write(&mut self, s: &str) {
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

    fn say(&mut self, msg: &str) {
        self.info(msg);
    }
}

// ============================ 系统命令 ============================

struct Cmd {
    log: Logger,
}

impl Cmd {
    /// 执行命令，返回退出码（-1 表示启动失败）。debug 下记录命令与 rc。
    fn run(&mut self, prog: &str, args: &[&str]) -> i32 {
        let full = format!("{} {}", prog, args.join(" "));
        let out = Command::new(prog).args(args).output();
        match out {
            Ok(o) => {
                let rc = o.status.code().unwrap_or(-1);
                if self.log.debug {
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
                if self.log.debug {
                    self.log.write(&format!("cmd[spawn-err] {} => {}", full, e));
                }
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
    /// 本轮期望的帧率（来自当前游戏配置，0 = 不锁）
    desired_fps: i32,
    /// 全局强锁档位（0 = 关），来自 FORCE_FPS
    force_fps: i32,
    /// 强锁模式，`diehot` = 无条件反复压住
    force_mode: String,
    force_mtime: Option<(Option<std::time::SystemTime>, Option<std::time::SystemTime>)>,
    /// 设备支持的 (帧率, mode id)，降序缓存
    supported: Vec<(i32, u32)>,
    /// 当前已强锁到的档位（0 = 没在强锁）
    force_applied: i32,
    /// 上次无条件下发时刻（diehot 限速）
    last_force: Option<Instant>,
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
            desired_fps: 0,
            force_fps: 0,
            force_mode: String::new(),
            force_mtime: None,
            supported: Vec::new(),
            force_applied: 0,
            last_force: None,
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

    // ---------------- 锁定/释放 ----------------

    /// mProposedRotation 是唯一可靠的「真实持握方向」来源：ROTATION_90 → 锁 1，
    /// ROTATION_270 → 锁 3。关自动旋转后传感器冻结，所以必须在锁定前读。
    fn read_proposed_rotation(&mut self) -> Option<i32> {
        let dump = self.cmd.capture("/system/bin/dumpsys", &["window", "displays"])?;
        for line in dump.lines() {
            let t = line.trim_start();
            if let Some(rest) = t.strip_prefix("mProposedRotation=ROTATION_") {
                return rest.trim().parse::<i32>().ok();
            }
        }
        None
    }

    fn apply_lock(&mut self, dir: i32) {
        // 必须在关自动旋转之前读真实持握方向
        let proposed = self.read_proposed_rotation();

        let rot = match (dir, proposed) {
            // dir=3（充电口朝右）：按真实持握判断该锁 90 还是 270
            (3, Some(p)) => parse::dir_to_rotation(dir, Some(p)),
            (1, Some(p)) => parse::dir_to_rotation(dir, Some(p)),
            _ => parse::dir_to_rotation(dir, None),
        };

        self.cmd.run("/system/bin/wm", &["fixed-to-user-rotation", "enabled"]);
        self.cmd.run("/system/bin/wm", &["set-ignore-orientation-request", "false"]);
        self.cmd.run("/system/bin/settings", &["put", "system", "accelerometer_rotation", "0"]);
        let rs = rot.to_string();
        self.cmd.run("/system/bin/settings", &["put", "system", "user_rotation", &rs]);
        self.cmd.run("/system/bin/wm", &["user-rotation", "lock", &rs]);
    }

    fn apply_unlock(&mut self) {
        // 退出游戏后是否继续保持「方向锁定」（控制中心自动旋转开关 = 关）由开关决定：
        //   .keep_orient_lock 存在 -> accelerometer_rotation=0，屏幕锁竖屏不乱转
        //   不存在（默认）        -> accelerometer_rotation=1，恢复正常自动旋转
        let keep = std::path::Path::new(KEEP_LOCK_AFTER_EXIT).exists();
        let acc = if keep { "0" } else { "1" };
        self.cmd.run("/system/bin/wm", &["user-rotation", "lock", "0"]);
        self.cmd.run("/system/bin/settings", &["put", "system", "user_rotation", "0"]);
        self.cmd.run("/system/bin/settings", &["put", "system", "accelerometer_rotation", acc]);
        self.cmd.run("/system/bin/wm", &["set-ignore-orientation-request", "true"]);
        self.cmd.run("/system/bin/wm", &["fixed-to-user-rotation", "disabled"]);
        self.cur_fps = 0;
    }

    /// 锁帧：SurfaceFlinger 1035 = setRefreshRateTo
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

    /// SurfaceFlinger 1035 = setActiveMode，参数是 **mode id 而非刷新率数值**。
    /// 必须先查 display modes 找到目标刷新率对应的 id，直接传 120 会无效。
    fn find_mode_id(&mut self, fps: i32) -> Option<u32> {
        let dump = self.cmd.capture("/system/bin/dumpsys", &["SurfaceFlinger"])?;
        let want = format!("vsyncRate={}.", fps);
        for line in dump.lines() {
            if !line.contains("vsyncRate=") {
                continue;
            }
            if !line.contains(&want) {
                continue;
            }
            // id=0, hwcId=0, resolution=..., vsyncRate=120.00
            for tok in line.split(|c| c == '{' || c == ',' || c == ' ') {
                if let Some(v) = tok.trim().strip_prefix("id=") {
                    if let Ok(n) = v.trim().parse::<u32>() {
                        return Some(n);
                    }
                }
            }
        }
        None
    }

    /// 游戏内锁帧：与全局强锁同一套压制逻辑（normal 模式）。
    /// 不再是「设一次就撒手」，每轮都会核对一次，被游戏自己改回去就压回来。
    fn apply_fps(&mut self, fps: i32) {
        if fps <= 0 {
            return;
        }
        self.enforce_fps_to(fps, false);
    }

    /// 把目标帧率写进 SurfaceFlinger，返回实际生效的档位。
    /// 设备不支持该档时回退到不高于目标的最高档，都没有则取最高。
    fn write_mode(&mut self, fps: i32) -> Option<i32> {
        self.ensure_supported();
        let pick = pick_mode(&self.supported, fps)?;
        let ms = pick.1.to_string();
        self.cmd.run("/system/bin/service", &["call", "SurfaceFlinger", "1035", "i32", &ms]);
        if pick.0 != fps {
            self.cmd
                .log
                .info(&format!("fps {} 不支持，用 {}Hz (mode {})", fps, pick.0, pick.1));
        }
        Some(pick.0)
    }

    /// 读一次设备支持的 (帧率, mode id) 列表，降序。设备不变就不重读。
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

    /// 按「当前前台包名」做锁定/释放决策。正常前台与被浮层遮挡两种情况共用。
    fn handle_foreground(&mut self, pkg: &str, user: i32) {
        let pkg = pkg.to_string();

        // 桌面：快通道立即释放，绕开 MIUI 按 Home 后 visible 仍为 true 的拖沓
        if parse::is_launcher(&pkg) {
            if self.locked {
                self.apply_unlock();
                self.locked = false;
                self.locked_pkg.clear();
                self.window_hold = false;
                self.cmd.log.say(&format!("unlocked:{} (回到桌面)", self.locked_pkg));
            }
            self.unknown_rounds = 0;
            self.debug_line(&pkg, 0, false, 0);
            return;
        }

        match find_game(&self.games, &pkg, user) {
            Some(cfg) => {
                let dir = cfg.dir;
                let fps = cfg.fps;
                self.unknown_rounds = 0;
                self.window_hold = false;

                if !self.locked {
                    self.apply_lock(dir);
                    self.locked = true;
                    self.locked_pkg = pkg.clone();
                    self.cmd.log.say(&format!("locked:{} rotation={}", pkg, parse::dir_to_rotation(dir, None)));
                }
                // 全局强锁优先：开了就不按游戏配置另外锁（tick 开头已压住全局档位）
                if self.force_fps <= 0 {
                    self.apply_fps(fps);
                }
                self.enforce_acc_off();
                self.debug_line(&pkg, parse::dir_to_rotation(dir, None), true, fps);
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
        let line = format!(
            "diag fg={} rot={} awake=1 kg=0 locked={} want={} fps={}",
            fg,
            rot,
            if locked { 1 } else { 0 },
            if locked { 1 } else { 0 },
            fps
        );
        self.cmd.log.write(&line);
    }
}

// ============================ 启动 ============================

fn ensure_data_dir() {
    let _ = fs::create_dir_all(DATA);
}

fn main() {
    ensure_data_dir();
    let mut d = Daemon::new();
    d.cmd.log.say(&format!("lockd v2.0.0 (rust) 启动 pid={}", std::process::id()));

    // 开机/启动时先复位，避免上次异常退出残留横屏
    if d.locked {
        d.apply_unlock();
    }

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
