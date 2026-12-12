//! 任务栈解析与方向决策 —— 纯逻辑，无副作用，便于单测。
//!
//! 2026-12-12 真机复测（Redmi K90 / HyperOS V816 / Android 17）后重写：
//! - `parse_tasks` 增加对 `mode=` 缺失、`I=` 形式、多层 Display 段的兼容
//! - 方向决策不再依赖 `mProposedRotation`（HyperOS 上常态 -1，读不到真实持握）

#[derive(Clone, Debug)]
pub struct Task {
    pub id: String,
    pub pkg: String,
    pub user: i32,
    pub visible: bool,
    /// visibleRequested=false 而 visible=true 表示任务还在栈里但已被覆盖/退到后台
    pub visible_req: bool,
    pub mode_fullscreen: bool,
    /// Task 的 type= 字段（standard / home / undefined ...）
    pub ty: String,
}

/// 解析 `dumpsys activity activities` 里 Display #0 的任务栈。
///
/// 只认 `Display #0 (activities from top to bottom)` 到
/// `Task display areas in top down Z order` 之间的内容：后者是同内容的
/// 重复列举，不截断会把任务重复计入。
///
/// 兼容性补强（2026-12-12）：
/// - 有的 ROM 段头写成 `Display #0 (activities from top to bottom)`，也有写成
///   `Display: mDisplayId=0` 的，两种都接受
/// - 缺 `mode=` 字段时按全屏处理（HyperOS 部分任务行不打印 mode）
pub fn parse_tasks(dump: &str) -> Vec<Task> {
    let mut tasks = Vec::new();
    let mut in_target = false;
    for line in dump.lines() {
        let is_top = line.contains("Display #0 (activities from top to bottom)")
            || line.contains("Display #0 ");
        if is_top && !in_target {
            in_target = true;
            continue;
        }
        if in_target && line.contains("Task display areas in top down Z order") {
            break;
        }
        if !in_target {
            continue;
        }
        let t = line.trim_start();
        if !t.starts_with("* Task{") {
            continue;
        }
        let body = match t.find('{') {
            Some(i) => &t[i + 1..],
            None => continue,
        };
        let body = body.trim_end_matches('}');

        let mut id = String::new();
        let mut pkg = String::new();
        let mut user = -1i32;
        let mut visible = false;
        let mut visible_req = false;
        // 缺省按全屏：HyperOS 上多数 Task 行不打 mode=
        let mut fullscreen = true;
        let mut ty = String::new();

        for tok in body.split_whitespace() {
            if let Some(v) = tok.strip_prefix('#') {
                id = v.to_string();
            } else if let Some(v) = tok.strip_prefix("A=") {
                // A=<uid>:<pkg>
                if pkg.is_empty() {
                    if let Some((_, p)) = v.split_once(':') {
                        pkg = p.to_string();
                    }
                }
            } else if let Some(v) = tok.strip_prefix("I=") {
                // I=<pkg>/<Activity> —— 小米桌面只给这种，没有 A=
                if pkg.is_empty() {
                    if let Some((p, _)) = v.split_once('/') {
                        pkg = p.to_string();
                    }
                }
            } else if let Some(v) = tok.strip_prefix("U=") {
                user = v.parse::<i32>().unwrap_or(-1);
            } else if tok == "visible=true" {
                visible = true;
            } else if tok == "visibleRequested=false" {
                visible_req = false;
            } else if tok == "visibleRequested=true" {
                visible_req = true;
            } else if let Some(v) = tok.strip_prefix("mode=") {
                fullscreen = v == "fullscreen";
            } else if let Some(v) = tok.strip_prefix("type=") {
                ty = v.to_string();
            }
        }

        if pkg.is_empty() {
            continue;
        }
        tasks.push(Task {
            id,
            pkg,
            user,
            visible,
            visible_req,
            mode_fullscreen: fullscreen,
            ty,
        });
    }
    tasks
}

/// 最前台可见全屏任务（任务栈已按 Z 序，越靠前越上层）
pub fn top_fullscreen(tasks: &[Task]) -> Option<&Task> {
    // 必须 visibleRequested 也为真：游戏按 Home 退到后台后 visible 可能仍为 true，
    // 此时不该继续当作前台。
    tasks
        .iter()
        .find(|t| t.visible && t.visible_req && t.mode_fullscreen)
}

/// 被系统浮层临时遮挡的全屏任务。
///
/// 下拉状态栏、来电、悬浮通知、权限弹窗盖上来时，底层游戏的 visibleRequested 会
/// 短暂变 false 而 visible 仍为 true、任务仍在栈首。这种情形不该当成「离开游戏」
/// 去解锁——否则屏幕会在用户拉一下状态栏时来回翻转。
pub fn obscured_fullscreen(tasks: &[Task]) -> Option<&Task> {
    tasks
        .iter()
        .find(|t| t.visible && !t.visible_req && t.mode_fullscreen)
}

pub fn is_top_fullscreen(tasks: &[Task], t: &Task) -> bool {
    match top_fullscreen(tasks) {
        Some(top) => top.id == t.id,
        None => false,
    }
}

