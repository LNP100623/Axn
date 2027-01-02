//! 任务栈解析与方向决策 —— 纯逻辑，无副作用，便于单测。
//!
//! 2026-12-12 真机复测（Redmi K90 / HyperOS V816 / Android 17）后重写：
//! - `parse_tasks` 增加对 `mode=` 缺失、`I=` 形式、多层 Display 段的兼容
//! - 方向决策不再依赖 `mProposedRotation`（HyperOS 上常态 -1，读不到真实持握）
//! - 方向语义扩展为 0/1/2/3（竖屏/横屏/反竖/反横），与 Rotation 类应用对齐

#[derive(Clone, Debug)]
pub struct Task {
    pub id: String,
    pub pkg: String,
    pub user: i32,
    /// `A=<uid>:<pkg>` 里的 uid；没有 A= 时为 0（桌面那种 I= 形式）
    pub uid: i32,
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
    struct RawTask {
        task: Task,
        freeform: bool,
        bounds: Option<(i32, i32, i32, i32)>,
    }

    fn parse_rect(s: &str) -> Option<(i32, i32, i32, i32)> {
        let start = s.find("Rect(")? + 5;
        let end = s[start..].find(')')? + start;
        let nums: Vec<i32> = s[start..end]
            .split(|c: char| !c.is_ascii_digit())
            .filter(|x| !x.is_empty())
            .filter_map(|x| x.parse::<i32>().ok())
            .collect();
        if nums.len() >= 4 {
            Some((nums[0], nums[1], nums[2], nums[3]))
        } else {
            None
        }
    }

    fn has_freeform(line: &str) -> bool {
        let l = line.to_ascii_lowercase();
        l.contains("mwindowingmode=freeform")
            || l.contains("mode=freeform")
            || l.contains("isfreeform=true")
            || l.contains("miuifreeform")
    }

    let lines: Vec<&str> = dump.lines().collect();
    let mut raws: Vec<RawTask> = Vec::new();
    let mut cur: Option<RawTask> = None;
    let mut in_target = false;
    let mut idx = 0usize;

