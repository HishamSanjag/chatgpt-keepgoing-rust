//! Windows UI Automation tree reader and pure snapshot parser.
//!
//! Improvements over the reference implementation for ChatGPT 26.1215+:
//! - Depth cap raised from 34 -> 64 and node cap from 4000 -> 8000 (depth 35 hosts
//!   the quota banner subtext, ProseMirror composer, and Send button).
//! - Parses English & Chinese quota banners including `You’re out of usage until 12:51 PM`.
//! - Supports 12-hour AM/PM, 24-hour, ISO, CJK, and English month/day timestamps.
//! - Ignores chat transcript body (`GroupControl name="Conversation"`) when scanning
//!   for quota banners to eliminate false positives when discussing usage limits in chat.
//! - Infers the current thread's project from sidebar `Chats in <project>` groups.

use chrono::{DateTime, Duration, Local, NaiveDate, Timelike};
use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::time::Instant;

use crate::constants as C;
use crate::discovery;
use crate::planner;
use crate::sidebar::{self, ConversationGroup};

pub const MAX_NODES: usize = 8000;
pub const DEPTH_CAP: usize = 64;

#[derive(Debug, Clone, Default)]
pub struct UiNode {
    pub kind: String,
    pub name: String,
    pub cls: String,
    pub aid: String,
    pub enabled: bool,
    pub depth: usize,
    pub value: String,
    pub offscreen: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Snap {
    pub ok: bool,
    pub error: String,
    pub pid: u32,
    pub hwnd: isize,
    pub foreground: bool,
    pub project: String,
    pub thread: String,
    pub model: String,
    pub permission: String,
    pub context_pct: i32,
    pub stop_present: bool,
    pub paused_present: bool,
    pub approval: Vec<String>,
    pub waiting_text: String,
    pub quota_msgs: Vec<String>,
    pub reset_clock: String,
    pub reset_at: Option<DateTime<Local>>,
    pub goal_status: String,
    pub goal_objective: String,
    pub goal_actions: Vec<String>,
    pub composer_present: bool,
    pub composer_empty: bool,
    pub send_present: bool,
    pub send_enabled: bool,
    pub sidebar_groups: Vec<ConversationGroup>,
    pub read_ms: u64,
}

static RESET_CJK_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?:(\d{4})年)?\s*(\d{1,2})月(\d{1,2})日\s*(\d{1,2}):(\d{2})").unwrap());
static RESET_ISO_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(\d{4})-(\d{2})-(\d{2})[ T](\d{1,2}):(\d{2})").unwrap());
static RESET_EN_DATE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Sept|Oct|Nov|Dec)[a-z]*\s+(\d{1,2})(?:,?\s*(\d{4}))?(?:\s*(?:,|at)\s*|\s+)(\d{1,2}):(\d{2})\s*(AM|PM)?\b").unwrap()
});
static RESET_AMPM_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\b(\d{1,2}):(\d{2})\s*(AM|PM)\b").unwrap());
static RESET_24H_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\b(\d{1,2}):(\d{2})\b").unwrap());

static PROJECT_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(?:项目：|Project:\s*)(.+)$").unwrap());
static CONTEXT_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^(?:上下文用量：|Context usage:\s*)(\d+)%$").unwrap());
static GOAL_ELAPSED_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(\d+d \d+h \d+m \d+s)$").unwrap());

fn month_from_abbr(abbr: &str) -> Option<u32> {
    match abbr.to_lowercase().as_str() {
        "jan" => Some(1),
        "feb" => Some(2),
        "mar" => Some(3),
        "apr" => Some(4),
        "may" => Some(5),
        "jun" => Some(6),
        "jul" => Some(7),
        "aug" => Some(8),
        "sep" | "sept" => Some(9),
        "oct" => Some(10),
        "nov" => Some(11),
        "dec" => Some(12),
        _ => None,
    }
}

