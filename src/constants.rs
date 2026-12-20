//! UI Automation labels, state codes, goal modes, and timing thresholds.
//!
//! Includes both English (ChatGPT 26.1215.x+) and Simplified Chinese labels
//! so detection works reliably regardless of the ChatGPT client's display language.

pub const PROCESS_NAME: &str = "ChatGPT.exe";
pub const WINDOW_CLASS: &str = "Chrome_WidgetWin_1";
pub const COMPOSER_CLASS_MARK: &str = "ProseMirror";

/// Buttons indicating a turn is currently running.
pub const STOP_LABELS: &[&str] = &[
    "Stop generating",
    "Stop responding",
    "Stop streaming",
    "Stop",
    "停止生成",
    "停止响应",
    "停止",
];

/// Buttons/status labels indicating a turn is paused (e.g. ChatGPT 26.1215+).
pub const PAUSED_LABELS: &[&str] = &["Paused", "已暂停"];

/// Approval card buttons requiring human permission.
pub const APPROVAL_LABELS: &[&str] = &[
    "Allow",
    "Allow once",
    "Allow for this chat",
    "Always allow",
    "Approve",
    "Deny",
    "Reject",
    "允许一次",
    "允许此对话",
    "始终允许",
    "拒绝",
    "审批选项",
];

/// Status row prefixes indicating ChatGPT is waiting for the user's reply.
/// Must match the start of the visible label (not arbitrary message body text).
pub const WAITING_PREFIXES: &[&str] = &[
    "Waiting for your reply",
    "Waiting for your response",
    "Waiting for your answer",
    "正在等待你的回答",
];

/// Substrings (matched case-insensitively) indicating a quota exhaustion banner.
/// Tested against visible UIA text elements (especially in StatusBar / footer banners).
pub const QUOTA_HINTS: &[&str] = &[
    // English (ChatGPT 26.1215.x & earlier)
    "out of usage",
    "usage limit",
    "rate limit",
    "until usage resets",
    "reached your usage limit",
    "reached the usage limit",
    "usage cap",
    "limit reached",
    // Simplified Chinese
    "额度已用完",
    "使用上限",
    "用量上限",
    "已达上限",
];

/// Words that confirm a timestamp in a banner refers to a quota reset time.
pub const RESET_HINT_WORDS: &[&str] = &[
    "until",
    "resets",
    "reset at",
    "reset",
    "retry",
    "try again",
    "available at",
    "out of usage",
    "usage limit",
    "重置",
    "后重试",
];

/// Goal status labels (English + Simplified Chinese).
pub const GOAL_STALLED_LABELS: &[&str] = &[
    "目标已停滞",
    "Goal stalled",
    "Stalled goal",
];
pub const GOAL_ACTIVE_LABELS: &[&str] = &[
    "进行中的目标",
    "Active goal",
    "Goal in progress",
    "In-progress goal",
];
pub const GOAL_PAUSED_LABELS: &[&str] = &[
    "已暂停的目标",
    "Paused goal",
    "Goal paused",
];
pub const GOAL_DONE_LABELS: &[&str] = &[
    "已达成目标",
    "Goal completed",
    "Completed goal",
    "Goal achieved",
];
pub const GOAL_LIMITED_LABELS: &[&str] = &[
    "目标受限",
    "目标使用限制",
    "目标使用受限",
    "Goal limited",
    "Limited goal",
    "Goal usage limit",
];

/// Goal action buttons (English + Simplified Chinese).
pub const GOAL_RESUME_LABELS: &[&str] = &[
    "Resume goal",
    "Continue goal",
    "恢复目标",
    "继续目标",
];
pub const GOAL_RESUME_CONFIRM_LABELS: &[&str] = &[
    "Continue goal",
    "Resume goal",
    "继续目标",
];
pub const GOAL_PAUSE_LABELS: &[&str] = &["Pause goal", "暂停目标"];
pub const GOAL_CLEAR_LABELS: &[&str] = &["Clear goal", "清除目标"];
pub const GOAL_EDIT_LABELS: &[&str] = &["Edit goal", "编辑目标"];

/// Send button labels (English + Simplified Chinese).
pub const SEND_LABELS: &[&str] = &[
    "Send",
    "Send message",
    "Send prompt",
    "发送",
    "发送消息",
];

/// New chat button labels for L1 refresh (English + Simplified Chinese).
pub const NEW_CHAT_LABELS: &[&str] = &[
    "New chat",
    "新聊天",
];

/// Normalized goal semantic modes.
pub const GM_NONE: &str = "none";
pub const GM_ACTIVE: &str = "active";
pub const GM_PAUSED: &str = "paused";
pub const GM_BLOCKED: &str = "blocked";
pub const GM_COMPLETED: &str = "completed";
pub const GM_LIMITED: &str = "limited";
pub const GM_BLOCKED_BY_QUOTA: &str = "blocked_by_quota";
pub const GM_LIMITED_BY_QUOTA: &str = "limited_by_quota";

/// Classified conversation states.
pub const ST_APP_MISSING: &str = "app_missing";
pub const ST_RUNNING: &str = "running";
pub const ST_PAUSED: &str = "paused";
pub const ST_NEEDS_PERMISSION: &str = "needs_permission";
pub const ST_NEEDS_REPLY: &str = "needs_reply";
pub const ST_QUOTA: &str = "quota_exhausted";
pub const ST_IDLE: &str = "idle";
pub const ST_LOCKED_MISSING: &str = "locked_thread_missing";
pub const ST_LOCKED_NOT_OPEN: &str = "locked_thread_not_open";

/// Scheduler phases.
pub const PHASE_OFF: &str = "off";
pub const PHASE_MONITOR: &str = "monitor";
pub const PHASE_WAIT_RESET: &str = "wait_reset";
pub const PHASE_WAIT_UNKNOWN: &str = "wait_unknown";
pub const PHASE_REFRESH: &str = "refresh";
pub const PHASE_ACT: &str = "act";
pub const PHASE_COOLDOWN: &str = "cooldown";
pub const PHASE_NEEDS_HUMAN: &str = "needs_human";
pub const PHASE_APP_MISSING: &str = "app_missing";
pub const PHASE_LOCKED_NOT_OPEN: &str = "locked_not_open";

/// Default 5-hour quota window length in minutes.
pub const DEFAULT_WINDOW_MINUTES: i64 = 300;

pub fn is_any_goal_label(s: &str) -> bool {
    GOAL_STALLED_LABELS.contains(&s)
        || GOAL_ACTIVE_LABELS.contains(&s)
        || GOAL_PAUSED_LABELS.contains(&s)
        || GOAL_DONE_LABELS.contains(&s)
        || GOAL_LIMITED_LABELS.contains(&s)
}

pub fn is_terminal_goal_mode(mode: &str) -> bool {
    mode == GM_BLOCKED || mode == GM_COMPLETED
}

pub fn is_notify_only_goal_mode(mode: &str) -> bool {
    mode == GM_LIMITED
}
