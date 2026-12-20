//! Background scheduler engine and multi-conversation state machine.

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::actor::{self, ActResult};
use crate::config::{Config, WatchedConversation, default_app_dir};
use crate::constants as C;
use crate::i18n;
use crate::log_fields;
use crate::logbook::LogBook;
use crate::notify::Notifier;
use crate::planner;
use crate::ratelimit::{self, QuotaBalance};
use crate::reader::{self, ComGuard, Snap};
use crate::sidebar::ConversationGroup;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoalEndInfo {
    pub mode: String,
    pub at: String,
    pub goal: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchedStatus {
    pub project: String,
    pub thread: String,
    pub enabled: bool,
    pub status: String,
    pub phase: String,
    pub goal_mode: String,
    pub goal_status: String,
    pub reset_clock: String,
    pub reset_at: Option<String>,
    pub last_checked_at: Option<String>,
    pub last_action: String,
    pub is_open: bool,
    pub attempts: u32,
    pub halted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotPayload {
    pub ok: bool,
    pub error: String,
    pub project: String,
    pub thread: String,
    pub model: String,
    pub state: String,
    pub phase: String,
    pub language: String,
    pub enabled: bool,
    pub reset_clock: String,
    pub reset_at: Option<String>,
    pub read_ms: u64,
    pub goal_status: String,
    pub goal_objective: String,
    pub composer_present: bool,
    pub composer_empty: bool,
    pub send_present: bool,
    pub send_enabled: bool,
    pub target: String,
    pub target_project: String,
    pub follow: bool,
    pub balance: QuotaBalance,
    pub goal_mode: String,
    pub goal_end: Option<GoalEndInfo>,
    pub quota_msgs: Vec<String>,
    pub sidebar_groups: Vec<ConversationGroup>,
    pub watched_statuses: Vec<WatchedStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum EngineEvent {
    #[serde(rename = "snapshot")]
    Snapshot(SnapshotPayload),
    #[serde(rename = "phase")]
    Phase { phase: String },
    #[serde(rename = "banner")]
    Banner { text: String },
    #[serde(rename = "disabled")]
    Disabled { reason: String },
}

pub type ReaderFn = Box<dyn Fn() -> Snap + Send>;
pub type BalanceFn = Box<dyn Fn() -> QuotaBalance + Send>;
pub type ActFn = Box<dyn Fn(&Config, &LogBook, Option<DateTime<Local>>, bool) -> ActResult + Send>;
pub type SwitchFn = Box<dyn Fn(&str, u64) -> Result<(), String> + Send>;
pub type EventCallback = Arc<dyn Fn(EngineEvent) + Send + Sync>;

#[derive(Debug, Clone)]
pub struct ThreadTracker {
    pub status: String,
    pub prev_state: String,
    pub phase: String,
    pub goal_mode: String,
    pub goal_status: String,
    pub goal_end: Option<GoalEndInfo>,
    pub last_reset: Option<DateTime<Local>>,
    pub last_reset_clock: String,
    pub reset_attempted: bool,
    pub blocked_polls: u32,
    pub attempts: u32,
    pub halted: bool,
    pub terminal_handled: Option<String>,
    pub limited_notified: Option<String>,
    pub last_notify: Option<String>,
    pub last_checked_at: Option<String>,
    pub last_checked_instant: Option<Instant>,
    pub last_action: String,
    pub cooldown_until: Option<Instant>,
}

impl Default for ThreadTracker {
    fn default() -> Self {
        Self {
            status: "pending".to_string(),
            prev_state: String::new(),
            phase: C::PHASE_MONITOR.to_string(),
            goal_mode: C::GM_NONE.to_string(),
            goal_status: String::new(),
            goal_end: None,
            last_reset: None,
            last_reset_clock: String::new(),
            reset_attempted: false,
            blocked_polls: 0,
            attempts: 0,
            halted: false,
            terminal_handled: None,
            limited_notified: None,
            last_notify: None,
            last_checked_at: None,
            last_checked_instant: None,
            last_action: String::new(),
            cooldown_until: None,
        }
    }
}

pub struct EngineCore {
    pub cfg: Config,
    pub cfg_dir: PathBuf,
    pub log: Arc<LogBook>,
    pub notifier: Option<Arc<Notifier>>,
    pub emit: EventCallback,
    pub enabled: bool,
    pub phase: String,
    pub prev_state: String,
    pub due_at: Instant,
    pub attempts: u32,
    pub halted: bool,
    pub last_notify: Option<String>,
    pub manual: bool,
    pub manual_thread: Option<String>,
    pub check_thread_req: Option<String>,
    pub snap: Option<Snap>,
    pub last_payload: Option<SnapshotPayload>,
    pub balance: QuotaBalance,
    pub last_reset: Option<DateTime<Local>>,
    pub last_reset_clock: String,
    pub goal_mode: String,
    pub goal_end: Option<GoalEndInfo>,
    pub terminal_handled: Option<String>,
    pub limited_notified: Option<String>,
    pub blocked_polls: u32,
    pub reset_attempted: bool,
    pub trackers: HashMap<String, ThreadTracker>,
    pub rr_index: usize,
    read_fn: ReaderFn,
    balance_fn: BalanceFn,
    act_fn: ActFn,
    switch_fn: SwitchFn,
}

impl EngineCore {
    pub fn new(
        cfg: Config,
        cfg_dir: PathBuf,
        log: Arc<LogBook>,
        emit: EventCallback,
        notifier: Option<Arc<Notifier>>,
    ) -> Self {
        Self::with_hooks(
            cfg,
            cfg_dir,
            log,
            emit,
            notifier,
            Box::new(reader::read_live),
            Box::new(ratelimit::read_limits),
            Box::new(actor::run_act),
            #[cfg(windows)]
            Box::new(actor::switch_to_thread),
            #[cfg(not(windows))]
            Box::new(|_, _| Err("Windows only".to_string())),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn with_hooks(
        cfg: Config,
        cfg_dir: PathBuf,
        log: Arc<LogBook>,
        emit: EventCallback,
        notifier: Option<Arc<Notifier>>,
        read_fn: ReaderFn,
        balance_fn: BalanceFn,
        act_fn: ActFn,
        switch_fn: SwitchFn,
    ) -> Self {
        let enabled = cfg.auto_resume;
        let phase = if enabled {
            C::PHASE_MONITOR.to_string()
        } else {
            C::PHASE_OFF.to_string()
        };
        let mut core = Self {
            cfg,
            cfg_dir,
            log,
            notifier,
            emit,
            enabled,
            phase,
            prev_state: String::new(),
            due_at: Instant::now(),
            attempts: 0,
            halted: false,
            last_notify: None,
            manual: false,
            manual_thread: None,
            check_thread_req: None,
            snap: None,
            last_payload: None,
            balance: QuotaBalance::default(),
            last_reset: None,
            last_reset_clock: String::new(),
            goal_mode: C::GM_NONE.to_string(),
            goal_end: None,
            terminal_handled: None,
            limited_notified: None,
            blocked_polls: 0,
            reset_attempted: false,
            trackers: HashMap::new(),
            rr_index: 0,
            read_fn,
            balance_fn,
            act_fn,
            switch_fn,
        };
        core.sync_trackers();
        core
    }

    fn sync_trackers(&mut self) {
        let active_names: std::collections::HashSet<String> = self
            .cfg
            .watched_conversations
            .iter()
            .map(|w| w.thread.clone())
            .collect();
        self.trackers.retain(|k, _| active_names.contains(k));
        for w in &self.cfg.watched_conversations {
            self.trackers.entry(w.thread.clone()).or_default();
        }
    }

    pub fn set_enabled(&mut self, value: bool) {
        if value {
            self.enabled = true;
            self.halted = false;
            self.attempts = 0;
            self.phase = C::PHASE_MONITOR.to_string();
            self.prev_state.clear();
            self.due_at = Instant::now();
            self.cfg.auto_resume = true;
            if self.cfg.watched_conversations.is_empty() {
                if let Some(ref s) = self.snap {
                    if !s.thread.is_empty() {
                        self.cfg.lock(&s.project, &s.thread, &self.cfg_dir);
                        self.sync_trackers();
                        return;
                    }
                }
            }
            for tr in self.trackers.values_mut() {
                tr.halted = false;
                tr.attempts = 0;
            }
            let _ = self.cfg.save_to(&self.cfg_dir);
        } else {
            self.enabled = false;
            self.phase = C::PHASE_OFF.to_string();
            self.cfg.auto_resume = false;
            let _ = self.cfg.save_to(&self.cfg_dir);
        }
    }

    pub fn request_act_now(&mut self) {
        self.halted = false;
        self.attempts = 0;
        self.manual = true;
        self.manual_thread = None;
        self.due_at = Instant::now();
    }

    pub fn request_act_thread(&mut self, thread: &str) {
        self.halted = false;
        self.attempts = 0;
        self.manual = true;
        self.manual_thread = Some(thread.to_string());
        if let Some(tr) = self.trackers.get_mut(thread) {
            tr.halted = false;
            tr.attempts = 0;
        }
        self.due_at = Instant::now();
    }

    pub fn request_check_now(&mut self) {
        self.due_at = Instant::now();
    }

    pub fn request_check_thread(&mut self, thread: &str) {
        self.check_thread_req = Some(thread.to_string());
        self.due_at = Instant::now();
    }

    pub fn set_target(&mut self, project: &str, thread: &str) {
        self.cfg.lock(project, thread, &self.cfg_dir);
        self.sync_trackers();
        self.prev_state.clear();
        if self.enabled {
            self.phase = C::PHASE_MONITOR.to_string();
        }
        self.due_at = Instant::now();
    }

    pub fn add_watched(&mut self, project: &str, thread: &str) {
        if self.cfg.add_watched(project, thread) {
            let _ = self.cfg.save_to(&self.cfg_dir);
        }
        self.sync_trackers();
        if let Some(tr) = self.trackers.get_mut(thread) {
            tr.halted = false;
            tr.attempts = 0;
            tr.terminal_handled = None;
        }
        self.due_at = Instant::now();
    }

    pub fn remove_watched(&mut self, thread: &str) {
        if self.cfg.remove_watched(thread) {
            let _ = self.cfg.save_to(&self.cfg_dir);
        }
        self.sync_trackers();
        self.due_at = Instant::now();
    }

    pub fn set_watched_enabled(&mut self, thread: &str, enabled: bool) {
        if self.cfg.set_watched_enabled(thread, enabled) {
            let _ = self.cfg.save_to(&self.cfg_dir);
        }
        if let Some(tr) = self.trackers.get_mut(thread) {
            if enabled {
                tr.halted = false;
                tr.attempts = 0;
                tr.terminal_handled = None;
                tr.phase = C::PHASE_MONITOR.to_string();
            } else {
                tr.phase = C::PHASE_OFF.to_string();
            }
        }
        self.due_at = Instant::now();
    }

    pub fn set_follow(&mut self, follow: bool) {
        self.cfg.follow_open_thread = follow;
        let _ = self.cfg.save_to(&self.cfg_dir);
        self.due_at = Instant::now();
    }

    pub fn set_language(&mut self, lang: &str) {
        let norm = i18n::normalize(lang);
        self.cfg.language = norm.to_string();
        self.cfg.continue_text = i18n::continue_text(norm).to_string();
        let _ = self.cfg.save_to(&self.cfg_dir);
        self.due_at = Instant::now();
    }

    pub fn set_continue_text(&mut self, text: &str) {
        self.cfg.continue_text = text.to_string();
        let _ = self.cfg.save_to(&self.cfg_dir);
    }

    pub fn set_update_manifest_url(&mut self, url: &str) {
        self.cfg.update_manifest_url = url.trim().to_string();
        let _ = self.cfg.save_to(&self.cfg_dir);
    }

    fn build_watched_statuses(&self, open_thread: &str) -> Vec<WatchedStatus> {
        self.cfg
            .watched_conversations
            .iter()
            .map(|w| {
                let tr = self.trackers.get(&w.thread);
                WatchedStatus {
                    project: w.project.clone(),
                    thread: w.thread.clone(),
                    enabled: w.enabled,
                    status: tr
                        .map(|t| t.status.clone())
                        .unwrap_or_else(|| "pending".to_string()),
                    phase: tr
                        .map(|t| t.phase.clone())
                        .unwrap_or_else(|| {
                            if w.enabled {
                                C::PHASE_MONITOR.to_string()
                            } else {
                                C::PHASE_OFF.to_string()
                            }
                        }),
                    goal_mode: tr
                        .map(|t| t.goal_mode.clone())
                        .unwrap_or_else(|| C::GM_NONE.to_string()),
                    goal_status: tr.map(|t| t.goal_status.clone()).unwrap_or_default(),
                    reset_clock: tr.map(|t| t.last_reset_clock.clone()).unwrap_or_default(),
                    reset_at: tr
                        .and_then(|t| t.last_reset)
                        .map(|d| d.format("%Y-%m-%dT%H:%M:%S%:z").to_string()),
                    last_checked_at: tr.and_then(|t| t.last_checked_at.clone()),
                    last_action: tr.map(|t| t.last_action.clone()).unwrap_or_default(),
                    is_open: !open_thread.is_empty() && open_thread == w.thread,
                    attempts: tr.map(|t| t.attempts).unwrap_or(0),
                    halted: tr.map(|t| t.halted).unwrap_or(false),
                }
            })
            .collect()
    }

    fn publish(&mut self, snap: &Snap, state: &str) {
        self.snap = Some(snap.clone());
        let watched_statuses = self.build_watched_statuses(&snap.thread);
        let payload = SnapshotPayload {
            ok: snap.ok,
            error: snap.error.clone(),
            project: snap.project.clone(),
            thread: snap.thread.clone(),
            model: snap.model.clone(),
            state: state.to_string(),
            phase: self.phase.clone(),
            language: self.cfg.language.clone(),
            enabled: self.enabled,
            reset_clock: snap.reset_clock.clone(),
            reset_at: snap.reset_at.map(|d| d.format("%Y-%m-%dT%H:%M:%S%:z").to_string()),
            read_ms: snap.read_ms,
            goal_status: snap.goal_status.clone(),
            goal_objective: snap.goal_objective.clone(),
            composer_present: snap.composer_present,
            composer_empty: snap.composer_empty,
            send_present: snap.send_present,
            send_enabled: snap.send_enabled,
            target: self.cfg.locked_thread.clone(),
            target_project: self.cfg.locked_project.clone(),
            follow: self.cfg.follow_open_thread,
            balance: self.balance.clone(),
            goal_mode: self.goal_mode.clone(),
            goal_end: self.goal_end.clone(),
            quota_msgs: snap.quota_msgs.clone(),
            sidebar_groups: snap.sidebar_groups.clone(),
            watched_statuses,
        };
        self.last_payload = Some(payload.clone());
        (self.emit)(EngineEvent::Snapshot(payload));
    }

    fn update_tracker_from_snap(&mut self, thread: &str, snap: &mut Snap, state: &str, gm: &str) {
        let now_local = Local::now();
        let now_inst = Instant::now();
        let limit = self.cfg.blocked_confirm_polls.max(1);
        let account_reset = self.last_reset;

        let tr = self.trackers.entry(thread.to_string()).or_default();
        tr.last_checked_at = Some(now_local.format("%Y-%m-%dT%H:%M:%S%:z").to_string());
        tr.last_checked_instant = Some(now_inst);
        tr.goal_mode = gm.to_string();
        tr.goal_status = snap.goal_status.clone();

        if let Some(r) = snap.reset_at {
            if tr.last_reset != Some(r) {
                tr.reset_attempted = false;
            }
            tr.last_reset = Some(r);
            tr.last_reset_clock = snap.reset_clock.clone();
        } else if state == C::ST_QUOTA && tr.last_reset.is_some() {
            snap.reset_at = tr.last_reset;
            snap.reset_clock = tr.last_reset_clock.clone();
        }

        if gm == C::GM_BLOCKED {
            tr.blocked_polls += 1;
        } else {
            tr.blocked_polls = 0;
        }

        let display_status = if !snap.ok {
            "missing".to_string()
        } else if snap.stop_present {
            "running".to_string()
        } else if gm == C::GM_COMPLETED {
            "completed".to_string()
        } else if gm == C::GM_BLOCKED && account_reset.is_none() && tr.last_reset.is_none() && tr.blocked_polls >= limit {
            "blocked".to_string()
        } else if state == C::ST_NEEDS_PERMISSION {
            C::ST_NEEDS_PERMISSION.to_string()
        } else if state == C::ST_NEEDS_REPLY {
            C::ST_NEEDS_REPLY.to_string()
        } else if state == C::ST_QUOTA {
            C::ST_QUOTA.to_string()
        } else if gm == C::GM_PAUSED || snap.paused_present {
            C::ST_PAUSED.to_string()
        } else {
            C::ST_IDLE.to_string()
        };

        tr.status = display_status;
    }

    fn execute_for_thread(&mut self, thread: &str, manual: bool) -> bool {
        let mut temp_cfg = self.cfg.clone();
        if !thread.is_empty() {
            if let Some(w) = self.cfg.watched_conversations.iter().find(|w| w.thread == thread) {
                temp_cfg.locked_project = w.project.clone();
                temp_cfg.locked_thread = w.thread.clone();
            } else {
                temp_cfg.locked_thread = thread.to_string();
            }
        }

        self.phase = C::PHASE_ACT.to_string();
        if let Some(tr) = self.trackers.get_mut(thread) {
            tr.phase = C::PHASE_ACT.to_string();
        }
        (self.emit)(EngineEvent::Phase {
            phase: self.phase.clone(),
        });

        let expected_reset = self
            .trackers
            .get(thread)
            .and_then(|t| t.last_reset)
            .or(self.last_reset);

        let res = (self.act_fn)(&temp_cfg, &self.log, expected_reset, manual);
        let level = if res.ok { "info" } else { "warn" };
        self.log.write(
            level,
            "act",
            log_fields!(
                "thread" => thread,
                "action" => res.action.clone(),
                "ok" => res.ok,
                "detail" => res.detail.clone(),
                "manual" => if manual { serde_json::Value::Bool(true) } else { serde_json::Value::Null }
            ),
        );

        let now_inst = Instant::now();
        if res.ok {
            self.attempts = 0;
            self.last_reset = None;
            self.last_reset_clock.clear();
            self.reset_attempted = false;
            self.phase = C::PHASE_COOLDOWN.to_string();
            self.due_at = now_inst + Duration::from_secs(self.cfg.cooldown_seconds);

            if let Some(tr) = self.trackers.get_mut(thread) {
                tr.attempts = 0;
                tr.halted = false;
                tr.last_reset = None;
                tr.last_reset_clock.clear();
                tr.reset_attempted = false;
                tr.phase = C::PHASE_COOLDOWN.to_string();
                tr.last_action = res.detail.clone();
                tr.cooldown_until = Some(now_inst + Duration::from_secs(self.cfg.cooldown_seconds));
            }
            return true;
        }

        if let Some(tr) = self.trackers.get_mut(thread) {
            tr.last_action = res.detail.clone();
        }

        if manual {
            self.phase = C::PHASE_MONITOR.to_string();
            self.due_at = now_inst + Duration::from_secs(self.cfg.poll_seconds.max(2));
            return false;
        }

        let limit = self.cfg.retry_window_minutes.max(1);
        let attempts = if let Some(tr) = self.trackers.get_mut(thread) {
            tr.attempts += 1;
            tr.attempts
        } else {
            self.attempts += 1;
            self.attempts
        };
        self.attempts = attempts;

        if attempts >= limit {
            if let Some(tr) = self.trackers.get_mut(thread) {
                tr.halted = true;
                tr.phase = C::PHASE_NEEDS_HUMAN.to_string();
            }
            // Halt global flag only if single-target or no active watched conversations remain
            let other_active = self.cfg.watched_conversations.iter().any(|w| {
                w.enabled
                    && w.thread != thread
                    && !self.trackers.get(&w.thread).map(|t| t.halted).unwrap_or(false)
            });
            if !other_active {
                self.halted = true;
                self.phase = C::PHASE_NEEDS_HUMAN.to_string();
                self.due_at = now_inst + Duration::from_secs(3600);
            } else {
                self.due_at = now_inst + Duration::from_secs(self.cfg.poll_seconds.max(2));
            }
            let title = i18n::t(&self.cfg.language, "notify_halt_title");
            let body = i18n::t_halt_body(&self.cfg.language, limit, &format!("{thread}: {}", res.detail));
            self.send_notify(&title, &body, "error");
        } else {
            self.phase = C::PHASE_REFRESH.to_string();
            if let Some(tr) = self.trackers.get_mut(thread) {
                tr.phase = C::PHASE_REFRESH.to_string();
            }
            self.due_at = now_inst + Duration::from_secs(60);
        }
        false
    }

    fn handle_terminal_for_thread(&mut self, thread: &str, snap: &Snap, gm: &str) {
        let now = Local::now();
        let at_iso = now.format("%Y-%m-%dT%H:%M:%S%:z").to_string();
        let end = GoalEndInfo {
            mode: gm.to_string(),
            at: at_iso.clone(),
            goal: snap.goal_status.clone(),
        };
        self.goal_end = Some(end.clone());
        self.terminal_handled = Some(gm.to_string());

        if let Some(tr) = self.trackers.get_mut(thread) {
            tr.terminal_handled = Some(gm.to_string());
            tr.goal_end = Some(end);
            tr.status = gm.to_string();
            tr.phase = C::PHASE_NEEDS_HUMAN.to_string();
        }

        self.log.write(
            "info",
            "goal_terminal",
            log_fields!(
                "mode" => gm,
                "at" => at_iso,
                "goal" => snap.goal_status.clone(),
                "thread" => thread
            ),
        );

        let key = if gm == C::GM_COMPLETED {
            "notify_goal_completed"
        } else {
            "notify_goal_blocked"
        };
        let title = i18n::t(&self.cfg.language, "app_title");
        let body = format!("{thread} — {}", i18n::t(&self.cfg.language, key));
        self.send_notify(&title, &body, "info");

        // Disable ONLY this conversation so other watched conversations keep running
        if self.cfg.watched_conversations.iter().any(|w| w.thread == thread) {
            self.cfg.set_watched_enabled(thread, false);
            let _ = self.cfg.save_to(&self.cfg_dir);
        }

        let any_active_left = self.cfg.watched_conversations.iter().any(|w| {
            w.enabled && !self.trackers.get(&w.thread).map(|t| t.halted).unwrap_or(false)
        });
        if !any_active_left {
            self.set_enabled(false);
            self.phase = C::PHASE_NEEDS_HUMAN.to_string();
            self.due_at = Instant::now() + Duration::from_secs(3600);
            (self.emit)(EngineEvent::Disabled {
                reason: gm.to_string(),
            });
        }
    }

    /// Evaluate a single watched conversation that is currently open.
    /// Returns `true` if an action was executed on it.
    fn evaluate_watched_open(&mut self, thread: &str, snap: &mut Snap, state: &str, gm: &str) -> bool {
        self.update_tracker_from_snap(thread, snap, state, gm);

        let (prev_state, phase_before, reset_attempted, tr_last_reset, blocked_polls, limited_notified, last_notify, terminal_handled) = {
            let tr = self.trackers.get(thread).unwrap();
            (
                tr.prev_state.clone(),
                tr.phase.clone(),
                tr.reset_attempted,
                tr.last_reset,
                tr.blocked_polls,
                tr.limited_notified.clone(),
                tr.last_notify.clone(),
                tr.terminal_handled.clone(),
            )
        };

        // Fallback: at reset time, attempt resume once even if goal looks blocked
        let effective_reset = tr_last_reset.or(self.last_reset);
        if gm == C::GM_BLOCKED
            && effective_reset.map(|r| Local::now() >= r).unwrap_or(false)
            && !reset_attempted
        {
            if let Some(tr) = self.trackers.get_mut(thread) {
                tr.reset_attempted = true;
            }
            self.reset_attempted = true;
            self.log.write(
                "info",
                "blocked_reset_attempt",
                log_fields!(
                    "reset_at" => effective_reset.map(|d| d.to_rfc3339()).unwrap_or_default(),
                    "goal" => snap.goal_status.clone(),
                    "thread" => thread
                ),
            );
            self.execute_for_thread(thread, false);
            if let Some(tr) = self.trackers.get_mut(thread) {
                tr.prev_state = state.to_string();
            }
            return true;
        }

        // Terminal goal state check (per thread)
        let limit = self.cfg.blocked_confirm_polls.max(1);
        let is_terminal = gm == C::GM_COMPLETED
            || (gm == C::GM_BLOCKED && effective_reset.is_none() && blocked_polls >= limit);
        if is_terminal {
            if terminal_handled.as_deref() != Some(gm) {
                self.handle_terminal_for_thread(thread, snap, gm);
            }
            if let Some(tr) = self.trackers.get_mut(thread) {
                tr.prev_state = state.to_string();
            }
            return false;
        } else if let Some(tr) = self.trackers.get_mut(thread) {
            tr.terminal_handled = None;
        }

        // Notify-only goal states (limited without quota)
        if C::is_notify_only_goal_mode(gm) {
            if let Some(tr) = self.trackers.get_mut(thread) {
                tr.phase = C::PHASE_NEEDS_HUMAN.to_string();
            }
            if limited_notified.as_deref() != Some(snap.goal_status.as_str()) {
                if let Some(tr) = self.trackers.get_mut(thread) {
                    tr.limited_notified = Some(snap.goal_status.clone());
                }
                let title = i18n::t(&self.cfg.language, "app_title");
                let body = format!("{thread} — {}", i18n::t(&self.cfg.language, "notify_goal_limited"));
                self.send_notify(&title, &body, "warn");
                self.log.write(
                    "warn",
                    "goal_limited",
                    log_fields!("goal" => snap.goal_status.clone(), "thread" => thread),
                );
            }
            if let Some(tr) = self.trackers.get_mut(thread) {
                tr.prev_state = state.to_string();
            }
            return false;
        } else if let Some(tr) = self.trackers.get_mut(thread) {
            tr.limited_notified = None;
        }

        let plan = planner::plan_after_poll(snap, &phase_before, &prev_state, Local::now(), &self.cfg);
        let should_act = plan.act
            || (state == C::ST_IDLE && (gm == C::GM_PAUSED || snap.paused_present) && prev_state != C::ST_NEEDS_PERMISSION && prev_state != C::ST_NEEDS_REPLY);

        if let Some(tr) = self.trackers.get_mut(thread) {
            tr.phase = plan.phase.to_string();
            tr.prev_state = state.to_string();
        }
        self.phase = plan.phase.to_string();

        // Deduplicated notifications
        if let Some(nkey) = plan.notify {
            if last_notify.as_deref() != Some(nkey) {
                let title = i18n::t(&self.cfg.language, "app_title");
                let body = format!("{thread} — {}", i18n::t(&self.cfg.language, &format!("notify_{nkey}")));
                self.send_notify(&title, &body, "warn");
                if let Some(tr) = self.trackers.get_mut(thread) {
                    tr.last_notify = Some(nkey.to_string());
                }
            }
        } else if let Some(tr) = self.trackers.get_mut(thread) {
            tr.last_notify = None;
        }

        let tr_halted = self.trackers.get(thread).map(|t| t.halted).unwrap_or(false);
        if should_act && !tr_halted && !self.halted {
            self.execute_for_thread(thread, false);
            return true;
        }
        false
    }

    pub fn cycle(&mut self) {
        self.sync_trackers();
        let mut snap = (self.read_fn)();
        let state = planner::classify(&snap);
        self.balance = (self.balance_fn)();
        self.goal_mode = planner::goal_mode(&snap, state).to_string();

        // Cache account-wide reset_at across polls
        if let Some(r) = snap.reset_at {
            if self.last_reset != Some(r) {
                self.reset_attempted = false;
            }
            self.last_reset = Some(r);
            self.last_reset_clock = snap.reset_clock.clone();
        } else if state == C::ST_QUOTA && self.last_reset.is_some() {
            snap.reset_at = self.last_reset;
            snap.reset_clock = self.last_reset_clock.clone();
        }

        // Manual check on a specific thread
        if let Some(target_thread) = self.check_thread_req.take() {
            if snap.ok && snap.thread != target_thread {
                match (self.switch_fn)(&target_thread, 10) {
                    Ok(()) => {
                        let mut target_snap = (self.read_fn)();
                        let target_state = planner::classify(&target_snap);
                        let target_gm = planner::goal_mode(&target_snap, target_state).to_string();
                        self.update_tracker_from_snap(&target_thread, &mut target_snap, target_state, &target_gm);
                        self.log.write(
                            "info",
                            "thread_checked",
                            log_fields!("thread" => target_thread, "state" => target_state),
                        );
                        self.publish(&target_snap, target_state);
                        self.due_at = Instant::now() + Duration::from_secs(self.cfg.poll_seconds.max(2));
                        return;
                    }
                    Err(err) => {
                        self.log.write(
                            "warn",
                            "switch_fail",
                            log_fields!("thread" => target_thread, "detail" => err),
                        );
                    }
                }
            }
        }

        // Manual immediate continuation (specific thread or currently open)
        if self.manual {
            self.manual = false;
            let requested = self.manual_thread.take();
            let target_thread = requested.unwrap_or_else(|| {
                if !snap.thread.is_empty() {
                    snap.thread.clone()
                } else {
                    self.cfg.locked_thread.clone()
                }
            });
            if !target_thread.is_empty() && snap.ok && snap.thread != target_thread {
                if let Err(err) = (self.switch_fn)(&target_thread, 10) {
                    self.log.write(
                        "warn",
                        "manual_switch_fail",
                        log_fields!("thread" => target_thread, "detail" => err),
                    );
                } else {
                    snap = (self.read_fn)();
                }
            }
            let st = planner::classify(&snap);
            let gm = planner::goal_mode(&snap, st).to_string();
            if !target_thread.is_empty() {
                self.update_tracker_from_snap(&target_thread, &mut snap, st, &gm);
            }
            self.publish(&snap, st);
            self.log.write(
                "info",
                "manual_act",
                log_fields!("state" => st, "thread" => target_thread.clone()),
            );
            self.execute_for_thread(&target_thread, true);
            self.prev_state = st.to_string();
            return;
        }

        // Disabled: display state and update tracker for the open watched thread only
        if !self.enabled {
            self.phase = C::PHASE_OFF.to_string();
            if snap.ok
                && !snap.thread.is_empty()
                && self.cfg.watched_conversations.iter().any(|w| w.thread == snap.thread)
            {
                let gm = self.goal_mode.clone();
                self.update_tracker_from_snap(&snap.thread.clone(), &mut snap, state, &gm);
            }
            self.publish(&snap, state);
            if state != self.prev_state {
                self.log.write(
                    "info",
                    "poll",
                    log_fields!(
                        "state" => state,
                        "phase" => C::PHASE_OFF,
                        "read_ms" => snap.read_ms,
                        "thread" => if snap.thread.is_empty() { serde_json::Value::Null } else { serde_json::Value::String(snap.thread.clone()) }
                    ),
                );
                self.prev_state = state.to_string();
            }
            self.due_at = Instant::now() + Duration::from_secs(self.cfg.poll_seconds.max(2));
            return;
        }

        // Follow open thread mode: automatically add/follow the currently open thread
        if self.cfg.follow_open_thread && snap.ok && !snap.thread.is_empty() {
            let added = self.cfg.add_watched(&snap.project, &snap.thread);
            if added {
                let _ = self.cfg.save_to(&self.cfg_dir);
                self.sync_trackers();
                self.log.write(
                    "info",
                    "thread_followed",
                    log_fields!("thread" => snap.thread.clone(), "project" => snap.project.clone()),
                );
            }
        }

        // Lock current thread when enabled with empty watch list
        if self.cfg.watched_conversations.is_empty() && !snap.thread.is_empty() {
            self.cfg.lock(&snap.project, &snap.thread, &self.cfg_dir);
            self.sync_trackers();
            self.log.write(
                "info",
                "thread_locked",
                log_fields!("thread" => snap.thread.clone(), "project" => snap.project.clone()),
            );
        }

        // Determine enabled, non-halted watched conversations
        let active_watched: Vec<WatchedConversation> = self
            .cfg
            .watched_conversations
            .iter()
            .filter(|w| {
                w.enabled && !self.trackers.get(&w.thread).map(|t| t.halted).unwrap_or(false)
            })
            .cloned()
            .collect();

        if active_watched.is_empty() {
            self.phase = C::PHASE_MONITOR.to_string();
            self.publish(&snap, state);
            self.due_at = Instant::now() + Duration::from_secs(self.cfg.poll_seconds.max(2));
            return;
        }

        if !snap.ok {
            self.phase = C::PHASE_APP_MISSING.to_string();
            self.publish(&snap, state);
            self.due_at = Instant::now() + Duration::from_secs(10);
            return;
        }

        let open_thread = snap.thread.clone();
        let open_is_active_watched = active_watched.iter().any(|w| w.thread == open_thread);
        let mut acted = false;

        // Evaluate the currently open conversation first if it's in our watch list
        if open_is_active_watched {
            let gm = self.goal_mode.clone();
            acted = self.evaluate_watched_open(&open_thread, &mut snap, state, &gm);
            self.prev_state = state.to_string();
        } else if self
            .cfg
            .watched_conversations
            .iter()
            .any(|w| w.thread == open_thread)
        {
            let gm = self.goal_mode.clone();
            self.update_tracker_from_snap(&open_thread, &mut snap, state, &gm);
        }

        // Determine if account-wide quota is exhausted and reset time is still in the future
        let quota_waiting = state == C::ST_QUOTA
            && self
                .last_reset
                .map(|r| Local::now() < r)
                .unwrap_or(false);

        // Round-robin: check other due watched conversations if we didn't act and quota isn't blocked
        if !acted && !quota_waiting {
            let poll_dur = Duration::from_secs(self.cfg.poll_seconds.max(2));
            let now_inst = Instant::now();
            let count = active_watched.len();

            let mut candidate: Option<String> = None;
            for offset in 0..count {
                let idx = (self.rr_index + offset) % count;
                let w = &active_watched[idx];
                if w.thread == open_thread {
                    continue;
                }
                let tr = self.trackers.get(&w.thread);
                let in_cooldown = tr
                    .and_then(|t| t.cooldown_until)
                    .map(|cd| now_inst < cd)
                    .unwrap_or(false);
                if in_cooldown {
                    continue;
                }
                let is_due = tr
                    .and_then(|t| t.last_checked_instant)
                    .map(|last| now_inst.duration_since(last) >= poll_dur)
                    .unwrap_or(true);
                if is_due {
                    candidate = Some(w.thread.clone());
                    self.rr_index = (idx + 1) % count;
                    break;
                }
            }

            if let Some(next_thread) = candidate {
                self.log.write(
                    "info",
                    "round_robin_switch",
                    log_fields!("target" => next_thread.clone(), "from" => open_thread.clone()),
                );
                match (self.switch_fn)(&next_thread, 10) {
                    Ok(()) => {
                        let mut next_snap = (self.read_fn)();
                        let next_state = planner::classify(&next_snap);
                        let next_gm = planner::goal_mode(&next_snap, next_state).to_string();
                        self.goal_mode = next_gm.clone();
                        let next_acted =
                            self.evaluate_watched_open(&next_thread, &mut next_snap, next_state, &next_gm);
                        snap = next_snap;
                        self.prev_state = next_state.to_string();
                        acted = next_acted;
                    }
                    Err(err) => {
                        if let Some(tr) = self.trackers.get_mut(&next_thread) {
                            tr.status = "missing".to_string();
                            tr.last_action = err.clone();
                            tr.last_checked_instant = Some(now_inst);
                            tr.last_checked_at =
                                Some(Local::now().format("%Y-%m-%dT%H:%M:%S%:z").to_string());
                        }
                        self.log.write(
                            "warn",
                            "switch_fail",
                            log_fields!("target" => next_thread, "detail" => err),
                        );
                    }
                }
            }
        }

        // If no watched conversation is open and none was due for switching
        let final_state = if !open_is_active_watched && snap.thread == open_thread {
            self.phase = C::PHASE_LOCKED_NOT_OPEN.to_string();
            C::ST_LOCKED_NOT_OPEN
        } else {
            planner::classify(&snap)
        };

        self.publish(&snap, final_state);

        self.log.write(
            "info",
            "poll",
            log_fields!(
                "state" => final_state,
                "phase" => self.phase.clone(),
                "read_ms" => snap.read_ms,
                "thread" => if snap.thread.is_empty() { serde_json::Value::Null } else { serde_json::Value::String(snap.thread.clone()) },
                "reset_clock" => if snap.reset_clock.is_empty() { serde_json::Value::Null } else { serde_json::Value::String(snap.reset_clock.clone()) },
                "goal_status" => if snap.goal_status.is_empty() { serde_json::Value::Null } else { serde_json::Value::String(snap.goal_status.clone()) }
            ),
        );

        if !acted {
            let plan = planner::plan_after_poll(&snap, &self.phase, &self.prev_state, Local::now(), &self.cfg);
            let next_wait = if active_watched.len() > 1 && !quota_waiting {
                plan.due_in.min(10).max(2)
            } else {
                plan.due_in.max(2)
            };
            self.due_at = Instant::now() + Duration::from_secs(next_wait);
        }
    }

    pub fn execute(&mut self, manual: bool) {
        let target = if !self.cfg.locked_thread.is_empty() {
            self.cfg.locked_thread.clone()
        } else {
            self.snap.as_ref().map(|s| s.thread.clone()).unwrap_or_default()
        };
        self.execute_for_thread(&target, manual);
    }

    fn send_notify(&self, title: &str, text: &str, level: &str) {
        if !self.cfg.notify_enabled {
            return;
        }
        let delivered = self
            .notifier
            .as_ref()
            .map(|n| n.notify(title, text, level))
            .unwrap_or(false);
        if !delivered {
            (self.emit)(EngineEvent::Banner {
                text: format!("{title}: {text}"),
            });
        }
    }
}

/// Commands sent from UI/tray threads to the background scheduler thread (never blocks).
pub enum EngineCmd {
    SetEnabled(bool),
    SetTarget { project: String, thread: String },
    AddWatched { project: String, thread: String },
    RemoveWatched { thread: String },
    ToggleWatched { thread: String, enabled: bool },
    SetFollow(bool),
    SetAutostart(bool),
    SetLanguage(String),
    SetContinueText(String),
    SetUpdateManifestUrl(String),
    ActNow,
    ActThread { thread: String },
    CheckNow,
    CheckThread { thread: String },
    Stop,
}

/// Lock-light read-only projection of config + latest snapshot for instant UI reads.
#[derive(Clone)]
pub struct SharedView {
    pub config: Config,
    pub snapshot: Option<SnapshotPayload>,
}

/// Thread-safe, deadlock-free handle managing the background scheduler thread.
pub struct Scheduler {
    tx: Sender<EngineCmd>,
    view: Arc<RwLock<SharedView>>,
    handle: Mutex<Option<JoinHandle<()>>>,
}

impl Scheduler {
    pub fn start(
        cfg: Config,
        log: Arc<LogBook>,
        emit: EventCallback,
        notifier: Option<Arc<Notifier>>,
    ) -> Arc<Self> {
        let (tx, rx): (Sender<EngineCmd>, Receiver<EngineCmd>) = mpsc::channel();
        let view = Arc::new(RwLock::new(SharedView {
            config: cfg.clone(),
            snapshot: None,
        }));

        let view_bg = Arc::clone(&view);
        let emit_wrap: EventCallback = Arc::new(move |ev| {
            if let EngineEvent::Snapshot(ref payload) = ev {
                if let Ok(mut v) = view_bg.write() {
                    v.snapshot = Some(payload.clone());
                }
            }
            emit(ev);
        });

        let view_sync = Arc::clone(&view);
        let handle = thread::Builder::new()
            .name("gpt-keepgoing-engine".to_string())
            .spawn(move || {
                let _com = ComGuard::init();
                let mut core = EngineCore::new(cfg, default_app_dir(), log, emit_wrap, notifier);

                core.due_at = Instant::now() + Duration::from_millis(150);

                loop {
                    let wait = core
                        .due_at
                        .saturating_duration_since(Instant::now())
                        .min(Duration::from_millis(200));

                    match rx.recv_timeout(wait) {
                        Ok(cmd) => {
                            if !Self::apply_cmd(&mut core, &view_sync, cmd) {
                                break;
                            }
                            while let Ok(more) = rx.try_recv() {
                                if !Self::apply_cmd(&mut core, &view_sync, more) {
                                    return;
                                }
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }

                    if Instant::now() >= core.due_at {
                        core.cycle();
                        if let Ok(mut v) = view_sync.write() {
                            v.config = core.cfg.clone();
                            v.snapshot = core.last_payload.clone();
                        }
                    }
                }
            })
            .expect("failed to spawn engine thread");

        Arc::new(Self {
            tx,
            view,
            handle: Mutex::new(Some(handle)),
        })
    }

    fn apply_cmd(core: &mut EngineCore, view: &Arc<RwLock<SharedView>>, cmd: EngineCmd) -> bool {
        match cmd {
            EngineCmd::SetEnabled(enabled) => {
                core.set_enabled(enabled);
                let ev = if enabled { "toggle_on" } else { "toggle_off" };
                core.log.write("info", ev, log_fields!("enabled" => enabled));
            }
            EngineCmd::SetTarget { project, thread } => {
                core.set_target(&project, &thread);
                core.log.write(
                    "info",
                    "target_selected",
                    log_fields!("project" => project, "thread" => thread),
                );
            }
            EngineCmd::AddWatched { project, thread } => {
                core.add_watched(&project, &thread);
                core.log.write(
                    "info",
                    "watched_added",
                    log_fields!("project" => project, "thread" => thread),
                );
            }
            EngineCmd::RemoveWatched { thread } => {
                core.remove_watched(&thread);
                core.log.write(
                    "info",
                    "watched_removed",
                    log_fields!("thread" => thread),
                );
            }
            EngineCmd::ToggleWatched { thread, enabled } => {
                core.set_watched_enabled(&thread, enabled);
                core.log.write(
                    "info",
                    "watched_toggled",
                    log_fields!("thread" => thread, "enabled" => enabled),
                );
            }
            EngineCmd::SetFollow(follow) => {
                core.set_follow(follow);
                core.log
                    .write("info", "follow_changed", log_fields!("follow" => follow));
            }
            EngineCmd::SetAutostart(enabled) => {
                core.cfg.autostart = enabled;
                let _ = core.cfg.save_to(&core.cfg_dir);
                core.log
                    .write("info", "autostart_changed", log_fields!("enabled" => enabled));
            }
            EngineCmd::SetLanguage(lang) => {
                core.set_language(&lang);
                core.log.write(
                    "info",
                    "language_changed",
                    log_fields!("language" => core.cfg.language.clone()),
                );
            }
            EngineCmd::SetContinueText(text) => {
                core.set_continue_text(&text);
            }
            EngineCmd::SetUpdateManifestUrl(url) => {
                core.set_update_manifest_url(&url);
            }
            EngineCmd::ActNow => {
                core.request_act_now();
            }
            EngineCmd::ActThread { thread } => {
                core.request_act_thread(&thread);
            }
            EngineCmd::CheckNow => {
                core.request_check_now();
            }
            EngineCmd::CheckThread { thread } => {
                core.request_check_thread(&thread);
            }
            EngineCmd::Stop => return false,
        }
        if let Ok(mut v) = view.write() {
            v.config = core.cfg.clone();
        }
        true
    }

    pub fn view(&self) -> SharedView {
        self.view
            .read()
            .map(|v| v.clone())
            .unwrap_or(SharedView {
                config: Config::default(),
                snapshot: None,
            })
    }

    pub fn send(&self, cmd: EngineCmd) {
        if let Ok(mut v) = self.view.write() {
            match &cmd {
                EngineCmd::SetEnabled(en) => v.config.auto_resume = *en,
                EngineCmd::SetTarget { project, thread } => {
                    v.config.locked_project = project.clone();
                    v.config.locked_thread = thread.clone();
                    v.config.add_watched(project, thread);
                }
                EngineCmd::AddWatched { project, thread } => {
                    v.config.add_watched(project, thread);
                }
                EngineCmd::RemoveWatched { thread } => {
                    v.config.remove_watched(thread);
                }
                EngineCmd::ToggleWatched { thread, enabled } => {
                    v.config.set_watched_enabled(thread, *enabled);
                }
                EngineCmd::SetFollow(f) => v.config.follow_open_thread = *f,
                EngineCmd::SetAutostart(a) => v.config.autostart = *a,
                EngineCmd::SetLanguage(l) => {
                    let norm = i18n::normalize(l);
                    v.config.language = norm.to_string();
                    v.config.continue_text = i18n::continue_text(norm).to_string();
                }
                EngineCmd::SetContinueText(t) => v.config.continue_text = t.clone(),
                EngineCmd::SetUpdateManifestUrl(u) => v.config.update_manifest_url = u.trim().to_string(),
                _ => {}
            }
        }
        let _ = self.tx.send(cmd);
    }

    pub fn stop(&self) {
        let _ = self.tx.send(EngineCmd::Stop);
        if let Ok(mut guard) = self.handle.lock() {
            if let Some(h) = guard.take() {
                let _ = h.join();
            }
        }
    }
}