fn to_24h(hour: u32, ampm: Option<&str>) -> Option<u32> {
    match ampm.map(|s| s.to_ascii_uppercase()).as_deref() {
        Some("AM") => {
            if hour == 0 || hour > 12 {
                return None;
            }
            Some(if hour == 12 { 0 } else { hour })
        }
        Some("PM") => {
            if hour == 0 || hour > 12 {
                return None;
            }
            Some(if hour == 12 { 12 } else { hour + 12 })
        }
        _ => {
            if hour < 24 {
                Some(hour)
            } else {
                None
            }
        }
    }
}

fn build_local_dt(
    now: DateTime<Local>,
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
) -> Option<DateTime<Local>> {
    let date = NaiveDate::from_ymd_opt(year, month, day)?;
    let naive = date.and_hms_opt(hour, minute, 0)?;
    naive.and_local_timezone(now.timezone()).single()
}

/// Parse a quota reset timestamp from a UI banner string.
/// Returns `(Some(reset_datetime), display_clock)` when a valid reset time is found.
pub fn parse_reset_time(text: &str, now: DateTime<Local>) -> (Option<DateTime<Local>>, String) {
    if text.trim().is_empty() {
        return (None, String::new());
    }
    let lowered = text.to_lowercase();
    if !C::RESET_HINT_WORDS.iter().any(|w| lowered.contains(w)) {
        return (None, String::new());
    }

    // 1. CJK date + time (e.g., 2026年10月27日 00:45 or 10月27日 0:45)
    if let Some(caps) = RESET_CJK_RE.captures(text) {
        let has_year = caps.get(1).is_some();
        let year = caps
            .get(1)
            .and_then(|m| m.as_str().parse::<i32>().ok())
            .unwrap_or_else(|| now.format("%Y").to_string().parse().unwrap_or(2026));
        let month = caps[2].parse::<u32>().ok().unwrap_or(0);
        let day = caps[3].parse::<u32>().ok().unwrap_or(0);
        let hour = caps[4].parse::<u32>().ok().unwrap_or(99);
        let minute = caps[5].parse::<u32>().ok().unwrap_or(99);
        if let Some(mut target) = build_local_dt(now, year, month, day, hour, minute) {
            if !has_year && target < now - Duration::hours(1) {
                if let Some(next_yr) = build_local_dt(now, year + 1, month, day, hour, minute) {
                    target = next_yr;
                }
            }
            return (Some(target), caps[0].trim().to_string());
        }
        return (None, String::new());
    }

    // 2. ISO date + time (e.g., 2026-10-27 00:45)
    if let Some(caps) = RESET_ISO_RE.captures(text) {
        let year = caps[1].parse::<i32>().ok().unwrap_or(0);
        let month = caps[2].parse::<u32>().ok().unwrap_or(0);
        let day = caps[3].parse::<u32>().ok().unwrap_or(0);
        let hour = caps[4].parse::<u32>().ok().unwrap_or(99);
        let minute = caps[5].parse::<u32>().ok().unwrap_or(99);
        if let Some(target) = build_local_dt(now, year, month, day, hour, minute) {
            return (Some(target), caps[0].trim().to_string());
        }
        return (None, String::new());
    }

    // 3. English month + day + time (e.g., Dec 20, 12:51 PM)
    if let Some(caps) = RESET_EN_DATE_RE.captures(text) {
        let Some(month) = month_from_abbr(&caps[1]) else {
            return (None, String::new());
        };
        let day = caps[2].parse::<u32>().ok().unwrap_or(0);
        let has_year = caps.get(3).is_some();
        let year = caps
            .get(3)
            .and_then(|m| m.as_str().parse::<i32>().ok())
            .unwrap_or_else(|| now.format("%Y").to_string().parse().unwrap_or(2026));
        let raw_hour = caps[4].parse::<u32>().ok().unwrap_or(99);
        let minute = caps[5].parse::<u32>().ok().unwrap_or(99);
        let ampm = caps.get(6).map(|m| m.as_str());
        if let Some(hour) = to_24h(raw_hour, ampm) {
            if let Some(mut target) = build_local_dt(now, year, month, day, hour, minute) {
                if !has_year && target < now - Duration::hours(1) {
                    if let Some(next_yr) = build_local_dt(now, year + 1, month, day, hour, minute) {
                        target = next_yr;
                    }
                }
                return (Some(target), caps[0].trim().to_string());
            }
        }
        return (None, String::new());
    }

    // 4. 12-hour AM/PM clock (e.g., 12:51 PM)
    if let Some(caps) = RESET_AMPM_RE.captures(text) {
        let raw_hour = caps[1].parse::<u32>().ok().unwrap_or(99);
        let minute = caps[2].parse::<u32>().ok().unwrap_or(99);
        let ampm = &caps[3];
        if let Some(hour) = to_24h(raw_hour, Some(ampm)) {
            if minute < 60 {
                if let Some(mut target) = now
                    .with_hour(hour)
                    .and_then(|d| d.with_minute(minute))
                    .and_then(|d| d.with_second(0))
                    .and_then(|d| d.with_nanosecond(0))
                {
                    while target <= now {
                        target += Duration::minutes(C::DEFAULT_WINDOW_MINUTES);
                    }
                    return (Some(target), target.format("%H:%M").to_string());
                }
            }
        }
        return (None, String::new());
    }

    // 5. 24-hour clock (e.g., 19:37)
    if let Some(caps) = RESET_24H_RE.captures(text) {
        let hour = caps[1].parse::<u32>().ok().unwrap_or(99);
        let minute = caps[2].parse::<u32>().ok().unwrap_or(99);
        if hour < 24 && minute < 60 {
            if let Some(mut target) = now
                .with_hour(hour)
                .and_then(|d| d.with_minute(minute))
                .and_then(|d| d.with_second(0))
                .and_then(|d| d.with_nanosecond(0))
            {
                while target <= now {
                    target += Duration::minutes(C::DEFAULT_WINDOW_MINUTES);
                }
                return (Some(target), target.format("%H:%M").to_string());
            }
        }
    }

    (None, String::new())
}

