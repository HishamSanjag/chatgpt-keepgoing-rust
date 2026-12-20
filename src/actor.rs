//! UI Automation actions: thread switching, refresh ladder (L1/L2), goal resume,
//! clipboard paste, and sending continuation prompts.

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::thread;
use std::time::{Duration, Instant};

use crate::config::Config;
use crate::constants as C;
use crate::discovery;
use crate::log_fields;
use crate::logbook::LogBook;
use crate::planner;
use crate::reader::{self, DEPTH_CAP, MAX_NODES, Snap};
use crate::sidebar::ConversationGroup;

const MAX_WAIT_THREAD_SECS: u64 = 10;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActResult {
    pub ok: bool,
    pub action: String,
    pub detail: String,
}

pub fn list_conversations() -> Vec<ConversationGroup> {
    let _com = reader::ComGuard::init();
    reader::read_live().sidebar_groups
}

#[cfg(windows)]
mod win_act {
    use super::*;
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{
        GLOBAL_ALLOC_FLAGS, GlobalAlloc, GlobalLock, GlobalUnlock,
    };
    use windows::Win32::UI::Accessibility::{
        IUIAutomationElement, IUIAutomationInvokePattern, IUIAutomationTreeWalker,
        IUIAutomationValuePattern, UIA_ButtonControlTypeId, UIA_EditControlTypeId,
        UIA_InvokePatternId, UIA_ValuePatternId,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        KEYEVENTF_KEYUP, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, VK_CONTROL, VK_DELETE,
        VK_RETURN, keybd_event, mouse_event,
    };
    use windows::Win32::UI::WindowsAndMessaging::SetCursorPos;

    const CF_UNICODETEXT: u32 = 13;

    fn root_and_walker() -> Option<(IUIAutomationElement, IUIAutomationTreeWalker)> {
        let hwnd_raw = discovery::find_hwnd();
        if hwnd_raw == 0 {
            return None;
        }
        let auto = reader::create_automation().ok()?;
        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        let root = unsafe { auto.ElementFromHandle(hwnd) }.ok()?;
        let walker = unsafe { auto.ControlViewWalker() }.ok()?;
        Some((root, walker))
    }

    fn find_button_matching<F>(
        walker: &IUIAutomationTreeWalker,
        root: &IUIAutomationElement,
        pred: &F,
    ) -> Option<IUIAutomationElement>
    where
        F: Fn(&str) -> bool,
    {
        let mut stack: Vec<(IUIAutomationElement, usize)> = vec![(root.clone(), 0)];
        let mut visited = 0usize;
        while let Some((el, depth)) = stack.pop() {
            if depth > DEPTH_CAP || visited >= MAX_NODES {
                continue;
            }
            visited += 1;
            if let Ok(ct) = unsafe { el.CurrentControlType() } {
                if ct == UIA_ButtonControlTypeId {
                    if let Ok(name) = unsafe { el.CurrentName() } {
                        if pred(name.to_string().trim()) {
                            return Some(el);
                        }
                    }
                    continue;
                }
            }
            let mut children = Vec::new();
            let mut ch = unsafe { walker.GetFirstChildElement(&el) }.ok();
            while let Some(c) = ch {
                children.push(c.clone());
                ch = unsafe { walker.GetNextSiblingElement(&c) }.ok();
            }
            for c in children.into_iter().rev() {
                stack.push((c, depth + 1));
            }
        }
        None
    }

    fn find_composer(
        walker: &IUIAutomationTreeWalker,
        root: &IUIAutomationElement,
    ) -> Option<IUIAutomationElement> {
        let mut stack: Vec<(IUIAutomationElement, usize)> = vec![(root.clone(), 0)];
        let mut visited = 0usize;
        while let Some((el, depth)) = stack.pop() {
            if depth > DEPTH_CAP || visited >= MAX_NODES {
                continue;
            }
            visited += 1;
            if let Ok(ct) = unsafe { el.CurrentControlType() } {
                if ct == UIA_EditControlTypeId {
                    if let Ok(cls) = unsafe { el.CurrentClassName() } {
                        if cls.to_string().contains(C::COMPOSER_CLASS_MARK) {
                            return Some(el);
                        }
                    }
                }
            }
            let mut children = Vec::new();
            let mut ch = unsafe { walker.GetFirstChildElement(&el) }.ok();
            while let Some(c) = ch {
                children.push(c.clone());
                ch = unsafe { walker.GetNextSiblingElement(&c) }.ok();
            }
            for c in children.into_iter().rev() {
                stack.push((c, depth + 1));
            }
        }
        None
    }

