//! 用真实 dumpsys 夹具验证任务栈解析与方向决策。
//! 运行：cargo test --release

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
    // 跟随真实持握：proposed=0(竖) 时锁 1
    assert_eq!(parse::dir_to_rotation(3, Some(0)), 1);
    // proposed=3(seascape) 时锁 3
    assert_eq!(parse::dir_to_rotation(3, Some(3)), 3);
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
