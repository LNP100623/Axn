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

    /// 目标档位超出设备能力时回退到本机最高可用档
    fn apply_fps(&mut self, fps: i32) {
        if fps <= 0 || fps == self.cur_fps {
            return;
        }
        let mut target = fps;
        let mut id = self.find_mode_id(target);
        if id.is_none() {
            // 回退：挑本机最高的 vsyncRate
            let dump = match self.cmd.capture("/system/bin/dumpsys", &["SurfaceFlinger"]) {
                Some(d) => d,
                None => return,
            };
            let mut best_fps = 0i32;
            let mut best_id: Option<u32> = None;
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
                    if r > best_fps {
                        best_fps = r;
                        best_id = Some(m);
                    }
                }
            }
            if let Some(m) = best_id {
                target = best_fps;
                id = Some(m);
                self.cmd.log.info(&format!("fps {} 不支持，回退到 {}Hz (mode {})", fps, best_fps, m));
            }
        }
        if let Some(m) = id {
            let ms = m.to_string();
            self.cmd.run("/system/bin/service", &["call", "SurfaceFlinger", "1035", "i32", &ms]);
            self.cur_fps = target;
        }
    }

    // ---------------- 主循环一步 ----------------

    fn tick(&mut self) {
        self.cmd.log.refresh();
        self.reload_config_if_changed();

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
                self.apply_fps(fps);
                // 部分游戏（实测 COD）启动后会自己把自动旋转改回 1。
                // 自动旋转开启时 wm user-rotation lock 不生效，屏幕就会跟着重力乱转，
                // 表现为「锁了但没效果」。锁定期间每轮核查一遍，被顶掉就压回。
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
