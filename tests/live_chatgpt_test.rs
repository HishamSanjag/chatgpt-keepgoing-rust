//! Live integration check against the running ChatGPT Windows desktop app.
//! Run with: `cargo test --test live_chatgpt_test -- --ignored --nocapture`

use gpt_keepgoing::{planner, ratelimit, reader};

#[test]
#[ignore]
fn inspect_live_chatgpt_window() {
    let _com = reader::ComGuard::init();
    let snap = reader::read_live();
    let state = planner::classify(&snap);
    let balance = ratelimit::read_limits();

    println!("=== LIVE CHATGPT SNAPSHOT ===");
    println!("ok            : {}", snap.ok);
    println!("error         : {}", snap.error);
    println!("read_ms       : {} ms", snap.read_ms);
    println!("pid / hwnd    : {} / {}", snap.pid, snap.hwnd);
    println!("thread        : {:?}", snap.thread);
    println!("project       : {:?}", snap.project);
    println!("model         : {:?}", snap.model);
    println!("state         : {}", state);
    println!("quota_msgs    : {:?}", snap.quota_msgs);
    println!("reset_clock   : {:?}", snap.reset_clock);
    println!("reset_at      : {:?}", snap.reset_at);
    println!("composer      : present={}, empty={}", snap.composer_present, snap.composer_empty);
    println!("send button   : present={}, enabled={}", snap.send_present, snap.send_enabled);
    println!("sidebar groups: {}", snap.sidebar_groups.len());
    for g in &snap.sidebar_groups {
        println!(
            "  - [{}] {} ({} chats): {:?}",
            if g.is_project { "Project" } else { "Section" },
            g.project,
            g.conversations.len(),
            &g.conversations[..g.conversations.len().min(5)]
        );
    }
    println!("local balance : ok={}, source={:?}", balance.ok, balance.source);
    if let Some(ref f) = balance.five_hour {
        println!("  5-hour      : remaining={:?}%, resets_at={:?}", f.remaining_percent, f.resets_at);
    }
    if let Some(ref w) = balance.weekly {
        println!("  weekly      : remaining={:?}%, resets_at={:?}", w.remaining_percent, w.resets_at);
    }

    assert!(snap.ok, "Expected live ChatGPT window to be readable");
    assert!(!snap.thread.is_empty(), "Expected active thread title");
    assert!(
        !snap.sidebar_groups.is_empty(),
        "Expected sidebar conversations to be discovered"
    );
}