/// Pure snapshot parser operating on collected `UiNode`s.
pub fn parse_snapshot(
    items: &[UiNode],
    pid: u32,
    hwnd: isize,
    foreground: bool,
    now: DateTime<Local>,
) -> Snap {
    let mut snap = Snap {
        ok: true,
        pid,
        hwnd,
        foreground,
        context_pct: -1,
        composer_empty: true,
        ..Default::default()
    };

    // Track when we are inside the scrollable chat transcript (`GroupControl name="Conversation"`)
    // vs inside a `StatusBarControl` (ChatGPT 26.1215+ nests the footer StatusBarControl inside
    // Conversation, so StatusBarControl always overrides transcript exclusion).
    let mut conversation_depth: Option<usize> = None;
    let mut status_bar_depth: Option<usize> = None;

    for (idx, it) in items.iter().enumerate() {
        if let Some(cd) = conversation_depth {
            if it.depth <= cd {
                conversation_depth = None;
            }
        }
        if let Some(sd) = status_bar_depth {
            if it.depth <= sd {
                status_bar_depth = None;
            }
        }
        if it.kind == "GroupControl" && it.name == "Conversation" && conversation_depth.is_none() {
            conversation_depth = Some(it.depth);
        }
        if it.kind == "StatusBarControl" && status_bar_depth.is_none() {
            status_bar_depth = Some(it.depth);
        }
        let in_transcript = conversation_depth.is_some() && status_bar_depth.is_none();

        let name = it.name.trim();

        if it.kind == "EditControl" && it.cls.contains(C::COMPOSER_CLASS_MARK) {
            snap.composer_present = true;
            let val = it.value.trim_end_matches('\n').trim();
            snap.composer_empty = val.is_empty() || val == name;
        }

        if name.is_empty() {
            continue;
        }

        if it.kind == "DocumentControl" && snap.thread.is_empty() {
            if (it.cls.is_empty() || it.aid == "RootWebArea") && name.len() < 200 {
                snap.thread = name.to_string();
            }
        }

        if it.kind == "ImageControl" {
            if let Some(caps) = PROJECT_RE.captures(name) {
                snap.project = caps[1].trim().to_string();
            }
        }

        if let Some(caps) = CONTEXT_RE.captures(name) {
            if let Ok(pct) = caps[1].parse::<i32>() {
                snap.context_pct = pct;
            }
        }

        if it.kind == "ButtonControl" && name == "更改权限" {
            for nxt in items.iter().skip(idx + 1).take(6) {
                if nxt.kind == "TextControl" && !nxt.name.trim().is_empty() {
                    snap.permission = nxt.name.trim().to_string();
                    break;
                }
            }
        }

        if it.kind == "ButtonControl" && name == "Select ChatGPT model" {
            for nxt in items.iter().skip(idx + 1).take(4) {
                if nxt.kind == "TextControl" && !nxt.name.trim().is_empty() {
                    snap.model = nxt.name.trim().to_string();
                    break;
                }
            }
        }

        if it.kind == "ButtonControl" && C::STOP_LABELS.contains(&name) {
            snap.stop_present = true;
            snap.paused_present = false;
        }

        if it.kind == "ButtonControl"
            && C::PAUSED_LABELS.contains(&name)
            && !it.offscreen
            && !snap.stop_present
        {
            snap.paused_present = true;
        }

        if it.kind == "ButtonControl" && C::APPROVAL_LABELS.contains(&name) && !it.offscreen {
            if !snap.approval.iter().any(|a| a == name) {
                snap.approval.push(name.to_string());
            }
        }

        if it.kind == "TextControl" && planner::is_waiting_label(name, it.offscreen) {
            snap.waiting_text = name.to_string();
        }

        // Quota banner: only outside the chat transcript body, and must be visible
        if !in_transcript && planner::is_quota_text(name, it.offscreen) {
            if !snap.quota_msgs.iter().any(|m| m == name) {
                snap.quota_msgs.push(name.to_string());
            }
        }

        if C::is_any_goal_label(name) {
            snap.goal_status = name.to_string();
        }

        if it.kind == "ButtonControl"
            && (C::GOAL_RESUME_LABELS.contains(&name)
                || C::GOAL_PAUSE_LABELS.contains(&name)
                || C::GOAL_CLEAR_LABELS.contains(&name)
                || C::GOAL_EDIT_LABELS.contains(&name))
        {
            if !snap.goal_actions.iter().any(|a| a == name) {
                snap.goal_actions.push(name.to_string());
            }
        }

        if it.kind == "ButtonControl"
            && (name.starts_with("目标") || name.starts_with("Goal"))
            && snap.goal_objective.is_empty()
        {
            let mut rest = name.to_string();
            for lbl in C::GOAL_STALLED_LABELS
                .iter()
                .chain(C::GOAL_ACTIVE_LABELS)
                .chain(C::GOAL_PAUSED_LABELS)
                .chain(C::GOAL_DONE_LABELS)
                .chain(C::GOAL_LIMITED_LABELS)
            {
                if let Some(stripped) = rest.strip_prefix(lbl) {
                    rest = stripped.trim().to_string();
                    break;
                }
            }
            rest = GOAL_ELAPSED_RE.replace(&rest, "").trim().to_string();
            if !rest.is_empty() && !C::is_any_goal_label(&rest) {
                snap.goal_objective = rest.chars().take(200).collect();
            }
        }

        if it.kind == "ButtonControl" && C::SEND_LABELS.contains(&name) {
            snap.send_present = true;
            snap.send_enabled = it.enabled && !it.cls.contains("opacity-50");
        }
    }

    // Parse reset time from quota banner messages
    for msg in &snap.quota_msgs {
        let (reset_at, clock) = parse_reset_time(msg, now);
        if reset_at.is_some() {
            snap.reset_at = reset_at;
            snap.reset_clock = clock;
            break;
        }
    }

    // Parse sidebar conversations & infer project for the active thread if not explicit
    snap.sidebar_groups = sidebar::parse_sidebar_nodes(items);
    if snap.project.is_empty() && !snap.thread.is_empty() {
        if let Some(proj) = sidebar::infer_project_for_thread(&snap.sidebar_groups, &snap.thread) {
            snap.project = proj;
        }
    }

    snap
}