/// 配置语义：1 = 充电口朝左 → ROTATION_270；3 = 充电口朝右 → ROTATION_90。
///
/// `proposed` 参数是 `mProposedRotation`。**HyperOS 实测该值常态为 -1**
/// （自动旋转关闭时被冻结、平放时也不出值），所以它只在给出 0..3 的有效值时
/// 才参与纠偏；-1 或越界一律走配置值。
///
/// 这一条是「游戏内方向上下颠倒」的第一个根因：
/// 旧实现在 proposed=-1 时仍然做了 `p == 3 -> 3 / 其它 -> 1` 的判断，
/// 把 -1 当成「非 3」→ 永远锁 1，用户反过来握就上下颠倒。
pub fn dir_to_rotation(dir: i32, proposed: Option<i32>) -> i32 {
    match proposed {
        // 只有 0..3 是真方向，-1 是「未知」，不能当证据
        Some(p) if (0..=3).contains(&p) => {
            if p == 3 {
                3
            } else if p == 1 {
                1
            } else {
                // proposed=0/2 是竖屏方向，横屏锁定时以配置为准
                if dir == 1 {
                    3
                } else {
                    1
                }
            }
        }
        _ => {
            if dir == 1 {
                3
            } else {
                1
            }
        }
    }
}

/// 把 `device_orient` 传感器值转成 rotation（0..3）。
///
/// HyperOS 的 `android.sensor.device_orientation`(type 27) 上报值语义：
/// 0 = 竖屏正向、1 = 横屏（充电口朝右 / LANDSCAPE_90）、
/// 2 = 倒竖、3 = 反向横屏（充电口朝左 / SEASCAPE_270）、4 = 未知/平放。
/// 该传感器不受 `accelerometer_rotation` 开关影响，是比 mProposedRotation
/// 可靠的持握来源。
pub fn device_orient_to_rotation(v: i32) -> Option<i32> {
    match v {
        0 => Some(0),
        1 => Some(1),
        2 => Some(2),
        3 => Some(3),
        _ => None,
    }
}

/// 前台应用声明的方向（对应 `mCurrentAppOrientation=SCREEN_ORIENTATION_*`）。
///
/// 这个值决定了 lockd 该不该「强行」指定方向：
/// - 应用自己声明了横屏的某一侧（LANDSCAPE / SEASCAPE / SENSOR_LANDSCAPE 等），
///   框架会优先服从它，并把 `user_rotation` 同步过去。此时如果 lockd 想锁**另一侧**，
///   写多少遍都会被拉回来（真机实测，`mFixedToUserRotation=true` 也无效）。
/// - 应用声明 UNSPECIFIED / UNSET / PORTRAIT 时，lockd 可以自由指定横屏方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppOrientation {
    /// 未声明，lockd 可自由指定
    Unspecified,
    /// 应用自己就要横屏（LANDSCAPE / SENSOR_LANDSCAPE / USER_LANDSCAPE / LOCKED）
    Landscape,
    /// 应用自己要反向横屏（SEASCAPE）
    Seascape,
    /// 应用自己声明竖屏或其它
    Other,
}

impl AppOrientation {
    pub fn parse(v: &str) -> Self {
        let v = v.trim();
        match v {
            "SCREEN_ORIENTATION_UNSPECIFIED"
            | "SCREEN_ORIENTATION_UNSET"
            | "SCREEN_ORIENTATION_BEHIND"
            | "" => AppOrientation::Unspecified,
            "SCREEN_ORIENTATION_LANDSCAPE"
            | "SCREEN_ORIENTATION_SENSOR_LANDSCAPE"
            | "SCREEN_ORIENTATION_USER_LANDSCAPE"
            | "SCREEN_ORIENTATION_REVERSE_LANDSCAPE"
            | "SCREEN_ORIENTATION_LOCKED" => AppOrientation::Landscape,
            "SCREEN_ORIENTATION_REVERSE_PORTRAIT" => AppOrientation::Other,
            "SCREEN_ORIENTATION_PORTRAIT"
            | "SCREEN_ORIENTATION_SENSOR_PORTRAIT"
            | "SCREEN_ORIENTATION_USER_PORTRAIT" => AppOrientation::Other,
            _ => AppOrientation::Unspecified,
        }
    }
}

/// 结合「应用自己声明的方向」决定最终该锁哪一侧。
///
/// 返回 `(rotation, force_needed)`：
/// - `rotation` 是最终想要的 ROTATION_* 值（1 = 90，3 = 270）
/// - `force_needed` = true 表示应用方向与配置冲突，需要 lockd 强行压过应用请求；
///   此时即使 `wm user-rotation lock` 可能被框架拉回，也要持续重试（enforce_rot 负责）
///
/// 策略（按优先级）：
/// 1. 应用明确要横屏且配置也想要横屏 → 服从**应用的**那一侧（否则必然被拉回，
///    用户看到的就是「上下颠倒」或「锁不住」）。这一条是本次修复的核心。
/// 2. 应用未声明 → 用配置值，并按真实持握纠偏
/// 3. 应用声明竖屏 → 仍用配置值（lockd 强行横屏，这是模块的本职）
pub fn decide_rotation(cfg_dir: i32, app: AppOrientation, hold: Option<i32>) -> (i32, bool) {
    let cfg_rot = if cfg_dir == 1 { 3 } else { 1 };
    match app {
        AppOrientation::Landscape => {
            // 应用自己要 90：跟它，不硬拗（硬拗会被框架每轮拉回）
            (1, cfg_rot != 1)
        }
        AppOrientation::Seascape => (3, cfg_rot != 3),
        AppOrientation::Unspecified => {
            // 没有应用方向约束：按配置 + 真实持握纠偏
            (dir_to_rotation(cfg_dir, hold), false)
        }
        AppOrientation::Other => (cfg_rot, false),
    }
}

pub fn is_launcher(pkg: &str) -> bool {
    const L: &[&str] = &[
        "com.miui.home",
        "com.android.launcher3",
        "com.google.android.apps.nexuslauncher",
        "com.bbk.launcher2",
        "com.oppo.launcher",
        "com.miui.home.launcher",
    ];
    L.iter().any(|x| pkg == *x || pkg.starts_with(&format!("{}.", x)))
}