    fn click_element_point(el: &IUIAutomationElement) -> bool {
        let mut pt = POINT::default();
        unsafe {
            if let Ok(got) = el.GetClickablePoint(&mut pt) {
                if got.as_bool() {
                    let _ = SetCursorPos(pt.x, pt.y);
                    thread::sleep(Duration::from_millis(40));
                    mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
                    mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
                    return true;
                }
            }
        }
        false
    }

    fn invoke_element(el: &IUIAutomationElement) -> Option<&'static str> {
        if let Ok(en) = unsafe { el.CurrentIsEnabled() } {
            if !en.as_bool() {
                return None;
            }
        }
        if let Ok(pat) = unsafe { el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) } {
            if unsafe { pat.Invoke() }.is_ok() {
                return Some("invoke");
            }
        }
        if click_element_point(el) {
            return Some("mouse");
        }
        None
    }

    fn click_any_button(labels: &[&str]) -> bool {
        let Some((root, walker)) = root_and_walker() else {
            return false;
        };
        let Some(btn) = find_button_matching(&walker, &root, &|n| labels.contains(&n)) else {
            return false;
        };
        invoke_element(&btn).is_some()
    }

    fn send_key(vk: u8) {
        unsafe {
            keybd_event(vk, 0, Default::default(), 0);
            thread::sleep(Duration::from_millis(25));
            keybd_event(vk, 0, KEYEVENTF_KEYUP, 0);
        }
    }

    fn send_ctrl_key(vk: u8) {
        unsafe {
            keybd_event(VK_CONTROL.0 as u8, 0, Default::default(), 0);
            thread::sleep(Duration::from_millis(25));
            keybd_event(vk, 0, Default::default(), 0);
            thread::sleep(Duration::from_millis(25));
            keybd_event(vk, 0, KEYEVENTF_KEYUP, 0);
            thread::sleep(Duration::from_millis(25));
            keybd_event(VK_CONTROL.0 as u8, 0, KEYEVENTF_KEYUP, 0);
        }
    }

    fn get_clipboard_text() -> Option<String> {
        unsafe {
            if OpenClipboard(HWND::default()).is_err() {
                return None;
            }
            let result = (|| {
                let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
                let ptr = GlobalLock(windows::Win32::Foundation::HGLOBAL(handle.0)) as *const u16;
                if ptr.is_null() {
                    return None;
                }
                let mut len = 0usize;
                while *ptr.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let s = String::from_utf16_lossy(slice);
                let _ = GlobalUnlock(windows::Win32::Foundation::HGLOBAL(handle.0));
                Some(s)
            })();
            let _ = CloseClipboard();
            result
        }
    }

    fn set_clipboard_text(text: &str) -> bool {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = wide.len() * 2;
        unsafe {
            if OpenClipboard(HWND::default()).is_err() {
                return false;
            }
            let _ = EmptyClipboard();
            let ok = (|| {
                let hmem = GlobalAlloc(GLOBAL_ALLOC_FLAGS(0x0002), bytes).ok()?;
                let ptr = GlobalLock(hmem) as *mut u16;
                if ptr.is_null() {
                    return None;
                }
                std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
                let _ = GlobalUnlock(hmem);
                SetClipboardData(
                    CF_UNICODETEXT,
                    windows::Win32::Foundation::HANDLE(hmem.0),
                )
                .ok()?;
                Some(())
            })()
            .is_some();
            let _ = CloseClipboard();
            ok
        }
    }

    pub fn switch_to_thread(title: &str, timeout_secs: u64) -> Result<(), String> {
        let Some((root, walker)) = root_and_walker() else {
            return Err("ChatGPT client not running".to_string());
        };
        let Some(btn) = find_button_matching(&walker, &root, &|n| n == title) else {
            return Err(format!("Conversation not found in sidebar: {title}"));
        };
        if invoke_element(&btn).is_none() {
            return Err(format!("Could not click sidebar conversation: {title}"));
        }
        let deadline = Instant::now() + Duration::from_secs(timeout_secs);
        while Instant::now() < deadline {
            thread::sleep(Duration::from_millis(400));
            let snap = reader::read_live();
            if snap.thread == title {
                return Ok(());
            }
        }
        Err("Timed out waiting for conversation switch".to_string())
    }

    fn invoke_resume_goal() -> Option<&'static str> {
        let (root, walker) = root_and_walker()?;
        for &label in C::GOAL_RESUME_LABELS {
            if let Some(btn) = find_button_matching(&walker, &root, &|n| n == label) {
                if let Some(how) = invoke_element(&btn) {
                    return Some(how);
                }
            }
        }
        // Fuzzy fallback for localized resume buttons
        if let Some(btn) = find_button_matching(&walker, &root, &|n| {
            let lower = n.to_lowercase();
            n.chars().count() <= 24
                && ((lower.contains("resume") && lower.contains("goal"))
                    || (n.contains("恢复") && n.contains("目标")))
        }) {
            return invoke_element(&btn);
        }
        None
    }

    fn set_composer_text(text: &str) -> Result<(), String> {
        let Some((root, walker)) = root_and_walker() else {
            return Err("ChatGPT client not running".to_string());
        };
        let Some(composer) = find_composer(&walker, &root) else {
            return Err("Composer input not found".to_string());
        };
        let _ = unsafe { composer.SetFocus() };
        let _ = click_element_point(&composer);
        thread::sleep(Duration::from_millis(150));

        send_ctrl_key(b'A');
        thread::sleep(Duration::from_millis(50));
        send_key(VK_DELETE.0 as u8);
        thread::sleep(Duration::from_millis(50));

        if !text.is_empty() {
            let old = get_clipboard_text();
            if !set_clipboard_text(text) {
                return Err("Failed to write clipboard".to_string());
            }
            thread::sleep(Duration::from_millis(60));
            send_ctrl_key(b'V');
            thread::sleep(Duration::from_millis(220));
            if let Some(prev) = old {
                let _ = set_clipboard_text(&prev);
            }
        }
        Ok(())
    }

    fn read_composer_text() -> Option<String> {
        let (root, walker) = root_and_walker()?;
        let composer = find_composer(&walker, &root)?;
        let vp = unsafe { composer.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) }.ok()?;
        let val = unsafe { vp.CurrentValue() }.ok()?;
        Some(val.to_string().trim_end_matches('\n').to_string())
    }

    fn send_message() -> Result<String, String> {
        if let Some((root, walker)) = root_and_walker() {
            if let Some(btn) =
                find_button_matching(&walker, &root, &|n| C::SEND_LABELS.contains(&n))
            {
                if let Some(how) = invoke_element(&btn) {
                    return Ok(format!("Clicked Send ({how})"));
                }
            }
        }
        send_key(VK_RETURN.0 as u8);
        thread::sleep(Duration::from_millis(200));
        Ok("Sent via Enter key".to_string())
    }

    pub fn refresh_ladder(cfg: &Config, log: &LogBook, target_thread: &str) -> (bool, &'static str, Snap) {
        if target_thread.is_empty() {
            return (false, "L0", reader::read_live());
        }
        let mut snap = reader::read_live();
        if !planner::is_stale(&snap, Local::now(), cfg) {
            return (true, "L0", snap);
        }

        // L1: switch to New chat and back
        log.write(
            "warn",
            "refresh_start",
            log_fields!("level_detail" => "L1", "thread" => snap.thread.clone()),
        );
        if click_any_button(C::NEW_CHAT_LABELS) {
            thread::sleep(Duration::from_millis(1500));
            match switch_to_thread(target_thread, MAX_WAIT_THREAD_SECS) {
                Ok(()) => {
                    snap = reader::read_live();
                    if !planner::is_stale(&snap, Local::now(), cfg) {
                        log.write("info", "refresh_ok", log_fields!("level_detail" => "L1"));
                        return (true, "L1", snap);
                    }
                }
                Err(err) => {
                    log.write("warn", "refresh_l1_fail", log_fields!("detail" => err));
                }
            }
        }

        // L2: Ctrl+R reload
        log.write("warn", "refresh_start", log_fields!("level_detail" => "L2"));
        let hwnd = discovery::find_hwnd();
        let _ = discovery::force_foreground(hwnd);
        send_ctrl_key(b'R');
        thread::sleep(Duration::from_secs(6));
        let _ = switch_to_thread(target_thread, 15);
        snap = reader::read_live();
        if !planner::is_stale(&snap, Local::now(), cfg) {
            log.write("info", "refresh_ok", log_fields!("level_detail" => "L2"));
            return (true, "L2", snap);
        }
        log.write(
            "error",
            "refresh_fail",
            log_fields!("detail" => "L1/L2 did not clear stale banner"),
        );
        (false, "L1/L2", snap)
    }

    pub fn run_act(
        cfg: &Config,
        log: &LogBook,
        expect_reset_at: Option<DateTime<Local>>,
        force: bool,
    ) -> ActResult {
        let hwnd = discovery::find_hwnd();
        if hwnd == 0 {
            return ActResult {
                ok: false,
                action: "none".to_string(),
                detail: "ChatGPT client not running".to_string(),
            };
        }

        if !discovery::force_foreground(hwnd) {
            log.write("warn", "focus_fail", log_fields!());
        }

        // 1. Ensure locked target conversation is open
        let mut snap = reader::read_live();
        if !cfg.locked_thread.is_empty() && snap.thread != cfg.locked_thread {
            log.write(
                "info",
                "switch_back",
                log_fields!("want" => cfg.locked_thread.clone(), "now_at" => snap.thread.clone()),
            );
            if let Err(err) = switch_to_thread(&cfg.locked_thread, MAX_WAIT_THREAD_SECS) {
                return ActResult {
                    ok: false,
                    action: "switch".to_string(),
                    detail: err,
                };
            }
            snap = reader::read_live();
        }

        // 2. Force refresh if banner is stale
        let now = Local::now();
        let passed = expect_reset_at.map(|r| now >= r).unwrap_or(false);
        if planner::is_stale(&snap, now, cfg) || (passed && !snap.quota_msgs.is_empty()) {
            let target = if !cfg.locked_thread.is_empty() {
                cfg.locked_thread.as_str()
            } else {
                snap.thread.as_str()
            };
            let (_, _, refreshed) = refresh_ladder(cfg, log, target);
            snap = refreshed;
        }

        // 3. Gate checks
        if !force
            && !planner::should_attempt(&snap, now, expect_reset_at, cfg.stale_grace_seconds)
        {
            return ActResult {
                ok: false,
                action: "none".to_string(),
                detail: "Quota still exhausted".to_string(),
            };
        }
        if force && !snap.quota_msgs.is_empty() {
            log.write(
                "warn",
                "act_forced",
                log_fields!("detail" => "Manual trigger bypassed quota gate"),
            );
        }
        if !snap.quota_msgs.is_empty() {
            log.write(
                "warn",
                "act_stale_banner",
                log_fields!(
                    "detail" => "Banner still shows exhausted after reset time, attempting anyway",
                    "reset_at" => expect_reset_at.map(|d| d.to_rfc3339()).unwrap_or_default()
                ),
            );
        }
        if !snap.composer_empty {
            return ActResult {
                ok: false,
                action: "none".to_string(),
                detail: "Composer contains an unsent draft; skipping".to_string(),
            };
        }

        let action = planner::choose_act(&snap);
        if action == "none" {
            return ActResult {
                ok: false,
                action: "none".to_string(),
                detail: format!("Goal status does not require action: {}", snap.goal_status),
            };
        }

        if action == "resume_goal" {
            let Some(how) = invoke_resume_goal() else {
                log.write(
                    "error",
                    "goal_resume_fail",
                    log_fields!("detail" => "Could not find clickable Resume goal button"),
                );
                return ActResult {
                    ok: false,
                    action: action.to_string(),
                    detail: "Resume goal button not found".to_string(),
                };
            };
            log.write("info", "goal_resume_clicked", log_fields!("detail" => how));
            thread::sleep(Duration::from_millis(1500));
            if click_any_button(C::GOAL_RESUME_CONFIRM_LABELS) {
                log.write("info", "goal_resume_confirmed", log_fields!());
                thread::sleep(Duration::from_millis(800));
            }
            return ActResult {
                ok: true,
                action: action.to_string(),
                detail: format!("Clicked Resume goal ({how})"),
            };
        }

        // No goal: paste localized continuation message and send
        let text = if cfg.continue_text.trim().is_empty() {
            "Continue"
        } else {
            cfg.continue_text.as_str()
        };
        if let Err(err) = set_composer_text(text) {
            return ActResult {
                ok: false,
                action: action.to_string(),
                detail: err,
            };
        }
        if let Some(got) = read_composer_text() {
            if got.trim() != text.trim() {
                return ActResult {
                    ok: false,
                    action: action.to_string(),
                    detail: "Composer write verification failed".to_string(),
                };
            }
        }
        match send_message() {
            Ok(how) => ActResult {
                ok: true,
                action: action.to_string(),
                detail: how,
            },
            Err(err) => ActResult {
                ok: false,
                action: action.to_string(),
                detail: err,
            },
        }
    }
}

#[cfg(windows)]
pub use win_act::{refresh_ladder, run_act, switch_to_thread};

#[cfg(not(windows))]
pub fn run_act(
    _cfg: &Config,
    _log: &LogBook,
    _expect_reset_at: Option<DateTime<Local>>,
    _force: bool,
) -> ActResult {
    ActResult {
        ok: false,
        action: "none".to_string(),
        detail: "Windows only".to_string(),
    }
}
