//! 7-language internationalization table (zh-CN, en, ja, ko, de, fr, it).
//!
//! Language names are always written in their native script.

use once_cell::sync::Lazy;
use serde::Serialize;
use std::collections::HashMap;

pub const LANG_ORDER: &[&str] = &["en", "zh-CN", "ja", "ko", "de", "fr", "it"];
pub const DEFAULT_LANG: &str = "en";

#[derive(Debug, Clone, Serialize)]
pub struct LanguageInfo {
    pub code: &'static str,
    pub native_name: &'static str,
    pub continue_text: &'static str,
}

pub fn languages() -> Vec<LanguageInfo> {
    LANG_ORDER
        .iter()
        .map(|&code| LanguageInfo {
            code,
            native_name: native_name(code),
            continue_text: continue_text(code),
        })
        .collect()
}

pub fn native_name(code: &str) -> &'static str {
    match normalize(code) {
        "zh-CN" => "简体中文",
        "en" => "English",
        "ja" => "日本語",
        "ko" => "한국어",
        "de" => "Deutsch",
        "fr" => "Français",
        "it" => "Italiano",
        _ => "English",
    }
}

pub fn continue_text(code: &str) -> &'static str {
    match normalize(code) {
        "zh-CN" => "继续",
        "en" => "Continue",
        "ja" => "続けて",
        "ko" => "계속 진행해",
        "de" => "Weiter",
        "fr" => "Continue",
        "it" => "Continua",
        _ => "Continue",
    }
}

pub fn normalize(code: &str) -> &'static str {
    if code.is_empty() {
        return DEFAULT_LANG;
    }
    for &known in LANG_ORDER {
        if known.eq_ignore_ascii_case(code) {
            return known;
        }
    }
    let normalized = code.replace('_', "-");
    let base = normalized.split('-').next().unwrap_or("").to_lowercase();
    for &known in LANG_ORDER {
        let kb = known.split('-').next().unwrap_or("").to_lowercase();
        if kb == base {
            return known;
        }
    }
    DEFAULT_LANG
}