#[cfg(windows)]
#[allow(non_upper_case_globals)]
mod win_uia {
    use super::*;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    };
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationTreeWalker,
        IUIAutomationValuePattern, UIA_ButtonControlTypeId, UIA_CONTROLTYPE_ID,
        UIA_DataItemControlTypeId, UIA_DocumentControlTypeId, UIA_EditControlTypeId,
        UIA_GroupControlTypeId, UIA_HyperlinkControlTypeId, UIA_ImageControlTypeId,
        UIA_ListControlTypeId, UIA_ListItemControlTypeId, UIA_MenuBarControlTypeId,
        UIA_MenuItemControlTypeId, UIA_PaneControlTypeId, UIA_SeparatorControlTypeId,
        UIA_StatusBarControlTypeId, UIA_TextControlTypeId, UIA_ThumbControlTypeId,
        UIA_TreeControlTypeId, UIA_TreeItemControlTypeId, UIA_ValuePatternId,
        UIA_WindowControlTypeId,
    };

    pub struct ComGuard {
        initialized: bool,
    }

    impl ComGuard {
        pub fn init() -> Self {
            let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            Self {
                initialized: hr.is_ok(),
            }
        }
    }

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.initialized {
                unsafe { CoUninitialize() };
            }
        }
    }

    pub fn create_automation() -> windows::core::Result<IUIAutomation> {
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }
    }

    fn control_type_name(id: UIA_CONTROLTYPE_ID) -> &'static str {
        match id {
            UIA_ButtonControlTypeId => "ButtonControl",
            UIA_TextControlTypeId => "TextControl",
            UIA_EditControlTypeId => "EditControl",
            UIA_DocumentControlTypeId => "DocumentControl",
            UIA_ImageControlTypeId => "ImageControl",
            UIA_StatusBarControlTypeId => "StatusBarControl",
            UIA_ListControlTypeId => "ListControl",
            UIA_ListItemControlTypeId => "ListItemControl",
            UIA_GroupControlTypeId => "GroupControl",
            UIA_WindowControlTypeId => "WindowControl",
            UIA_PaneControlTypeId => "PaneControl",
            UIA_HyperlinkControlTypeId => "HyperlinkControl",
            UIA_MenuBarControlTypeId => "MenuBarControl",
            UIA_MenuItemControlTypeId => "MenuItemControl",
            UIA_TreeControlTypeId => "TreeControl",
            UIA_TreeItemControlTypeId => "TreeItemControl",
            UIA_DataItemControlTypeId => "DataItemControl",
            UIA_SeparatorControlTypeId => "SeparatorControl",
            UIA_ThumbControlTypeId => "ThumbControl",
            _ => "OtherControl",
        }
    }

    fn needs_name(id: UIA_CONTROLTYPE_ID) -> bool {
        matches!(
            id,
            UIA_ButtonControlTypeId
                | UIA_TextControlTypeId
                | UIA_EditControlTypeId
                | UIA_DocumentControlTypeId
                | UIA_ImageControlTypeId
                | UIA_StatusBarControlTypeId
                | UIA_ListControlTypeId
                | UIA_ListItemControlTypeId
                | UIA_GroupControlTypeId
        )
    }

    fn walk_element(
        walker: &IUIAutomationTreeWalker,
        el: &IUIAutomationElement,
        depth: usize,
        out: &mut Vec<UiNode>,
    ) {
        if depth > DEPTH_CAP || out.len() >= MAX_NODES {
            return;
        }
        let Ok(ct) = (unsafe { el.CurrentControlType() }) else {
            return;
        };
        let kind = control_type_name(ct).to_string();
        let mut node = UiNode {
            kind,
            depth,
            enabled: true,
            ..Default::default()
        };

        if needs_name(ct) {
            if let Ok(bstr) = unsafe { el.CurrentName() } {
                node.name = bstr.to_string();
            }
        }
        if matches!(ct, UIA_ButtonControlTypeId | UIA_EditControlTypeId) {
            if let Ok(bstr) = unsafe { el.CurrentClassName() } {
                node.cls = bstr.to_string();
            }
        }
        if matches!(ct, UIA_GroupControlTypeId | UIA_DocumentControlTypeId) {
            if let Ok(bstr) = unsafe { el.CurrentAutomationId() } {
                node.aid = bstr.to_string();
            }
        }
        if ct == UIA_ButtonControlTypeId {
            if let Ok(en) = unsafe { el.CurrentIsEnabled() } {
                node.enabled = en.as_bool();
            }
            let trimmed = node.name.trim();
            if C::APPROVAL_LABELS.contains(&trimmed) || C::PAUSED_LABELS.contains(&trimmed) {
                if let Ok(off) = unsafe { el.CurrentIsOffscreen() } {
                    node.offscreen = off.as_bool();
                }
            }
        }
        if ct == UIA_EditControlTypeId {
            if let Ok(vp) = unsafe { el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) } {
                if let Ok(val) = unsafe { vp.CurrentValue() } {
                    node.value = val.to_string();
                }
            }
        }
        if ct == UIA_TextControlTypeId {
            let trimmed = node.name.trim();
            if planner::is_waiting_label(trimmed, false) || planner::is_quota_text(trimmed, false) {
                if let Ok(off) = unsafe { el.CurrentIsOffscreen() } {
                    node.offscreen = off.as_bool();
                }
            }
        }

        out.push(node);
        if out.len() >= MAX_NODES {
            return;
        }

        let mut child_opt = unsafe { walker.GetFirstChildElement(el) }.ok();
        while let Some(child) = child_opt {
            if out.len() >= MAX_NODES {
                break;
            }
            walk_element(walker, &child, depth + 1, out);
            child_opt = unsafe { walker.GetNextSiblingElement(&child) }.ok();
        }
    }

    pub fn read_live() -> Snap {
        let t0 = Instant::now();
        let hwnd_raw = discovery::find_hwnd();
        if hwnd_raw == 0 {
            return Snap {
                ok: false,
                error: "ChatGPT client not running".to_string(),
                read_ms: t0.elapsed().as_millis() as u64,
                ..Default::default()
            };
        }

        let pid = discovery::window_pid(hwnd_raw);
        let fg = discovery::is_foreground(hwnd_raw);

        let Ok(auto) = create_automation() else {
            return Snap {
                ok: false,
                error: "Failed to initialize Windows UI Automation".to_string(),
                pid,
                hwnd: hwnd_raw,
                foreground: fg,
                read_ms: t0.elapsed().as_millis() as u64,
                ..Default::default()
            };
        };

        let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
        let Ok(root) = (unsafe { auto.ElementFromHandle(hwnd) }) else {
            return Snap {
                ok: false,
                error: "Failed to bind UI Automation to ChatGPT window".to_string(),
                pid,
                hwnd: hwnd_raw,
                foreground: fg,
                read_ms: t0.elapsed().as_millis() as u64,
                ..Default::default()
            };
        };

        let Ok(walker) = (unsafe { auto.ControlViewWalker() }) else {
            return Snap {
                ok: false,
                error: "Failed to acquire UIA ControlViewWalker".to_string(),
                pid,
                hwnd: hwnd_raw,
                foreground: fg,
                read_ms: t0.elapsed().as_millis() as u64,
                ..Default::default()
            };
        };

        let mut items = Vec::with_capacity(1200);
        walk_element(&walker, &root, 0, &mut items);

        let mut snap = parse_snapshot(&items, pid, hwnd_raw, fg, Local::now());
        snap.read_ms = t0.elapsed().as_millis() as u64;
        snap
    }
}

#[cfg(windows)]
pub use win_uia::{ComGuard, create_automation, read_live};

#[cfg(not(windows))]
pub struct ComGuard;
#[cfg(not(windows))]
impl ComGuard {
    pub fn init() -> Self {
        Self
    }
}
#[cfg(not(windows))]
pub fn read_live() -> Snap {
    Snap {
        ok: false,
        error: "Windows only".to_string(),
        ..Default::default()
    }
}