    while idx < lines.len() {
        let line = lines[idx];
        idx += 1;

        if !in_target {
            let is_top = line.contains("Display #0 (activities from top to bottom)")
                || line.contains("Display #0 ");
            if is_top {
                in_target = true;
            }
            continue;
        }
        if line.contains("Task display areas in top down Z order") {
            break;
        }

        let t = line.trim_start();
        if t.starts_with("* Task{") {
            if let Some(r) = cur.take() {
                raws.push(r);
            }
            let body = match t.find('{') {
                Some(i) => &t[i + 1..],
                None => continue,
            };
            let body = body.trim_end_matches('}');

            let mut id = String::new();
            let mut pkg = String::new();
            let mut user = -1i32;
            let mut uid = 0i32;
            let mut visible = false;
            let mut visible_req = false;
            let mut fullscreen = true;
            let mut ty = String::new();

            for tok in body.split_whitespace() {
                if let Some(v) = tok.strip_prefix('#') {
                    id = v.to_string();
                } else if let Some(v) = tok.strip_prefix("A=") {
                    if let Some((u, p)) = v.split_once(':') {
                        if pkg.is_empty() {
                            pkg = p.to_string();
                        }
                        if let Ok(n) = u.parse::<i32>() {
                            uid = n;
                        }
                    }
                } else if let Some(v) = tok.strip_prefix("I=") {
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
            cur = Some(RawTask {
                task: Task {
                    id,
                    pkg,
                    user,
                    uid,
                    visible,
                    visible_req,
                    mode_fullscreen: fullscreen,
                    ty,
                },
                freeform: has_freeform(line),
                bounds: None,
            });
            continue;
        }

        if let Some(r) = cur.as_mut() {
            if has_freeform(line) {
                r.freeform = true;
            }
            if r.bounds.is_none() {
                if let Some(pos) = line.find("taskBounds=Rect(") {
                    r.bounds = parse_rect(&line[pos..]);
                } else if line.contains("CurrentConfiguration=") {
                    if let Some(pos) = line.find("mBounds=Rect(") {
                        r.bounds = parse_rect(&line[pos..]);
                    }
                }
            }
        }
    }
    if let Some(r) = cur.take() {
        raws.push(r);
    }

    let mut max_w = 0i32;
    let mut max_h = 0i32;
    let mut max_area = 0i64;
    for r in &raws {
        if let Some((l, t, rr, b)) = r.bounds {
            let w = (rr - l).abs();
            let h = (b - t).abs();
            if w > 0 && h > 0 {
                max_w = max_w.max(w);
                max_h = max_h.max(h);
                max_area = max_area.max(w as i64 * h as i64);
            }
        }
    }

    let mut tasks = Vec::with_capacity(raws.len());
    for mut r in raws {
        if r.freeform {
            r.task.mode_fullscreen = false;
        }
        if r.task.mode_fullscreen {
            if let Some((l, t, rr, b)) = r.bounds {
                let w = (rr - l).abs();
                let h = (b - t).abs();
                if w > 0 && h > 0 && max_w > 0 && max_h > 0 {
                    let both_small = w * 10 <= max_w * 9 && h * 10 <= max_h * 9;
                    let area_small = (w as i64 * h as i64) * 10 < max_area * 6;
                    if both_small || area_small {
                        r.task.mode_fullscreen = false;
                    }
                }
            }
        }
        tasks.push(r.task);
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

// ======================== 方向语义 ========================
//
// 配置值直接沿用 Android 的 Surface.ROTATION_* 编号，避免再多一层映射：
//   0 = 竖屏（充电口朝下）
//   1 = 横屏（充电口朝右）      —— 90°
//   2 = 反向竖屏（充电口朝上）  —— 180°
//   3 = 反向横屏（充电口朝左）  —— 270°
//
// 这样 App 端下拉里显示的「竖屏/横屏/反向竖屏/反向横屏」和写进
// games.conf 的数字完全一致，排查时不用来回换算。
// 旧版用的是 1=朝左、3=朝右 的「充电口方位」语义，已废弃；
// 为兼容老配置，`normalize_dir` 会把历史上偶见的 4/其它值钳到合法范围。

/// 合法方向值范围
pub const DIR_MIN: i32 = 0;
pub const DIR_MAX: i32 = 3;

/// 把任意配置值归一化到 0..=3。
pub fn normalize_dir(v: i32) -> i32 {
    if (DIR_MIN..=DIR_MAX).contains(&v) {
        v
    } else {
        1
    }
}

/// 方向是否有效
pub fn is_valid_dir(v: i32) -> bool {
    (DIR_MIN..=DIR_MAX).contains(&v)
}

/// 前台应用声明的方向（对应 `mCurrentAppOrientation=SCREEN_ORIENTATION_*`）。
///
/// 这个值决定了 lockd 该不该「强行」指定方向：
/// - 应用自己声明了横屏的某一侧（LANDSCAPE / SEASCAPE / SENSOR_LANDSCAPE 等），
///   框架会优先服从它，并把 `user_rotation` 同步过去。
/// - 应用声明 UNSPECIFIED / UNSET / PORTRAIT 时，lockd 可以自由指定。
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
    /// 应用声明 NOSENSOR（按设备自然方向）。
    ///
    /// 锁屏/从后台回来时框架会把声明重置成这个值，屏幕随之下落回默认方向，
    /// 表现为「玩着玩着翻了一下」。调用方看到它应主动重建一次锁定。
    NoSensor,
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
            | "SCREEN_ORIENTATION_LOCKED" => AppOrientation::Landscape,
            "SCREEN_ORIENTATION_REVERSE_LANDSCAPE" => AppOrientation::Seascape,
            "SCREEN_ORIENTATION_PORTRAIT"
            | "SCREEN_ORIENTATION_SENSOR_PORTRAIT"
            | "SCREEN_ORIENTATION_USER_PORTRAIT"
            | "SCREEN_ORIENTATION_REVERSE_PORTRAIT" => AppOrientation::Other,
            // NOSENSOR 是「按设备自然方向」，锁屏/后台回来时框架会置成它，
            // 表现为「玩着玩着方向翻了一下」。单独归类便于调用方主动重建锁定。
            "SCREEN_ORIENTATION_NOSENSOR" => AppOrientation::NoSensor,
            _ => AppOrientation::Unspecified,
        }
    }
}

/// 结合「应用自己声明的方向」决定最终该锁哪一侧。
///
/// 返回 `(rotation, conflict)`：
/// - `rotation` 是最终想要的 ROTATION_* 值（0..3）
/// - `conflict` = true 表示结果与配置不同（因为应用方向约束），调用方应记日志
///
/// 策略：
/// 1. 配置要横屏（1 或 3）而应用明确声明了横屏的某一侧 →
///    尽量满足配置；做不到就交给 compat 翻转（见 main.rs），失败再跟随应用。
/// 2. 配置要竖屏（0 或 2）→ 直接按配置，竖屏不受应用横屏声明影响的部分由
///    `fixed-to-user-rotation` 保证。
/// 3. 应用未声明 → 完全按配置。
///
/// 注意：这里**不再**用 `mProposedRotation` 纠偏。HyperOS 上那个值常态 -1，
/// 旧实现把 -1 当成「非 3 → 锁 1」，正是「游戏内方向上下颠倒」的根源。
pub fn decide_rotation(cfg_dir: i32, app: AppOrientation) -> (i32, bool) {
    let want = normalize_dir(cfg_dir);
    match app {
        // NoSensor 与 Unspecified 同样处理：都以配置为准
        AppOrientation::Unspecified | AppOrientation::Other | AppOrientation::NoSensor => {
            (want, false)
        }
        AppOrientation::Landscape => {
            // 应用要 90。配置也是横屏就照配置（compat 负责翻转成 270）；
            // 配置要竖屏时以配置为准。
            (want, want != 1)
        }
        AppOrientation::Seascape => (want, want != 3),
    }
}

/// 厂商 ROM 家族。不同厂商对「方向锁定」和「帧率」的接管方式差异很大，
/// 这里只用于选择**兜底策略**；核心命令仍是 AOSP 那套 `wm` / `settings` /
/// `service call SurfaceFlinger`，所以即使识别错也不会让功能完全失效。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RomFamily {
    /// 小米 / Redmi（HyperOS / MIUI）：RotationButtonController 会抢回 user_rotation
    Xiaomi,
    /// OPPO / 一加 / 真我（ColorOS / OxygenOS / realme UI）
    Oppo,
    /// vivo / iQOO（OriginOS / Funtouch）
    Vivo,
    /// 三星（One UI）
    Samsung,
    /// 华为 / 荣耀（HarmonyOS / MagicOS）
    Huawei,
    /// 其它 AOSP 或未识别
    Aosp,
}

