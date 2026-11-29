//! 任务栈解析与方向决策 —— 纯逻辑，无副作用，便于单测。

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
pub fn parse_tasks(dump: &str) -> Vec<Task> {
    let mut tasks = Vec::new();
    let mut in_target = false;
    for line in dump.lines() {
        if line.contains("Display #0 (activities from top to bottom)") {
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
        let mut fullscreen = false;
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
/// 给了真实持握方向（mProposedRotation）时按持握决定，避免上下颠倒。
pub fn dir_to_rotation(dir: i32, proposed: Option<i32>) -> i32 {
    match proposed {
        // proposed 3 = SEASCAPE(270)，1 = LANDSCAPE(90)
        Some(p) if p == 3 => 3,
        Some(_) => 1,
        None => {
            if dir == 1 {
                3
            } else {
                1
            }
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
    ];
    L.iter().any(|x| pkg == *x || pkg.starts_with(&format!("{}.", x)))
}
