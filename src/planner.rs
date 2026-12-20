//! Pure state-machine decision functions (no UI / OS side effects).

use chrono::{DateTime, Duration, Local};

use crate::config::Config;
use crate::constants as C;
use crate::reader::Snap;

#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub phase: &'static str,
    pub due_in: u64,
    pub act: bool,
    pub notify: Option<&'static str>,
    pub reason: String,
}

/// True when `name` is a visible "Waiting for your reply" status row.
pub fn is_waiting_label(name: &str, offscreen: bool) -> bool {
    let text = name.trim();
    if text.is_empty() || offscreen {
        return false;
    }
    let lower = text.to_lowercase();
    C::WAITING_PREFIXES
        .iter()
        .any(|p| lower.starts_with(&p.to_lowercase()))
}

/// True when `name` is a visible quota exhaustion banner message.
pub fn is_quota_text(name: &str, offscreen: bool) -> bool {
    let text = name.trim();
    if text.is_empty() || offscreen || text.chars().count() <= 8 {
        return false;
    }
    let lower = text.to_lowercase();
    C::QUOTA_HINTS.iter().any(|hint| lower.contains(hint))
}

/// Classify a snapshot into a single state.
/// Priority: app_missing > running > needs_permission > needs_reply > quota_exhausted > idle.
pub fn classify(snap: &Snap) -> &'static str {
    if !snap.ok {
        return C::ST_APP_MISSING;
    }
    if snap.stop_present {
        return C::ST_RUNNING;
    }
    if !snap.approval.is_empty() {
        return C::ST_NEEDS_PERMISSION;
    }
    if !snap.waiting_text.is_empty() {
        return C::ST_NEEDS_REPLY;
    }
    if !snap.quota_msgs.is_empty() {
        return C::ST_QUOTA;
    }
    C::ST_IDLE
}

fn has_resume_button(actions: &[String]) -> bool {
    actions
        .iter()
        .any(|a| C::GOAL_RESUME_LABELS.contains(&a.as_str()))
}

/// Decide how to continue: `"resume_goal"`, `"send_continue"`, or `"none"`.
pub fn choose_act(snap: &Snap) -> &'static str {
    let status = snap.goal_status.as_str();
    if C::GOAL_ACTIVE_LABELS.contains(&status) {
        return "none";
    }
    if C::GOAL_DONE_LABELS.contains(&status) {
        return "none";
    }
    if C::GOAL_PAUSED_LABELS.contains(&status)
        || C::GOAL_STALLED_LABELS.contains(&status)
        || C::GOAL_LIMITED_LABELS.contains(&status)
    {
        return if has_resume_button(&snap.goal_actions) {
            "resume_goal"
        } else {
            "none"
        };
    }
    if C::is_any_goal_label(status) {
        return "none";
    }
    "send_continue"
}

/// Normalize the client's goal status into a semantic mode.
pub fn goal_mode(snap: &Snap, state: &str) -> &'static str {
    let status = snap.goal_status.as_str();
    if status.is_empty() {
        return C::GM_NONE;
    }
    if C::GOAL_ACTIVE_LABELS.contains(&status) {
        return C::GM_ACTIVE;
    }
    if C::GOAL_PAUSED_LABELS.contains(&status) {
        return C::GM_PAUSED;
    }
    if C::GOAL_DONE_LABELS.contains(&status) {
        return C::GM_COMPLETED;
    }
    if C::GOAL_LIMITED_LABELS.contains(&status) {
        return if state == C::ST_QUOTA {
            C::GM_LIMITED_BY_QUOTA
        } else {
            C::GM_LIMITED
        };
    }
    if C::GOAL_STALLED_LABELS.contains(&status) {
        return if state == C::ST_QUOTA {
            C::GM_BLOCKED_BY_QUOTA
        } else {
            C::GM_BLOCKED
        };
    }
    C::GM_NONE
}

/// Whether it is safe to attempt a continuation even if a stale quota banner remains.
pub fn should_attempt(
    snap: &Snap,
    now: DateTime<Local>,
    expect_reset_at: Option<DateTime<Local>>,
    grace_seconds: u64,
) -> bool {
    if snap.quota_msgs.is_empty() {
        return true;
    }
    let Some(reset) = expect_reset_at else {
        return false;
    };
    now >= reset + Duration::seconds(grace_seconds as i64)
}

/// True if the reset time + grace period has passed but the banner still shows quota exhausted.
pub fn is_stale(snap: &Snap, now: DateTime<Local>, cfg: &Config) -> bool {
    if snap.quota_msgs.is_empty() {
        return false;
    }
    let Some(reset) = snap.reset_at else {
        return false;
    };
    now >= reset + Duration::seconds(cfg.stale_grace_seconds as i64)
}

/// Decide the next scheduler phase and whether to act immediately after a poll.
pub fn plan_after_poll(
    snap: &Snap,
    phase: &str,
    prev_state: &str,
    now: DateTime<Local>,
    cfg: &Config,
) -> Plan {
    let state = classify(snap);
    let poll = cfg.poll_seconds.max(2);

    match state {
        C::ST_APP_MISSING => Plan {
            phase: C::PHASE_APP_MISSING,
            due_in: 10,
            act: false,
            notify: None,
            reason: "Client not running".to_string(),
        },
        C::ST_RUNNING => Plan {
            phase: C::PHASE_MONITOR,
            due_in: poll,
            act: false,
            notify: None,
            reason: "Task running".to_string(),
        },
        C::ST_NEEDS_PERMISSION => Plan {
            phase: C::PHASE_NEEDS_HUMAN,
            due_in: poll,
            act: false,
            notify: Some("needs_permission"),
            reason: "Waiting for permission".to_string(),
        },
        C::ST_NEEDS_REPLY => Plan {
            phase: C::PHASE_NEEDS_HUMAN,
            due_in: poll,
            act: false,
            notify: Some("needs_reply"),
            reason: "Waiting for reply".to_string(),
        },
        C::ST_QUOTA => {
            if let Some(reset) = snap.reset_at {
                let target = reset + Duration::seconds(cfg.stale_grace_seconds as i64);
                let remaining = (target - now).num_seconds();
                if remaining <= 0 || is_stale(snap, now, cfg) {
                    return Plan {
                        phase: C::PHASE_REFRESH,
                        due_in: 0,
                        act: true,
                        notify: None,
                        reason: "Reset time passed, retrying".to_string(),
                    };
                }
                return Plan {
                    phase: C::PHASE_WAIT_RESET,
                    due_in: poll.min(remaining as u64).max(1),
                    act: false,
                    notify: None,
                    reason: format!("Quota exhausted, waiting until {}", snap.reset_clock),
                };
            }
            Plan {
                phase: C::PHASE_WAIT_UNKNOWN,
                due_in: poll,
                act: false,
                notify: None,
                reason: "Quota exhausted, no reset time".to_string(),
            }
        }
        _ => {
            // Idle
            if phase == C::PHASE_WAIT_RESET
                || phase == C::PHASE_WAIT_UNKNOWN
                || prev_state == C::ST_RUNNING
            {
                return Plan {
                    phase: C::PHASE_ACT,
                    due_in: 0,
                    act: true,
                    notify: None,
                    reason: "Quota recovered or task finished, continuing".to_string(),
                };
            }
            Plan {
                phase: C::PHASE_MONITOR,
                due_in: poll,
                act: false,
                notify: None,
                reason: "Idle".to_string(),
            }
        }
    }
}
