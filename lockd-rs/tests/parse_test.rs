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
fn 四方向按配置生效() {
    // 应用未声明方向时完全按配置：0 竖屏 / 1 横屏 / 2 反向竖屏 / 3 反向横屏
    for dir in 0..=3 {
        assert_eq!(
            parse::decide_rotation(dir, parse::AppOrientation::Unspecified),
            (dir, false),
            "配置 {} 应原样生效",
            dir
        );
    }
}

#[test]
fn 越界方向会钳到横屏() {
    // 与 Kotlin 侧 GameConfig.isValid 保持一致
    assert_eq!(parse::normalize_dir(-1), 1);
    assert_eq!(parse::normalize_dir(4), 1);
    assert!(parse::is_valid_dir(0));
    assert!(parse::is_valid_dir(3));
    assert!(!parse::is_valid_dir(4));
}

#[test]
fn 应用横屏声明不压过配置() {
    // 应用自己要 90 或 270，配置仍是最终依据；冲突时置 conflict 供调用方记日志
    assert_eq!(
        parse::decide_rotation(1, parse::AppOrientation::Landscape),
        (1, false),
        "配置横屏与应用声明一致，不算冲突"
    );
    assert_eq!(
        parse::decide_rotation(3, parse::AppOrientation::Landscape),
        (3, true),
        "配置 3 会让 compat 翻转，标记为冲突"
    );
    assert_eq!(
        parse::decide_rotation(0, parse::AppOrientation::Landscape),
        (0, true),
        "配置竖屏优先于应用横屏声明"
    );
    assert_eq!(
        parse::decide_rotation(3, parse::AppOrientation::Seascape),
        (3, false)
    );
    assert_eq!(
        parse::decide_rotation(1, parse::AppOrientation::Seascape),
        (1, true)
    );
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


#[test]
fn 小窗任务即使头部标全屏也不算全屏() {
    let dump = "\
Display #0 (activities from top to bottom):
  * Task{1 #11 type=standard A=10111:com.game U=0 visible=true visibleRequested=true mode=fullscreen translucent=false sz=1}
    mLastNonFullscreenBounds=Rect(289, 719 - 868, 1875)
    * Hist  #0: ActivityRecord{aaa u0 com.game/.Main t11}
      mLastReportedActivityWindowInfo=ActivityWindowInfo{isEmbedded=false, taskBounds=Rect(120, 420 - 820, 980)}
      CurrentConfiguration={1.0 winConfig={ mBounds=Rect(120, 420 - 820, 980) mMaxBounds=Rect(0, 0 - 1156, 2510) mWindowingMode=fullscreen }}
  * Task{2 #1 type=home I=com.miui.home/.launcher U=0 visible=true visibleRequested=true mode=fullscreen translucent=true sz=1}
    mLastReportedActivityWindowInfo=ActivityWindowInfo{isEmbedded=false, taskBounds=Rect(0, 0 - 1156, 2510)}
    CurrentConfiguration={1.0 winConfig={ mBounds=Rect(0, 0 - 1156, 2510) mMaxBounds=Rect(0, 0 - 1156, 2510) mWindowingMode=fullscreen }}
Task display areas in top down Z order
";
    let tasks = parse::parse_tasks(dump);
    let game = tasks.iter().find(|t| t.pkg == "com.game").unwrap();
    assert!(!game.mode_fullscreen, "小窗 bounds 应判为非全屏");
    assert_eq!(parse::top_fullscreen(&tasks).unwrap().pkg, "com.miui.home");
    assert!(parse::obscured_fullscreen(&tasks).is_none());
}

#[test]
fn 配置里的freeform模式不算全屏() {
    let dump = "\
Display #0 (activities from top to bottom):
  * Task{1 #11 type=standard A=10111:com.game U=0 visible=true visibleRequested=true mode=fullscreen translucent=false sz=1}
    * Hist  #0: ActivityRecord{aaa u0 com.game/.Main t11}
      CurrentConfiguration={1.0 winConfig={ mBounds=Rect(0, 0 - 1156, 2510) mWindowingMode=freeform }}
Task display areas in top down Z order
";
    let tasks = parse::parse_tasks(dump);
    assert!(!tasks[0].mode_fullscreen);
    assert!(parse::top_fullscreen(&tasks).is_none());
}
