use chrono::{Duration, Local, TimeZone, Timelike};
use gpt_keepgoing::{
    actor::ActResult,
    config::Config,
    constants as C,
    engine::EngineCore,
    i18n,
    logbook::LogBook,
    planner,
    ratelimit::{self, QuotaBalance},
    reader::{self, Snap, UiNode},
    sidebar, updater,
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

fn make_snap() -> Snap {
    Snap {
        ok: true,
        composer_empty: true,
        ..Default::default()
    }
}

fn node(depth: usize, kind: &str, name: &str) -> UiNode {
    UiNode {
        depth,
        kind: kind.to_string(),
        name: name.to_string(),
        enabled: true,
        ..Default::default()
    }
}

// ---------- Planner & Classification Tests ----------

#[test]
fn priority_running_beats_quota_and_permission() {
    let mut s = make_snap();
    s.stop_present = true;
    s.quota_msgs = vec!["You’re out of usage until 12:51 PM".to_string()];
    s.approval = vec!["Always allow".to_string()];
    assert_eq!(planner::classify(&s), C::ST_RUNNING);
}

#[test]
fn priority_permission_beats_quota() {
    let mut s = make_snap();
    s.approval = vec!["Allow once".to_string()];
    s.quota_msgs = vec!["You’re out of usage until 12:51 PM".to_string()];
    assert_eq!(planner::classify(&s), C::ST_NEEDS_PERMISSION);
}

#[test]
fn quota_when_only_banner_present() {
    let mut s = make_snap();
    s.quota_msgs = vec!["You’re out of usage until 12:51 PM".to_string()];
    assert_eq!(planner::classify(&s), C::ST_QUOTA);
}

#[test]
fn idle_and_app_missing() {
    assert_eq!(planner::classify(&make_snap()), C::ST_IDLE);
    assert_eq!(planner::classify(&Snap::default()), C::ST_APP_MISSING);
}

#[test]
fn quota_text_matches_chatgpt_26_1215_english_and_chinese() {
    assert!(planner::is_quota_text("You’re out of usage until 12:51 PM", false));
    assert!(planner::is_quota_text(
        "Upgrade or add credits for more now, or start a new instant chat until usage resets.",
        false
    ));
    assert!(planner::is_quota_text(
        "你已达到使用上限。升级套餐或充值额度以继续，或稍后再试。",
        false
    ));
    assert!(!planner::is_quota_text("You’re out of usage until 12:51 PM", true));
    assert!(!planner::is_quota_text("额度", false));
}

#[test]
fn waiting_label_rejects_message_body_and_offscreen() {
    let body = "认证成功后确认：当前仓库不能直接连接。请选择接下来的范围。";
    assert!(!planner::is_waiting_label(body, false));
    assert!(planner::is_waiting_label("正在等待你的回答", false));
    assert!(planner::is_waiting_label("Waiting for your reply", false));
    assert!(!planner::is_waiting_label("Waiting for your reply", true));
}

// ---------- Reset Time Parsing Tests ----------

#[test]
fn parse_reset_time_12h_ampm_chatgpt_26_1215() {
    let now = Local.with_ymd_and_hms(2026, 12, 20, 10, 20, 0).unwrap();
    let (dt, clock) = reader::parse_reset_time("You’re out of usage until 12:51 PM", now);
    let dt = dt.expect("expected 12:51 PM to parse");
    assert_eq!(dt.hour(), 12);
    assert_eq!(dt.minute(), 51);
    assert_eq!(clock, "12:51");
}

#[test]
fn parse_reset_time_12h_midnight_and_morning() {
    let now = Local.with_ymd_and_hms(2026, 12, 20, 8, 0, 0).unwrap();
    let (dt, _) = reader::parse_reset_time("You’re out of usage until 9:05 AM", now);
    let dt = dt.unwrap();
    assert_eq!(dt.hour(), 9);
    assert_eq!(dt.minute(), 5);
}

#[test]
fn parse_reset_time_cjk_and_iso_and_24h() {
    let now = Local.with_ymd_and_hms(2026, 10, 26, 19, 0, 0).unwrap();
    let (dt1, _) = reader::parse_reset_time("额度已用完，于 2026年10月27日 00:45 重置", now);
    assert_eq!(dt1.unwrap().hour(), 0);
    assert_eq!(dt1.unwrap().minute(), 45);

    let (dt2, _) = reader::parse_reset_time("Resets at 2026-10-27 00:45", now);
    assert_eq!(dt2.unwrap().minute(), 45);

    let (dt3, clock3) = reader::parse_reset_time("于 19:37 重置", now);
    assert_eq!(dt3.unwrap().hour(), 19);
    assert_eq!(dt3.unwrap().minute(), 37);
    assert_eq!(clock3, "19:37");
}

// ---------- Snapshot & Depth 35+ Parsing Tests ----------

#[test]
fn parse_snapshot_reads_depth_35_quota_banner_and_composer() {
    let now = Local.with_ymd_and_hms(2026, 12, 20, 10, 20, 0).unwrap();
    let mut composer = node(35, "EditControl", "Work with ChatGPT");
    composer.cls = "ProseMirror".to_string();
    composer.value = "Work with ChatGPT".to_string();

    let mut send_btn = node(35, "ButtonControl", "Send");
    send_btn.enabled = false;

    let nodes = vec![
        node(8, "DocumentControl", "Build Feature Alpha"),
        node(15, "GroupControl", ""),
        node(27, "ListControl", "Chats in ProjectAlpha"),
        node(28, "ListItemControl", "Build Feature Alpha"),
        node(29, "ButtonControl", "Build Feature Alpha"),
        node(23, "GroupControl", "Conversation"),
        node(30, "TextControl", "User discussing usage limit in chat body"),
        node(24, "GroupControl", ""), // exits Conversation
        node(33, "StatusBarControl", ""),
        node(34, "TextControl", "You’re out of usage until 12:51 PM"),
        node(
            35,
            "TextControl",
            "Upgrade or add credits for more now, or start a new instant chat until usage resets.",
        ),
        composer,
        send_btn,
    ];

    let snap = reader::parse_snapshot(&nodes, 26916, 133844, false, now);
    assert!(snap.ok);
    assert_eq!(snap.thread, "Build Feature Alpha");
    assert_eq!(snap.project, "ProjectAlpha");
    assert_eq!(planner::classify(&snap), C::ST_QUOTA);
    assert_eq!(snap.reset_clock, "12:51");
    assert!(snap.reset_at.is_some());
    assert!(snap.composer_present);
    assert!(snap.composer_empty);
    assert!(snap.send_present);
    assert!(!snap.send_enabled);
    // Transcript body message should NOT be in quota_msgs
    assert!(!snap.quota_msgs.iter().any(|m| m.contains("chat body")));
}

#[test]
fn parse_sidebar_chatgpt_26_1215_projects_pinned_recents() {
    let mut sidebar_root = node(15, "GroupControl", "");
    sidebar_root.aid = "app-shell-sidebar".to_string();

    let nodes = vec![
        sidebar_root,
        node(17, "GroupControl", "Chat history"),
        // Pinned section
        node(21, "TextControl", "Pinned"),
        node(23, "ListControl", ""),
        node(24, "ListItemControl", "Pinned chatPinned Task"),
        node(25, "ButtonControl", "Pinned Task"),
        node(27, "ButtonControl", "Unpin chat"),
        // Pinned project inside Pinned list
        node(24, "ListItemControl", "ProjectBetaRedesign"),
        node(27, "ButtonControl", "ProjectBeta"),
        node(28, "ButtonControl", "Project actions for ProjectBeta"),
        node(27, "ListControl", "Chats in ProjectBeta"),
        node(28, "ListItemControl", "Redesign portfolio and project cards"),
        node(30, "ButtonControl", "Redesign portfolio and project cards"),
        // Projects section
        node(21, "TextControl", "Projects"),
        node(23, "ListControl", ""),
        node(24, "ListItemControl", "ProjectAlphaBuild Feature Alpha"),
        node(27, "ListControl", "Chats in ProjectAlpha"),
        node(28, "ListItemControl", "Build Feature Alpha"),
        node(29, "ButtonControl", "Build Feature Alpha"),
        // Recents section
        node(21, "TextControl", "Recents"),
        node(23, "ListControl", ""),
        node(24, "ListItemControl", "Recent Chat One"),
        node(25, "ButtonControl", "Recent Chat One"),
        node(24, "ListItemControl", "UnreadRecent Chat Two"),
        node(26, "ButtonControl", "Recent Chat Two"),
    ];

    let groups = sidebar::parse_sidebar_nodes(&nodes);
    assert!(groups.iter().any(|g| g.project == "ProjectAlpha"
        && g.is_project
        && g.conversations == vec!["Build Feature Alpha"]));
    assert!(groups.iter().any(|g| g.project == "ProjectBeta"
        && g.is_project
        && g.conversations == vec!["Redesign portfolio and project cards"]));
    assert!(groups.iter().any(|g| g.project == "Pinned"
        && !g.is_project
        && g.conversations == vec!["Pinned Task"]));
    assert!(groups.iter().any(|g| g.project == "Recents"
        && !g.is_project
        && g.conversations == vec!["Recent Chat One", "Recent Chat Two"]));
}

// ---------- Goal & Scheduler Engine Tests ----------

#[test]
fn goal_mode_and_choose_act_both_languages() {
    let mut s = make_snap();
    s.goal_status = "Goal stalled".to_string();
    s.goal_actions = vec!["Resume goal".to_string()];
    assert_eq!(planner::goal_mode(&s, C::ST_QUOTA), C::GM_BLOCKED_BY_QUOTA);
    assert_eq!(planner::goal_mode(&s, C::ST_IDLE), C::GM_BLOCKED);
    assert_eq!(planner::choose_act(&s), "resume_goal");

    s.goal_status = "已达成目标".to_string();
    assert_eq!(planner::goal_mode(&s, C::ST_IDLE), C::GM_COMPLETED);
    assert_eq!(planner::choose_act(&s), "none");
}

#[test]
fn engine_blocked_goal_requires_three_polls_unless_reset_pending() {
    let tmp = std::env::temp_dir().join("gpt_kg_test_engine_1");
    let _ = std::fs::remove_dir_all(&tmp);
    let log = Arc::new(LogBook::in_dir(tmp.join("logs"), 7));
    let mut cfg = Config::default();
    cfg.auto_resume = true;
    cfg.locked_project = "ProjectAlpha".to_string();
    cfg.locked_thread = "Build Feature Alpha".to_string();

    let act_calls = Arc::new(AtomicUsize::new(0));
    let act_calls_clone = Arc::clone(&act_calls);

    let mut engine = EngineCore::with_hooks(
        cfg,
        tmp.clone(),
        log,
        Arc::new(|_| {}),
        None,
        Box::new(|| {
            let mut s = make_snap();
            s.project = "ProjectAlpha".to_string();
            s.thread = "Build Feature Alpha".to_string();
            s.goal_status = "Goal stalled".to_string();
            s
        }),
        Box::new(QuotaBalance::default),
        Box::new(move |_, _, _, _| {
            act_calls_clone.fetch_add(1, Ordering::Relaxed);
            ActResult {
                ok: true,
                action: "resume_goal".to_string(),
                detail: "stub".to_string(),
            }
        }),
        Box::new(|_, _| Ok(())),
    );

    engine.cycle();
    assert!(engine.enabled);
    engine.cycle();
    assert!(engine.enabled);
    engine.cycle();
    assert!(!engine.enabled);
    assert_eq!(engine.goal_end.as_ref().unwrap().mode, C::GM_BLOCKED);
    assert_eq!(act_calls.load(Ordering::Relaxed), 0);
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn engine_attempts_once_at_reset_even_if_blocked() {
    let tmp = std::env::temp_dir().join("gpt_kg_test_engine_2");
    let _ = std::fs::remove_dir_all(&tmp);
    let log = Arc::new(LogBook::in_dir(tmp.join("logs"), 7));
    let mut cfg = Config::default();
    cfg.auto_resume = true;
    cfg.locked_project = "ProjectAlpha".to_string();
    cfg.locked_thread = "Build Feature Alpha".to_string();

    let act_calls = Arc::new(AtomicUsize::new(0));
    let act_calls_clone = Arc::clone(&act_calls);

    let mut engine = EngineCore::with_hooks(
        cfg,
        tmp.clone(),
        log,
        Arc::new(|_| {}),
        None,
        Box::new(|| {
            let mut s = make_snap();
            s.project = "ProjectAlpha".to_string();
            s.thread = "Build Feature Alpha".to_string();
            s.goal_status = "Goal stalled".to_string();
            s
        }),
        Box::new(QuotaBalance::default),
        Box::new(move |_, _, _, _| {
            act_calls_clone.fetch_add(1, Ordering::Relaxed);
            ActResult {
                ok: false,
                action: "resume_goal".to_string(),
                detail: "stub fail".to_string(),
            }
        }),
        Box::new(|_, _| Ok(())),
    );

    engine.last_reset = Some(Local::now() - Duration::minutes(5));
    engine.cycle();
    assert_eq!(act_calls.load(Ordering::Relaxed), 1);
    assert!(engine.reset_attempted);
    assert!(engine.enabled);
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn i18n_covers_all_seven_languages() {
    let langs = i18n::languages();
    assert_eq!(langs.len(), 7);
    for l in langs {
        assert!(!l.native_name.is_empty());
        assert!(!l.continue_text.is_empty());
        assert_eq!(i18n::normalize(l.code), l.code);
    }
    assert_eq!(i18n::normalize("zh_CN"), "zh-CN");
    assert_eq!(i18n::normalize("unknown-lang"), "en");
}

#[test]
fn ratelimit_parses_record() {
    let payload = serde_json::json!({
        "plan_type": "plus",
        "primary": { "used_percent": 75.0, "window_minutes": 300, "resets_at": 1797760260 },
        "secondary": { "used_percent": 20.0, "window_minutes": 10080, "resets_at": 1798365060 }
    });
    let bal = ratelimit::parse_record(&payload, Some("2026-12-20T10:00:00+03:00".into())).unwrap();
    assert!(bal.ok);
    assert_eq!(bal.five_hour.unwrap().remaining_percent, Some(25.0));
    assert_eq!(bal.weekly.unwrap().remaining_percent, Some(80.0));
}

// ---------- Multi-Conversation & Paused Detection Tests ----------

#[test]
fn config_migrates_legacy_locked_thread_and_manages_watched() {
    let tmp = std::env::temp_dir().join("gpt_kg_test_cfg_migrate");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let legacy = serde_json::json!({
        "locked_project": "ProjectAlpha",
        "locked_thread": "Chat A",
        "auto_resume": false
    });
    std::fs::write(tmp.join("config.json"), legacy.to_string()).unwrap();

    let mut cfg = Config::load_from(&tmp);
    assert_eq!(cfg.watched_conversations.len(), 1);
    assert_eq!(cfg.watched_conversations[0].project, "ProjectAlpha");
    assert_eq!(cfg.watched_conversations[0].thread, "Chat A");
    assert!(cfg.watched_conversations[0].enabled);

    assert!(cfg.add_watched("Other", "Chat B"));
    assert_eq!(cfg.watched_conversations.len(), 2);
    assert!(cfg.set_watched_enabled("Chat A", false));
    assert_eq!(cfg.locked_thread, "Chat B");
    assert!(cfg.remove_watched("Chat A"));
    assert_eq!(cfg.watched_conversations.len(), 1);
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn parse_snapshot_detects_paused_button_unless_running() {
    let now = Local.with_ymd_and_hms(2026, 12, 20, 11, 0, 0).unwrap();
    let paused_nodes = vec![
        node(8, "DocumentControl", "Task One"),
        node(29, "ButtonControl", "Paused"),
    ];
    let snap = reader::parse_snapshot(&paused_nodes, 1, 1, false, now);
    assert!(snap.paused_present);
    assert!(!snap.stop_present);

    let running_nodes = vec![
        node(8, "DocumentControl", "Task One"),
        node(29, "ButtonControl", "Paused"),
        node(30, "ButtonControl", "Stop"),
    ];
    let snap2 = reader::parse_snapshot(&running_nodes, 1, 1, false, now);
    assert!(snap2.stop_present);
    assert!(!snap2.paused_present);
}

#[test]
fn engine_multi_conversation_round_robin_continues_other_after_completed() {
    use std::sync::Mutex;

    let tmp = std::env::temp_dir().join("gpt_kg_test_multi_rr");
    let _ = std::fs::remove_dir_all(&tmp);
    let log = Arc::new(LogBook::in_dir(tmp.join("logs"), 7));
    let mut cfg = Config::default();
    cfg.auto_resume = true;
    cfg.add_watched("P1", "Chat Alpha");
    cfg.add_watched("P2", "Chat Beta");

    let active_thread = Arc::new(Mutex::new("Chat Alpha".to_string()));
    let switched_to = Arc::new(Mutex::new(Vec::<String>::new()));
    let acted_on = Arc::new(Mutex::new(Vec::<String>::new()));

    let read_active = Arc::clone(&active_thread);
    let switch_active = Arc::clone(&active_thread);
    let switch_log = Arc::clone(&switched_to);
    let act_log = Arc::clone(&acted_on);

    let mut engine = EngineCore::with_hooks(
        cfg,
        tmp.clone(),
        log,
        Arc::new(|_| {}),
        None,
        Box::new(move || {
            let cur = read_active.lock().unwrap().clone();
            let mut s = make_snap();
            s.thread = cur.clone();
            if cur == "Chat Alpha" {
                s.project = "P1".to_string();
                s.goal_status = "Goal completed".to_string();
            } else {
                s.project = "P2".to_string();
                s.paused_present = true;
            }
            s
        }),
        Box::new(QuotaBalance::default),
        Box::new(move |c, _, _, _| {
            act_log.lock().unwrap().push(c.locked_thread.clone());
            ActResult {
                ok: true,
                action: "send_continue".to_string(),
                detail: "stub".to_string(),
            }
        }),
        Box::new(move |target, _| {
            switch_log.lock().unwrap().push(target.to_string());
            *switch_active.lock().unwrap() = target.to_string();
            Ok(())
        }),
    );

    engine.cycle();

    // Chat Alpha completed and disabled itself, while global auto_resume stays ON for Chat Beta
    assert!(engine.enabled);
    assert!(
        !engine
            .cfg
            .watched_conversations
            .iter()
            .find(|w| w.thread == "Chat Alpha")
            .unwrap()
            .enabled
    );
    assert_eq!(engine.trackers.get("Chat Alpha").unwrap().status, "completed");

    // Round-robin switched to Chat Beta and continued it because it was paused
    assert_eq!(*switched_to.lock().unwrap(), vec!["Chat Beta"]);
    assert_eq!(*acted_on.lock().unwrap(), vec!["Chat Beta"]);
    assert_eq!(engine.trackers.get("Chat Beta").unwrap().status, "paused");

    let _ = std::fs::remove_dir_all(&tmp);
}

// ---------- Updater Tests ----------

#[test]
fn updater_compare_versions_handles_semver_and_prefixes() {
    use std::cmp::Ordering;
    assert_eq!(updater::compare_versions("1.0.0", "1.0.1"), Ordering::Less);
    assert_eq!(updater::compare_versions("v1.0.0", "1.0.0"), Ordering::Equal);
    assert_eq!(updater::compare_versions("1.2.0", "1.10.0"), Ordering::Less);
    assert_eq!(updater::compare_versions("2.0.0", "1.9.9"), Ordering::Greater);
    assert_eq!(updater::compare_versions("1.0.0-beta.1", "1.0.0"), Ordering::Less);
}

#[test]
fn updater_sha256_matches_fips_test_vector() {
    // SHA-256("abc") per FIPS 180-4
    assert_eq!(
        updater::sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        updater::sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn updater_parses_static_manifest_and_github_release_json() {
    let manifest = r#"{
        "version": "1.2.0",
        "download_url": "https://example.com/gpt-keepgoing-v1.2.0.exe",
        "sha256": "ABCDEF0123456789",
        "release_url": "https://example.com/release/1.2.0",
        "notes": "Bug fixes"
    }"#;
    let res = updater::parse_update_json(manifest, "1.0.0").unwrap();
    assert!(res.update_available);
    assert_eq!(res.source_kind, "manifest");
    assert_eq!(res.latest_version, "1.2.0");
    assert_eq!(res.sha256, "abcdef0123456789");
    assert_eq!(res.download_url, "https://example.com/gpt-keepgoing-v1.2.0.exe");

    let gh = r#"{
        "tag_name": "v1.0.0",
        "html_url": "https://github.com/HishamSanjag/chatgpt-keepgoing-rust/releases/tag/v1.0.0",
        "body": "Initial release",
        "assets": [
            {
                "name": "gpt-keepgoing-v1.0.0-windows-x64.exe",
                "browser_download_url": "https://github.com/HishamSanjag/chatgpt-keepgoing-rust/releases/download/v1.0.0/gpt-keepgoing-v1.0.0-windows-x64.exe",
                "digest": "sha256:deadbeef"
            }
        ]
    }"#;
    let res2 = updater::parse_update_json(gh, "1.0.0").unwrap();
    assert!(!res2.update_available);
    assert_eq!(res2.source_kind, "github_release");
    assert_eq!(res2.sha256, "deadbeef");
    assert!(res2.download_url.ends_with(".exe"));
}

#[test]
fn updater_build_apply_script_includes_backup_swap_rollback_and_relaunch() {
    use std::path::Path;
    let script = updater::build_apply_script(
        4242,
        Path::new(r"C:\Users\demo\AppData\Local\AutoResume\updates\gpt-keepgoing-v0.2.0.exe"),
        Path::new(r"C:\Apps\gpt-keepgoing.exe"),
    );
    assert!(script.contains("set \"PID=4242\""));
    assert!(script.contains("tasklist /FI \"PID eq %PID%\""));
    assert!(script.contains("copy /y \"%TARGET%\" \"%BACKUP%\""));
    assert!(script.contains("copy /y \"%STAGED%\" \"%TARGET%\""));
    assert!(script.contains(":rollback"));
    assert!(script.contains("start \"\" \"%TARGET%\""));
    assert!(script.contains("del /f /q \"%~f0\""));
}

#[test]
fn updater_validate_staged_path_blocks_traversal_and_non_exe() {
    let tmp = std::env::temp_dir().join("gpt_kg_test_upd_validate");
    let _ = std::fs::remove_dir_all(&tmp);
    let allowed = tmp.join("updates");
    let outside = tmp.join("outside");
    std::fs::create_dir_all(&allowed).unwrap();
    std::fs::create_dir_all(&outside).unwrap();

    let good_exe = allowed.join("gpt-keepgoing-v0.2.0.exe");
    std::fs::write(&good_exe, b"MZ").unwrap();
    assert!(updater::validate_staged_update_path_in(&good_exe, &allowed).is_ok());

    let bad_ext = allowed.join("not-an-exe.cmd");
    std::fs::write(&bad_ext, b"echo hi").unwrap();
    assert!(updater::validate_staged_update_path_in(&bad_ext, &allowed).is_err());

    let outside_exe = outside.join("evil.exe");
    std::fs::write(&outside_exe, b"MZ").unwrap();
    assert!(updater::validate_staged_update_path_in(&outside_exe, &allowed).is_err());

    let traversal = allowed.join("..").join("outside").join("evil.exe");
    assert!(updater::validate_staged_update_path_in(&traversal, &allowed).is_err());

    let _ = std::fs::remove_dir_all(&tmp);
}
