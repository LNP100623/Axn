//! 用真实 dumpsys 夹具验证任务栈解析与方向决策。
//! 运行：cargo test --release
//!
//! 2026-12-12 随 parse.rs 修订：`dir_to_rotation` 不再采信 -1 的
//! mProposedRotation（HyperOS 常态 -1），用例同步更新。

#[path = "../src/parse.rs"]
mod parse;

use std::fs;

fn dump(name: &str) -> String {
    fs::read_to_string(format!("tests/{}", name)).expect("夹具不存在")
}

#[test]
fn 解析真实任务栈() {
    let tasks = parse::parse_tasks(&dump("tasks_dump.txt"));
    assert!(!tasks.is_empty(), "应解析出任务");

    // 必须包含前台应用
    let pkg = &parse::top_fullscreen(&tasks).expect("应有全屏任务").pkg;
    println!("top fullscreen = {}", pkg);
    assert_eq!(pkg, "com.aharou.agent");

    // 桌面任务必须能被识别（I= 形式，没有 A=）
    let home = tasks.iter().find(|t| t.pkg == "com.miui.home");
    assert!(home.is_some(), "小米桌面 I=com.miui.home/.launcher.Launcher 应被解析出来");
    assert!(!home.unwrap().visible, "桌面此例不可见");
}

#[test]
fn 不可见任务不当前台() {
    let tasks = parse::parse_tasks(&dump("tasks_dump.txt"));
    for t in &tasks {
        if t.pkg == "com.nanocloud" {
            assert!(!t.visible, "nanocloud visible=false 不应被当作前台");
        }
    }
}

#[test]
fn 小窗任务不算全屏() {
    let tasks = parse::parse_tasks(&dump("tasks_dump.txt"));
    let multi = tasks.iter().find(|t| !t.mode_fullscreen);
    if let Some(m) = multi {
        assert!(!parse::is_top_fullscreen(&tasks, m), "multi-window 任务不能算全屏锚点");
    }
}

#[test]
fn 桌面包名识别() {
    assert!(parse::is_launcher("com.miui.home"));
    assert!(parse::is_launcher("com.miui.home.launcher"));
    assert!(!parse::is_launcher("com.tencent.tmgp.cod"));
    assert!(!parse::is_launcher("com.miui.homedemo"));
}

#[test]
fn 方向映射语义() {
    // 配置 1 = 充电口朝左 → ROTATION_270
    assert_eq!(parse::dir_to_rotation(1, None), 3);
    // 配置 3 = 充电口朝右 → ROTATION_90
    assert_eq!(parse::dir_to_rotation(3, None), 1);
    // 真持握是 SEASCAPE(270) 时锁 3
    assert_eq!(parse::dir_to_rotation(3, Some(3)), 3);
    // 真持握是 LANDSCAPE(90) 时锁 1
    assert_eq!(parse::dir_to_rotation(1, Some(1)), 1);
    // 竖屏方向(0/2) 不作为横屏依据，回落到配置
    assert_eq!(parse::dir_to_rotation(3, Some(0)), 1);
    assert_eq!(parse::dir_to_rotation(1, Some(2)), 3);
}

#[test]
fn 无效持握不采信() {
    // HyperOS 实测 mProposedRotation 常态 -1，绝不能当成「非 3 → 锁 1」
    // 否则配置锁 270 的用户会被强行锁成 90，表现为上下颠倒
    assert_eq!(parse::dir_to_rotation(1, Some(-1)), 3, "-1 不可采信，应走配置值 3");
    assert_eq!(parse::dir_to_rotation(3, Some(-1)), 1, "-1 不可采信，应走配置值 1");
    assert_eq!(parse::dir_to_rotation(1, Some(9)), 3, "越界值不可采信");
}

#[test]
fn device_orient_映射() {
    // 小米 device_orient(27)：0 竖、1 横、2 倒竖、3 反横，4 及以上未知
    assert_eq!(parse::device_orient_to_rotation(0), Some(0));
    assert_eq!(parse::device_orient_to_rotation(1), Some(1));
    assert_eq!(parse::device_orient_to_rotation(2), Some(2));
    assert_eq!(parse::device_orient_to_rotation(3), Some(3));
    assert_eq!(parse::device_orient_to_rotation(4), None);
    assert_eq!(parse::device_orient_to_rotation(255), None);
}

#[test]
fn 退到后台的任务不当前台() {
    // 游戏按 Home 后：visible=true 但 visibleRequested=false
    let dump = "\
Display #0 (activities from top to bottom):
  * Task{1 #1 type=standard A=1:com.game U=0 visible=true visibleRequested=false mode=fullscreen translucent=false sz=1}
  * Task{2 #2 type=home I=com.miui.home/.launcher U=0 visible=false visibleRequested=false mode=fullscreen translucent=true sz=1}
Task display areas in top down Z order
";
    let tasks = parse::parse_tasks(dump);
    assert!(
        parse::top_fullscreen(&tasks).is_none(),
        "visibleRequested=false 的游戏不该被当作前台"
    );
}

#[test]
fn 正常前台任务应被选中() {
    let dump = "\
Display #0 (activities from top to bottom):
  * Task{1 #1 type=standard A=1:com.game U=0 visible=true visibleRequested=true mode=fullscreen translucent=false sz=1}
Task display areas in top down Z order
";
    let tasks = parse::parse_tasks(dump);
    assert_eq!(parse::top_fullscreen(&tasks).unwrap().pkg, "com.game");
}

#[test]
fn 缺mode字段按全屏处理() {
    // HyperOS 部分 Task 行不打印 mode=，不能因此被判成非全屏
    let dump = "\
Display #0 (activities from top to bottom):
  * Task{1 #1 type=standard A=1:com.game U=0 visible=true visibleRequested=true translucent=false sz=1}
Task display areas in top down Z order
";
    let tasks = parse::parse_tasks(dump);
    let top = parse::top_fullscreen(&tasks);
    assert!(top.is_some(), "缺 mode= 应默认为全屏");
    assert_eq!(top.unwrap().pkg, "com.game");
}

#[test]
fn 被浮层遮挡的游戏不算离开() {
    // 下拉状态栏/来悬浮通知时：游戏 visible=true 但 visibleRequested=false，仍在栈首
    let dump = "\
Display #0 (activities from top to bottom):
  * Task{1 #1 type=standard A=1:com.game U=0 visible=true visibleRequested=false mode=fullscreen translucent=false sz=1}
  * Task{2 #2 type=home I=com.miui.home/.launcher U=0 visible=false visibleRequested=false mode=fullscreen translucent=true sz=1}
Task display areas in top down Z order
";
    let tasks = parse::parse_tasks(dump);
    assert!(parse::top_fullscreen(&tasks).is_none(), "不该当作正常前台");
    let obs = parse::obscured_fullscreen(&tasks);
    assert!(obs.is_some(), "应识别为被遮挡");
    assert_eq!(obs.unwrap().pkg, "com.game");
}

#[test]
fn 真退后台时不算遮挡() {
    // 游戏退到后台（visible=false），桌面也不可见 —— 不该被当成遮挡保持锁定
    let dump = "\
Display #0 (activities from top to bottom):
  * Task{1 #1 type=standard A=1:com.game U=0 visible=false visibleRequested=false mode=fullscreen translucent=false sz=1}
Task display areas in top down Z order
";
    let tasks = parse::parse_tasks(dump);
    assert!(parse::top_fullscreen(&tasks).is_none());
    assert!(parse::obscured_fullscreen(&tasks).is_none(), "visible=false 不是遮挡");
}