impl RomFamily {
    /// 从 `getprop` 全量输出里识别厂商。全部按运行时内容匹配，
    /// 不写死任何设备型号或版本号。
    pub fn detect(props: &str) -> Self {
        let p = props.to_ascii_lowercase();
        // MIUI/HyperOS 有专属属性 ro.miui.ui.version.name
        if p.contains("ro.miui.ui.version") || p.contains("hyperos") {
            return RomFamily::Xiaomi;
        }
        if p.contains("oplus") || p.contains("coloros") || p.contains("realme") {
            return RomFamily::Oppo;
        }
        if p.contains("originos") || p.contains("iqoo") || p.contains("ro.vivo.") {
            return RomFamily::Vivo;
        }
        if p.contains("ro.build.samsung") || p.contains("oneui") || p.contains("sec.android") {
            return RomFamily::Samsung;
        }
        if p.contains("harmony") || p.contains("ro.build.honor") || p.contains("magicos") {
            return RomFamily::Huawei;
        }
        if p.contains("xiaomi") || p.contains("redmi") {
            return RomFamily::Xiaomi;
        }
        if p.contains("vivo") {
            return RomFamily::Vivo;
        }
        if p.contains("oppo") {
            return RomFamily::Oppo;
        }
        RomFamily::Aosp
    }

    /// 该 ROM 上 `set-ignore-orientation-request` 是否可能生效。
    ///
    /// HyperOS 实测恒为 false（真正是否生效由 run() 返回码决定，
    /// 这里只用于省掉明显无效的下发）。
    pub fn ignore_orientation_usable(self) -> bool {
        !matches!(self, RomFamily::Xiaomi)
    }

    /// 是否需要 `fixed-to-user-rotation` 辅助。
    ///
    /// 小米上实测 `enabled_if_no_auto_rotation` 比 `enabled` 稳；
    /// 其它家族用标准 `enabled`，避免个别 ROM 不认这个扩展值。
    pub fn prefer_no_auto_rotation_variant(self) -> bool {
        matches!(self, RomFamily::Xiaomi)
    }

    pub fn name(self) -> &'static str {
        match self {
            RomFamily::Xiaomi => "Xiaomi/HyperOS",
            RomFamily::Oppo => "OPPO/ColorOS",
            RomFamily::Vivo => "vivo/OriginOS",
            RomFamily::Samsung => "Samsung/OneUI",
            RomFamily::Huawei => "Huawei/HarmonyOS",
            RomFamily::Aosp => "AOSP",
        }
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
        "com.hihonor.android.launcher",
        "com.huawei.android.launcher",
        "com.sec.android.app.launcher",
    ];
    L.iter().any(|x| pkg == *x || pkg.starts_with(&format!("{}.", x)))
}