static STRINGS: Lazy<HashMap<&'static str, HashMap<&'static str, &'static str>>> = Lazy::new(|| {
    let mut root = HashMap::new();

    root.insert("en", HashMap::from([
        ("app_title", "GPT KeepGoing"),
        ("notify_needs_permission", "The conversation is waiting for permission approval"),
        ("notify_needs_reply", "The conversation is waiting for your reply"),
        ("notify_goal_blocked", "Goal blocked. Monitoring stopped. Check the conversation for the reason"),
        ("notify_goal_limited", "Goal limited. Check the conversation for the reason"),
        ("notify_goal_completed", "Goal completed. Monitoring stopped"),
        ("notify_halt_title", "Auto continue stopped"),
        ("notify_halt_body", "Still failing after {n} attempts: {detail}"),
        ("st_running", "Running"),
        ("st_paused", "Paused"),
        ("st_completed", "Completed"),
        ("st_blocked", "Blocked"),
        ("st_pending", "Pending"),
        ("st_missing", "Not found"),
        ("st_quota", "Quota exhausted"),
        ("st_needs_permission", "Waiting for permission"),
        ("st_needs_reply", "Waiting for your reply"),
        ("st_idle", "Idle"),
        ("st_app_missing", "Client not running"),
        ("st_locked_not_open", "Target conversation not open"),
        ("cont", "Continue"),
    ]));

    root.insert("zh-CN", HashMap::from([
        ("app_title", "自动续跑助手"),
        ("notify_needs_permission", "对话在等权限审批，请手动处理"),
        ("notify_needs_reply", "对话在等你回复，请手动处理"),
        ("notify_goal_blocked", "目标受阻，已停止监控。请在对话中查看受阻原因"),
        ("notify_goal_limited", "目标受限，请检查对话中的原因"),
        ("notify_goal_completed", "目标已完成，已停止监控"),
        ("notify_halt_title", "自动继续已停止"),
        ("notify_halt_body", "重试 {n} 次仍失败：{detail}"),
        ("st_running", "运行中"),
        ("st_paused", "已暂停"),
        ("st_completed", "已完成"),
        ("st_blocked", "受阻"),
        ("st_pending", "待检查"),
        ("st_missing", "未找到"),
        ("st_quota", "额度已用尽"),
        ("st_needs_permission", "需要你给权限"),
        ("st_needs_reply", "需要你回复"),
        ("st_idle", "空闲"),
        ("st_app_missing", "客户端未运行"),
        ("st_locked_not_open", "目标对话未打开"),
        ("cont", "继续"),
    ]));

    root.insert("ja", HashMap::from([
        ("app_title", "自動再開アシスタント"),
        ("notify_needs_permission", "会話が権限の許可待ちです。手動で対応してください"),
        ("notify_needs_reply", "会話が返信待ちです。手動で対応してください"),
        ("notify_goal_blocked", "目標が阻害されました。監視を停止しました。理由は会話で確認してください"),
        ("notify_goal_limited", "目標が制限されています。会話で理由を確認してください"),
        ("notify_goal_completed", "目標を達成しました。監視を停止しました"),
        ("notify_halt_title", "自動続行を停止しました"),
        ("notify_halt_body", "{n} 回試行しても失敗しました：{detail}"),
        ("st_running", "実行中"),
        ("st_paused", "一時停止"),
        ("st_completed", "達成"),
        ("st_blocked", "阻害"),
        ("st_pending", "確認待ち"),
        ("st_missing", "見つかりません"),
        ("st_quota", "利用上限に達しました"),
        ("st_needs_permission", "権限の許可待ち"),
        ("st_needs_reply", "返信待ち"),
        ("st_idle", "待機中"),
        ("st_app_missing", "クライアントが起動していません"),
        ("st_locked_not_open", "対象の会話が開かれていません"),
        ("cont", "続けて"),
    ]));

    root.insert("ko", HashMap::from([
        ("app_title", "자동 재개 도우미"),
        ("notify_needs_permission", "대화가 권한 승인을 기다립니다. 직접 처리하세요"),
        ("notify_needs_reply", "대화가 답변을 기다립니다. 직접 처리하세요"),
        ("notify_goal_blocked", "목표가 차단되었습니다. 감시를 중지했습니다. 대화에서 이유를 확인하세요"),
        ("notify_goal_limited", "목표가 제한되었습니다. 대화에서 이유를 확인하세요"),
        ("notify_goal_completed", "목표를 완료했습니다. 감시를 중지했습니다"),
        ("notify_halt_title", "자동 계속을 중지했습니다"),
        ("notify_halt_body", "{n}번 시도했지만 실패했습니다: {detail}"),
        ("st_running", "실행 중"),
        ("st_paused", "일시 중지"),
        ("st_completed", "완료됨"),
        ("st_blocked", "차단됨"),
        ("st_pending", "대기 중"),
        ("st_missing", "찾을 수 없음"),
        ("st_quota", "사용 한도 소진"),
        ("st_needs_permission", "권한 승인 대기"),
        ("st_needs_reply", "답변 대기"),
        ("st_idle", "대기"),
        ("st_app_missing", "클라이언트가 실행 중이 아님"),
        ("st_locked_not_open", "대상 대화가 열려 있지 않음"),
        ("cont", "계속 진행해"),
    ]));

    root.insert("de", HashMap::from([
        ("app_title", "Auto-Fortsetzen"),
        ("notify_needs_permission", "Das Gespräch wartet auf eine Berechtigung"),
        ("notify_needs_reply", "Das Gespräch wartet auf Ihre Antwort"),
        ("notify_goal_blocked", "Ziel blockiert. Überwachung beendet. Den Grund finden Sie im Gespräch"),
        ("notify_goal_limited", "Ziel begrenzt. Den Grund finden Sie im Gespräch"),
        ("notify_goal_completed", "Ziel abgeschlossen. Überwachung beendet"),
        ("notify_halt_title", "Automatisches Fortsetzen gestoppt"),
        ("notify_halt_body", "Nach {n} Versuchen weiterhin fehlgeschlagen: {detail}"),
        ("st_running", "Läuft"),
        ("st_paused", "Pausiert"),
        ("st_completed", "Abgeschlossen"),
        ("st_blocked", "Blockiert"),
        ("st_pending", "Ausstehend"),
        ("st_missing", "Nicht gefunden"),
        ("st_quota", "Kontingent erschöpft"),
        ("st_needs_permission", "Wartet auf Berechtigung"),
        ("st_needs_reply", "Wartet auf Ihre Antwort"),
        ("st_idle", "Leerlauf"),
        ("st_app_missing", "Client läuft nicht"),
        ("st_locked_not_open", "Zielgespräch nicht geöffnet"),
        ("cont", "Weiter"),
    ]));

    root.insert("fr", HashMap::from([
        ("app_title", "Reprise automatique"),
        ("notify_needs_permission", "La conversation attend une autorisation"),
        ("notify_needs_reply", "La conversation attend votre réponse"),
        ("notify_goal_blocked", "Objectif bloqué. Surveillance arrêtée. Voir la conversation pour la raison"),
        ("notify_goal_limited", "Objectif limité. Voir la conversation pour la raison"),
        ("notify_goal_completed", "Objectif terminé. Surveillance arrêtée"),
        ("notify_halt_title", "Reprise automatique arrêtée"),
        ("notify_halt_body", "Toujours en échec après {n} tentatives : {detail}"),
        ("st_running", "En cours"),
        ("st_paused", "En pause"),
        ("st_completed", "Terminé"),
        ("st_blocked", "Bloqué"),
        ("st_pending", "En attente"),
        ("st_missing", "Introuvable"),
        ("st_quota", "Quota épuisé"),
        ("st_needs_permission", "En attente d'autorisation"),
        ("st_needs_reply", "En attente de votre réponse"),
        ("st_idle", "Inactif"),
        ("st_app_missing", "Client non démarré"),
        ("st_locked_not_open", "Conversation cible non ouverte"),
        ("cont", "Continue"),
    ]));

    root.insert("it", HashMap::from([
        ("app_title", "Ripresa automatica"),
        ("notify_needs_permission", "La conversazione attende un'autorizzazione"),
        ("notify_needs_reply", "La conversazione attende la tua risposta"),
        ("notify_goal_blocked", "Obiettivo bloccato. Monitoraggio interrotto. Vedi la conversazione per il motivo"),
        ("notify_goal_limited", "Obiettivo limitato. Vedi la conversazione per il motivo"),
        ("notify_goal_completed", "Obiettivo completato. Monitoraggio interrotto"),
        ("notify_halt_title", "Ripresa automatica fermata"),
        ("notify_halt_body", "Ancora in errore dopo {n} tentativi: {detail}"),
        ("st_running", "In esecuzione"),
        ("st_paused", "In pausa"),
        ("st_completed", "Completato"),
        ("st_blocked", "Bloccato"),
        ("st_pending", "In attesa"),
        ("st_missing", "Non trovato"),
        ("st_quota", "Quota esaurita"),
        ("st_needs_permission", "In attesa di autorizzazione"),
        ("st_needs_reply", "In attesa della tua risposta"),
        ("st_idle", "Inattivo"),
        ("st_app_missing", "Client non avviato"),
        ("st_locked_not_open", "Conversazione di destinazione non aperta"),
        ("cont", "Continua"),
    ]));

    root
});

pub fn t(lang: &str, key: &str) -> String {
    let code = normalize(lang);
    STRINGS
        .get(code)
        .and_then(|table| table.get(key))
        .or_else(|| STRINGS.get(DEFAULT_LANG).and_then(|table| table.get(key)))
        .copied()
        .unwrap_or(key)
        .to_string()
}

pub fn t_halt_body(lang: &str, n: u32, detail: &str) -> String {
    t(lang, "notify_halt_body")
        .replace("{n}", &n.to_string())
        .replace("{detail}", detail)
}

pub fn state_text(lang: &str, code: &str) -> String {
    let key = match code {
        "running" => "st_running",
        "paused" => "st_paused",
        "completed" => "st_completed",
        "blocked" => "st_blocked",
        "pending" => "st_pending",
        "missing" => "st_missing",
        "quota_exhausted" => "st_quota",
        "needs_permission" => "st_needs_permission",
        "needs_reply" => "st_needs_reply",
        "idle" => "st_idle",
        "app_missing" => "st_app_missing",
        "locked_thread_missing" | "locked_thread_not_open" => "st_locked_not_open",
        _ => return code.to_string(),
    };
    t(lang, key)
}
