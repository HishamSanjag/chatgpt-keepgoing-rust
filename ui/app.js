// GPT KeepGoing — Multi-Conversation Frontend Controller (Tauri v2, zero external dependencies)

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const STRINGS = {
  "en": {
    app_title: "GPT KeepGoing",
    lbl_settings: "Settings",
    lbl_followed: "Followed conversations",
    lbl_continue_text: "Continuation message",
    btn_refresh: "Refresh",
    btn_add_current: "+ Add current",
    btn_add: "+ Add",
    btn_check: "Check",
    btn_continue: "Continue",
    btn_pause: "Pause",
    btn_resume: "Enable",
    btn_remove: "Remove",
    lbl_status: "Status",
    lbl_quota: "Limit reset",
    lbl_balance: "Remaining quota",
    lbl_five_hour: "5-hour",
    lbl_weekly: "Weekly",
    lbl_log: "Last 20 log lines",
    chk_auto: "Auto continue",
    chk_follow: "Follow the conversation that is open",
    chk_autostart: "Start with Windows",
    btn_act_now: "Continue now",
    btn_check_now: "Check now",
    btn_open_logs: "Open log folder",
    lbl_updates: "Updates",
    btn_check_updates: "Check for updates",
    btn_download_update: "Download update",
    btn_install_update: "Install & restart",
    btn_open_updates: "Open downloads",
    upd_checking: "Checking for updates…",
    upd_up_to_date: "Up to date (v{ver}).",
    upd_available: "Update available: v{ver}.",
    upd_downloading: "Downloading and verifying SHA-256…",
    upd_installing: "Installing update and restarting…",
    upd_downloaded: "Saved to {path} (SHA-256 verified).",
    upd_downloaded_unverified: "Saved to {path} (no checksum provided).",
    upd_feed_placeholder: "Optional public latest.json URL (HTTPS)",
    hint_locked_not_open: "Active tab is “{open}”. Watching {n} conversation(s).",
    hint_no_threads: "No conversations found in the sidebar. It may be collapsed.",
    hint_need_read: "The current conversation has not been read yet. Try again shortly.",
    empty_watched: "No conversations followed yet. Pick one above or click “+ Add current”.",
    word_on: "Active",
    word_off: "Off",
    badge_open: "Open",
    checked_at: "Checked {time}",
    never_checked: "Not checked yet",
    confirm_title: "Enable auto continue?",
    confirm_body: "Once enabled, this app monitors your followed conversations every minute.\n\nThe ChatGPT client does not refresh its quota by itself, so when checking multiple chats or refreshing at reset time, the app brings the window to the front and switches conversations.\n\nThis interrupts what you are doing and changes the active conversation.",
    confirm_ok: "I understand, enable",
    confirm_cancel: "Cancel",
    bal_unknown: "No quota data yet",
    bal_pending: "percentage pending",
    reset_unknown: "No reset time from the client",
    lbl_goal: "Goal",
    gm_none: "No goal",
    gm_active: "In progress",
    gm_paused: "Paused",
    gm_blocked: "Blocked",
    gm_completed: "Completed",
    gm_limited: "Limited",
    gm_quota: "Waiting for quota",
    bal_window_reset: "Reset time passed, waiting for new data",
    bal_reset_at: "resets {time}",
    bal_data_time: "Data at {time} ({ago})",
    bal_remaining: "{pct}% left",
    ago_now: "just now",
    ago_minutes: "{n} min ago",
    ago_hours: "{n} h ago",
    ago_days: "{n} d ago",
    st_running: "Running",
    st_paused: "Paused",
    st_completed: "Completed",
    st_blocked: "Blocked",
    st_pending: "Pending",
    st_missing: "Not found",
    st_quota: "Quota exhausted",
    st_needs_permission: "Waiting for permission",
    st_needs_reply: "Waiting for your reply",
    st_idle: "Idle",
    st_app_missing: "Client not running",
    st_locked_not_open: "Target conversation not open",
    ph_off: "Off",
    ph_monitor: "Monitoring",
    ph_wait_reset: "Waiting for the limit to reset",
    ph_wait_unknown: "Waiting for quota (no reset time)",
    ph_refresh: "Forcing a refresh",
    ph_act: "Sending continuation",
    ph_cooldown: "Observing after the action",
    ph_needs_human: "Needs your attention",
    ph_app_missing: "Waiting for the client",
    ph_locked_not_open: "Target conversation not open",
    pick_placeholder: "Select a conversation from ChatGPT sidebar…",
  },
  "zh-CN": {
    app_title: "自动续跑助手",
    lbl_settings: "设置",
    lbl_followed: "已关注的对话",
    lbl_continue_text: "续跑发送内容",
    btn_refresh: "刷新",
    btn_add_current: "+ 添加当前",
    btn_add: "+ 添加",
    btn_check: "检查",
    btn_continue: "续跑",
    btn_pause: "暂停",
    btn_resume: "启用",
    btn_remove: "移除",
    lbl_status: "当前状态",
    lbl_quota: "额度重置",
    lbl_balance: "额度余额",
    lbl_five_hour: "5 小时",
    lbl_weekly: "每周",
    lbl_log: "最近 20 条日志",
    chk_auto: "自动继续",
    chk_follow: "跟随当前打开的对话",
    chk_autostart: "开机自启",
    btn_act_now: "立即续跑",
    btn_check_now: "立即检查",
    btn_open_logs: "打开日志目录",
    lbl_updates: "更新",
    btn_check_updates: "检查更新",
    btn_download_update: "下载更新",
    btn_install_update: "安装并重启",
    btn_open_updates: "打开下载目录",
    upd_checking: "正在检查更新…",
    upd_up_to_date: "已是最新版本（v{ver}）。",
    upd_available: "发现新版本：v{ver}。",
    upd_downloading: "正在下载并校验 SHA-256…",
    upd_installing: "正在安装更新并重启…",
    upd_downloaded: "已保存至 {path}（SHA-256 已校验）。",
    upd_downloaded_unverified: "已保存至 {path}（未提供校验和）。",
    upd_feed_placeholder: "可选的公开 latest.json 地址（HTTPS）",
    hint_locked_not_open: "当前打开的是「{open}」，正在关注 {n} 个对话。",
    hint_no_threads: "侧边栏没有读到会话，可能被折叠了。",
    hint_need_read: "还没读到当前对话，稍后再试。",
    empty_watched: "尚未关注任何对话。请在上方选择或点击「+ 添加当前」。",
    word_on: "已开启",
    word_off: "已关闭",
    badge_open: "当前打开",
    checked_at: "检查于 {time}",
    never_checked: "尚未检查",
    confirm_title: "开启自动继续？",
    confirm_body: "开启后，本应用会按轮询周期检查所有已关注的对话。\n\nChatGPT 客户端不会自己刷新额度，切换多个对话或在重置时刻刷新时，应用必须把窗口拉到前台并切换对话。\n\n这一步会打断你的操作并切换当前打开的对话。",
    confirm_ok: "我已知晓，开启",
    confirm_cancel: "取消",
    bal_unknown: "暂无余额数据",
    bal_pending: "百分比待更新",
    reset_unknown: "客户端未给出重置时间",
    lbl_goal: "目标",
    gm_none: "无目标",
    gm_active: "进行中",
    gm_paused: "已暂停",
    gm_blocked: "受阻",
    gm_completed: "已完成",
    gm_limited: "受限",
    gm_quota: "等额度恢复",
    bal_window_reset: "已过重置时间，等待新数据",
    bal_reset_at: "重置 {time}",
    bal_data_time: "数据时间 {time}（{ago}）",
    bal_remaining: "剩余 {pct}%",
    ago_now: "刚刚",
    ago_minutes: "{n} 分钟前",
    ago_hours: "{n} 小时前",
    ago_days: "{n} 天前",
    st_running: "运行中",
    st_paused: "已暂停",
    st_completed: "已完成",
    st_blocked: "受阻",
    st_pending: "待检查",
    st_missing: "未找到",
    st_quota: "额度已用尽",
    st_needs_permission: "需要你给权限",
    st_needs_reply: "需要你回复",
    st_idle: "空闲",
    st_app_missing: "客户端未运行",
    st_locked_not_open: "目标对话未打开",
    ph_off: "未开启",
    ph_monitor: "监控中",
    ph_wait_reset: "等待额度重置",
    ph_wait_unknown: "等待额度恢复（无重置时间）",
    ph_refresh: "正在强制刷新",
    ph_act: "正在执行继续",
    ph_cooldown: "执行后观察",
    ph_needs_human: "需要你处理",
    ph_app_missing: "等待客户端启动",
    ph_locked_not_open: "目标对话未打开",
    pick_placeholder: "从侧边栏选择一个对话…",
  },
  "ja": {
    app_title: "自動再開アシスタント",
    lbl_settings: "設定",
    lbl_followed: "監視中の会話",
    lbl_continue_text: "続行メッセージ",
    btn_refresh: "更新",
    btn_add_current: "+ 現在を追加",
    btn_add: "+ 追加",
    btn_check: "確認",
    btn_continue: "続行",
    btn_pause: "一時停止",
    btn_resume: "有効化",
    btn_remove: "削除",
    lbl_status: "現在の状態",
    lbl_quota: "利用上限のリセット",
    lbl_balance: "残り利用量",
    lbl_five_hour: "5 時間",
    lbl_weekly: "週間",
    lbl_log: "最新 20 件のログ",
    chk_auto: "自動続行",
    chk_follow: "開いている会話に追従する",
    chk_autostart: "Windows 起動時に開始",
    btn_act_now: "今すぐ続行",
    btn_check_now: "今すぐ確認",
    btn_open_logs: "ログフォルダーを開く",
    lbl_updates: "アップデート",
    btn_check_updates: "更新を確認",
    btn_download_update: "更新をダウンロード",
    btn_install_update: "インストールして再起動",
    btn_open_updates: "フォルダーを開く",
    upd_checking: "更新を確認中…",
    upd_up_to_date: "最新バージョンです（v{ver}）。",
    upd_available: "新しいバージョンがあります：v{ver}。",
    upd_downloading: "ダウンロードと SHA-256 検証中…",
    upd_installing: "更新をインストールして再起動中…",
    upd_downloaded: "保存完了：{path}（SHA-256 検証済）。",
    upd_downloaded_unverified: "保存完了：{path}（チェックサムなし）。",
    upd_feed_placeholder: "公開 latest.json URL（任意・HTTPS）",
    hint_locked_not_open: "現在表示中: 「{open}」。{n} 件の会話を監視中。",
    hint_no_threads: "サイドバーから会話を読み取れませんでした。折りたたまれている可能性があります。",
    hint_need_read: "現在の会話をまだ読み取れていません。少し後で再試行してください。",
    empty_watched: "監視中の会話はありません。上から選択するか「+ 現在を追加」を押してください。",
    word_on: "オン",
    word_off: "オフ",
    badge_open: "表示中",
    checked_at: "確認: {time}",
    never_checked: "未確認",
    confirm_title: "自動続行を有効にしますか？",
    confirm_body: "有効にすると、監視中の会話を定期的に確認します。\n\n複数の会話の確認やリセット時の更新ではウィンドウを前面に出し、会話を切り替えます。",
    confirm_ok: "理解しました、有効にする",
    confirm_cancel: "キャンセル",
    bal_unknown: "利用量データがありません",
    bal_pending: "割合は更新待ち",
    reset_unknown: "クライアントがリセット時刻を示していません",
    lbl_goal: "目標",
    gm_none: "目標なし",
    gm_active: "進行中",
    gm_paused: "一時停止",
    gm_blocked: "阻害",
    gm_completed: "達成",
    gm_limited: "制限中",
    gm_quota: "利用量の回復待ち",
    bal_window_reset: "リセット時刻を過ぎました。新しいデータを待っています",
    bal_reset_at: "リセット {time}",
    bal_data_time: "データ時刻 {time}（{ago}）",
    bal_remaining: "残り {pct}%",
    ago_now: "たった今",
    ago_minutes: "{n} 分前",
    ago_hours: "{n} 時間前",
    ago_days: "{n} 日前",
    st_running: "実行中",
    st_paused: "一時停止",
    st_completed: "達成",
    st_blocked: "阻害",
    st_pending: "確認待ち",
    st_missing: "見つかりません",
    st_quota: "利用上限に達しました",
    st_needs_permission: "権限の許可待ち",
    st_needs_reply: "返信待ち",
    st_idle: "待機中",
    st_app_missing: "クライアントが起動していません",
    st_locked_not_open: "対象の会話が開かれていません",
    ph_off: "無効",
    ph_monitor: "監視中",
    ph_wait_reset: "利用上限のリセット待ち",
    ph_wait_unknown: "利用量の回復待ち（リセット時刻なし）",
    ph_refresh: "強制更新中",
    ph_act: "続行を送信中",
    ph_cooldown: "実行後の確認中",
    ph_needs_human: "対応が必要です",
    ph_app_missing: "クライアントの起動待ち",
    ph_locked_not_open: "対象の会話が開かれていません",
    pick_placeholder: "サイドバーから会話を選択…",
  },
  "ko": {
    app_title: "자동 재개 도우미",
    lbl_settings: "설정",
    lbl_followed: "모니터링 중인 대화",
    lbl_continue_text: "계속 메시지",
    btn_refresh: "새로 고침",
    btn_add_current: "+ 현재 추가",
    btn_add: "+ 추가",
    btn_check: "확인",
    btn_continue: "계속",
    btn_pause: "일시 중지",
    btn_resume: "활성화",
    btn_remove: "삭제",
    lbl_status: "현재 상태",
    lbl_quota: "사용 한도 초기화",
    lbl_balance: "남은 사용량",
    lbl_five_hour: "5시간",
    lbl_weekly: "주간",
    lbl_log: "최근 20개 로그",
    chk_auto: "자동 계속",
    chk_follow: "열려 있는 대화 따라가기",
    chk_autostart: "Windows 시작 시 실행",
    btn_act_now: "지금 계속",
    btn_check_now: "지금 확인",
    btn_open_logs: "로그 폴더 열기",
    lbl_updates: "업데이트",
    btn_check_updates: "업데이트 확인",
    btn_download_update: "업데이트 다운로드",
    btn_install_update: "설치 및 재시작",
    btn_open_updates: "다운로드 폴더 열기",
    upd_checking: "업데이트 확인 중…",
    upd_up_to_date: "최신 버전입니다 (v{ver}).",
    upd_available: "새 버전 사용 가능: v{ver}.",
    upd_downloading: "다운로드 및 SHA-256 검증 중…",
    upd_installing: "업데이트 설치 및 재시작 중…",
    upd_downloaded: "저장됨: {path} (SHA-256 검증 완료).",
    upd_downloaded_unverified: "저장됨: {path} (체크섬 없음).",
    upd_feed_placeholder: "선택 사항: 공개 latest.json URL (HTTPS)",
    hint_locked_not_open: "현재 열린 대화: “{open}”. {n}개 대화 모니터링 중.",
    hint_no_threads: "사이드바에서 대화를 읽지 못했습니다. 접혀 있을 수 있습니다.",
    hint_need_read: "아직 현재 대화를 읽지 못했습니다. 잠시 후 다시 시도하세요.",
    empty_watched: "모니터링 중인 대화가 없습니다. 위에서 선택하거나 “+ 현재 추가”를 누르세요.",
    word_on: "켜기",
    word_off: "끄기",
    badge_open: "열림",
    checked_at: "확인: {time}",
    never_checked: "아직 확인 안 됨",
    confirm_title: "자동 계속을 켤까요?",
    confirm_body: "켜면 모니터링 중인 대화를 주기적으로 확인합니다.\n\n여러 대화를 확인하거나 초기화 시각에 새로 고칠 때 창을 앞으로 가져오고 대화를 전환합니다.",
    confirm_ok: "이해했습니다, 켜기",
    confirm_cancel: "취소",
    bal_unknown: "사용량 데이터가 없습니다",
    bal_pending: "비율 갱신 대기",
    reset_unknown: "클라이언트가 초기화 시각을 주지 않음",
    lbl_goal: "목표",
    gm_none: "목표 없음",
    gm_active: "진행 중",
    gm_paused: "일시 중지",
    gm_blocked: "차단됨",
    gm_completed: "완료됨",
    gm_limited: "제한됨",
    gm_quota: "사용량 회복 대기",
    bal_window_reset: "초기화 시각이 지났습니다. 새 데이터를 기다리는 중",
    bal_reset_at: "초기화 {time}",
    bal_data_time: "데이터 시각 {time} ({ago})",
    bal_remaining: "남음 {pct}%",
    ago_now: "방금",
    ago_minutes: "{n}분 전",
    ago_hours: "{n}시간 전",
    ago_days: "{n}일 전",
    st_running: "실행 중",
    st_paused: "일시 중지",
    st_completed: "완료됨",
    st_blocked: "차단됨",
    st_pending: "대기 중",
    st_missing: "찾을 수 없음",
    st_quota: "사용 한도 소진",
    st_needs_permission: "권한 승인 대기",
    st_needs_reply: "답변 대기",
    st_idle: "대기",
    st_app_missing: "클라이언트가 실행 중이 아님",
    st_locked_not_open: "대상 대화가 열려 있지 않음",
    ph_off: "꺼짐",
    ph_monitor: "감시 중",
    ph_wait_reset: "한도 초기화 대기",
    ph_wait_unknown: "사용량 회복 대기(초기화 시각 없음)",
    ph_refresh: "강제 새로 고침 중",
    ph_act: "계속 보내는 중",
    ph_cooldown: "실행 후 확인 중",
    ph_needs_human: "직접 조치가 필요합니다",
    ph_app_missing: "클라이언트 시작 대기",
    ph_locked_not_open: "대상 대화가 열려 있지 않음",
    pick_placeholder: "사이드바에서 대화를 선택…",
  },
  "de": {
    app_title: "Auto-Fortsetzen",
    lbl_settings: "Einstellungen",
    lbl_followed: "Verfolgte Gespräche",
    lbl_continue_text: "Fortsetzungsnachricht",
    btn_refresh: "Aktualisieren",
    btn_add_current: "+ Aktuelles",
    btn_add: "+ Hinzufügen",
    btn_check: "Prüfen",
    btn_continue: "Weiter",
    btn_pause: "Pausieren",
    btn_resume: "Aktivieren",
    btn_remove: "Entfernen",
    lbl_status: "Status",
    lbl_quota: "Zurücksetzen des Limits",
    lbl_balance: "Restkontingent",
    lbl_five_hour: "5 Stunden",
    lbl_weekly: "Wöchentlich",
    lbl_log: "Letzte 20 Protokollzeilen",
    chk_auto: "Automatisch fortsetzen",
    chk_follow: "Dem geöffneten Gespräch folgen",
    chk_autostart: "Mit Windows starten",
    btn_act_now: "Jetzt fortsetzen",
    btn_check_now: "Jetzt prüfen",
    btn_open_logs: "Protokollordner öffnen",
    lbl_updates: "Updates",
    btn_check_updates: "Nach Updates suchen",
    btn_download_update: "Update herunterladen",
    btn_install_update: "Installieren & neu starten",
    btn_open_updates: "Downloads öffnen",
    upd_checking: "Suche nach Updates…",
    upd_up_to_date: "Aktuell (v{ver}).",
    upd_available: "Update verfügbar: v{ver}.",
    upd_downloading: "Lade herunter und prüfe SHA-256…",
    upd_installing: "Update wird installiert und neu gestartet…",
    upd_downloaded: "Gespeichert unter {path} (SHA-256 geprüft).",
    upd_downloaded_unverified: "Gespeichert unter {path} (keine Prüfsumme).",
    upd_feed_placeholder: "Optionale öffentliche latest.json-URL (HTTPS)",
    hint_locked_not_open: "Offen: „{open}“. {n} Gespräch(e) überwacht.",
    hint_no_threads: "In der Seitenleiste wurden keine Gespräche gefunden. Sie ist vielleicht eingeklappt.",
    hint_need_read: "Das aktuelle Gespräch wurde noch nicht gelesen. Bitte gleich erneut versuchen.",
    empty_watched: "Keine verfolgten Gespräche. Oben auswählen oder „+ Aktuelles“ klicken.",
    word_on: "An",
    word_off: "Aus",
    badge_open: "Offen",
    checked_at: "Geprüft {time}",
    never_checked: "Noch nicht geprüft",
    confirm_title: "Automatisches Fortsetzen aktivieren?",
    confirm_body: "Nach dem Aktivieren werden alle verfolgten Gespräche regelmäßig geprüft.\n\nBeim Wechseln mehrerer Gespräche oder beim Reset bringt die App das Fenster in den Vordergrund.",
    confirm_ok: "Verstanden, aktivieren",
    confirm_cancel: "Abbrechen",
    bal_unknown: "Noch keine Kontingentdaten",
    bal_pending: "Prozent ausstehend",
    reset_unknown: "Keine Reset-Zeit vom Client",
    lbl_goal: "Ziel",
    gm_none: "Kein Ziel",
    gm_active: "Läuft",
    gm_paused: "Pausiert",
    gm_blocked: "Blockiert",
    gm_completed: "Abgeschlossen",
    gm_limited: "Begrenzt",
    gm_quota: "Warte auf Kontingent",
    bal_window_reset: "Reset-Zeit überschritten, warte auf neue Daten",
    bal_reset_at: "Reset {time}",
    bal_data_time: "Daten von {time} ({ago})",
    bal_remaining: "{pct}% übrig",
    ago_now: "gerade eben",
    ago_minutes: "vor {n} Min.",
    ago_hours: "vor {n} Std.",
    ago_days: "vor {n} Tagen",
    st_running: "Läuft",
    st_paused: "Pausiert",
    st_completed: "Abgeschlossen",
    st_blocked: "Blockiert",
    st_pending: "Ausstehend",
    st_missing: "Nicht gefunden",
    st_quota: "Kontingent erschöpft",
    st_needs_permission: "Wartet auf Berechtigung",
    st_needs_reply: "Wartet auf Ihre Antwort",
    st_idle: "Leerlauf",
    st_app_missing: "Client läuft nicht",
    st_locked_not_open: "Zielgespräch nicht geöffnet",
    ph_off: "Aus",
    ph_monitor: "Überwachung",
    ph_wait_reset: "Warte auf Limit-Reset",
    ph_wait_unknown: "Warte auf Kontingent (keine Reset-Zeit)",
    ph_refresh: "Erzwinge Aktualisierung",
    ph_act: "Sende Fortsetzung",
    ph_cooldown: "Beobachte nach der Aktion",
    ph_needs_human: "Ihre Aufmerksamkeit nötig",
    ph_app_missing: "Warte auf den Client",
    ph_locked_not_open: "Zielgespräch nicht geöffnet",
    pick_placeholder: "Gespräch aus der Seitenleiste wählen…",
  },
  "fr": {
    app_title: "Reprise automatique",
    lbl_settings: "Paramètres",
    lbl_followed: "Conversations suivies",
    lbl_continue_text: "Message de reprise",
    btn_refresh: "Actualiser",
    btn_add_current: "+ Actuelle",
    btn_add: "+ Ajouter",
    btn_check: "Vérifier",
    btn_continue: "Reprendre",
    btn_pause: "Pause",
    btn_resume: "Activer",
    btn_remove: "Retirer",
    lbl_status: "État",
    lbl_quota: "Réinitialisation du quota",
    lbl_balance: "Quota restant",
    lbl_five_hour: "5 heures",
    lbl_weekly: "Hebdomadaire",
    lbl_log: "20 dernières lignes de journal",
    chk_auto: "Reprise automatique",
    chk_follow: "Suivre la conversation ouverte",
    chk_autostart: "Démarrer avec Windows",
    btn_act_now: "Reprendre maintenant",
    btn_check_now: "Vérifier maintenant",
    btn_open_logs: "Ouvrir le dossier des journaux",
    lbl_updates: "Mises à jour",
    btn_check_updates: "Vérifier les mises à jour",
    btn_download_update: "Télécharger la mise à jour",
    btn_install_update: "Installer et redémarrer",
    btn_open_updates: "Ouvrir les téléchargements",
    upd_checking: "Vérification des mises à jour…",
    upd_up_to_date: "À jour (v{ver}).",
    upd_available: "Mise à jour disponible : v{ver}.",
    upd_downloading: "Téléchargement et vérification SHA-256…",
    upd_installing: "Installation et redémarrage…",
    upd_downloaded: "Enregistré dans {path} (SHA-256 vérifié).",
    upd_downloaded_unverified: "Enregistré dans {path} (sans somme de contrôle).",
    upd_feed_placeholder: "URL publique latest.json optionnelle (HTTPS)",
    hint_locked_not_open: "Ouverte : « {open} ». {n} conversation(s) suivie(s).",
    hint_no_threads: "Aucune conversation trouvée dans la barre latérale. Elle est peut-être repliée.",
    hint_need_read: "La conversation actuelle n'a pas encore été lue. Réessayez dans un instant.",
    empty_watched: "Aucune conversation suivie. Sélectionnez-en une ci-dessus ou cliquez sur « + Actuelle ».",
    word_on: "Activé",
    word_off: "Désactivé",
    badge_open: "Ouverte",
    checked_at: "Vérifiée à {time}",
    never_checked: "Non vérifiée",
    confirm_title: "Activer la reprise automatique ?",
    confirm_body: "Une fois activée, l'application surveille vos conversations suivies régulièrement.\n\nLors du changement de conversation ou du rafraîchissement, la fenêtre est placée au premier plan.",
    confirm_ok: "J'ai compris, activer",
    confirm_cancel: "Annuler",
    bal_unknown: "Pas encore de données de quota",
    bal_pending: "pourcentage en attente",
    reset_unknown: "Aucune heure de réinitialisation fournie",
    lbl_goal: "Objectif",
    gm_none: "Aucun objectif",
    gm_active: "En cours",
    gm_paused: "En pause",
    gm_blocked: "Bloqué",
    gm_completed: "Terminé",
    gm_limited: "Limité",
    gm_quota: "Attente du quota",
    bal_window_reset: "Heure de réinitialisation passée, en attente de nouvelles données",
    bal_reset_at: "réinit. {time}",
    bal_data_time: "Données de {time} ({ago})",
    bal_remaining: "{pct}% restant",
    ago_now: "à l'instant",
    ago_minutes: "il y a {n} min",
    ago_hours: "il y a {n} h",
    ago_days: "il y a {n} j",
    st_running: "En cours",
    st_paused: "En pause",
    st_completed: "Terminé",
    st_blocked: "Bloqué",
    st_pending: "En attente",
    st_missing: "Introuvable",
    st_quota: "Quota épuisé",
    st_needs_permission: "En attente d'autorisation",
    st_needs_reply: "En attente de votre réponse",
    st_idle: "Inactif",
    st_app_missing: "Client non démarré",
    st_locked_not_open: "Conversation cible non ouverte",
    ph_off: "Désactivé",
    ph_monitor: "Surveillance",
    ph_wait_reset: "Attente de la réinitialisation",
    ph_wait_unknown: "Attente du quota (pas d'heure)",
    ph_refresh: "Rafraîchissement forcé",
    ph_act: "Envoi de la reprise",
    ph_cooldown: "Observation après l'action",
    ph_needs_human: "Nécessite votre intervention",
    ph_app_missing: "Attente du client",
    ph_locked_not_open: "Conversation cible non ouverte",
    pick_placeholder: "Sélectionner une conversation…",
  },
  "it": {
    app_title: "Ripresa automatica",
    lbl_settings: "Impostazioni",
    lbl_followed: "Conversazioni seguite",
    lbl_continue_text: "Messaggio di ripresa",
    btn_refresh: "Aggiorna",
    btn_add_current: "+ Attuale",
    btn_add: "+ Aggiungi",
    btn_check: "Controlla",
    btn_continue: "Riprendi",
    btn_pause: "Pausa",
    btn_resume: "Attiva",
    btn_remove: "Rimuovi",
    lbl_status: "Stato",
    lbl_quota: "Azzeramento del limite",
    lbl_balance: "Quota residua",
    lbl_five_hour: "5 ore",
    lbl_weekly: "Settimanale",
    lbl_log: "Ultime 20 righe di log",
    chk_auto: "Ripresa automatica",
    chk_follow: "Segui la conversazione aperta",
    chk_autostart: "Avvia con Windows",
    btn_act_now: "Riprendi ora",
    btn_check_now: "Controlla ora",
    btn_open_logs: "Apri cartella log",
    lbl_updates: "Aggiornamenti",
    btn_check_updates: "Controlla aggiornamenti",
    btn_download_update: "Scarica aggiornamento",
    btn_install_update: "Installa e riavvia",
    btn_open_updates: "Apri download",
    upd_checking: "Controllo aggiornamenti…",
    upd_up_to_date: "Aggiornato (v{ver}).",
    upd_available: "Aggiornamento disponibile: v{ver}.",
    upd_downloading: "Download e verifica SHA-256…",
    upd_installing: "Installazione e riavvio…",
    upd_downloaded: "Salvato in {path} (SHA-256 verificato).",
    upd_downloaded_unverified: "Salvato in {path} (nessun checksum).",
    upd_feed_placeholder: "URL pubblico latest.json opzionale (HTTPS)",
    hint_locked_not_open: "Aperta: «{open}». {n} conversazione/i seguita/e.",
    hint_no_threads: "Nessuna conversazione trovata nella barra laterale. Potrebbe essere compressa.",
    hint_need_read: "La conversazione attuale non è ancora stata letta. Riprova tra poco.",
    empty_watched: "Nessuna conversazione seguita. Selezionane una sopra o clicca “+ Attuale”.",
    word_on: "Attivo",
    word_off: "Spento",
    badge_open: "Aperta",
    checked_at: "Controllata {time}",
    never_checked: "Mai controllata",
    confirm_title: "Attivare la ripresa automatica?",
    confirm_body: "Una volta attiva, l'app monitora le conversazioni seguite periodicamente.\n\nPer controllare più conversazioni o aggiornare la quota, la finestra viene portata in primo piano.",
    confirm_ok: "Ho capito, attiva",
    confirm_cancel: "Annulla",
    bal_unknown: "Nessun dato sulla quota",
    bal_pending: "percentuale in attesa",
    reset_unknown: "Nessun orario di azzeramento dal client",
    lbl_goal: "Obiettivo",
    gm_none: "Nessun obiettivo",
    gm_active: "In corso",
    gm_paused: "In pausa",
    gm_blocked: "Bloccato",
    gm_completed: "Completato",
    gm_limited: "Limitato",
    gm_quota: "In attesa della quota",
    bal_window_reset: "Ora di azzeramento superata, in attesa di nuovi dati",
    bal_reset_at: "azzeramento {time}",
    bal_data_time: "Dati delle {time} ({ago})",
    bal_remaining: "{pct}% rimasto",
    ago_now: "adesso",
    ago_minutes: "{n} min fa",
    ago_hours: "{n} h fa",
    ago_days: "{n} g fa",
    st_running: "In esecuzione",
    st_paused: "In pausa",
    st_completed: "Completato",
    st_blocked: "Bloccato",
    st_pending: "In attesa",
    st_missing: "Non trovato",
    st_quota: "Quota esaurita",
    st_needs_permission: "In attesa di autorizzazione",
    st_needs_reply: "In attesa della tua risposta",
    st_idle: "Inattivo",
    st_app_missing: "Client non avviato",
    st_locked_not_open: "Conversazione di destinazione non aperta",
    ph_off: "Spento",
    ph_monitor: "Monitoraggio",
    ph_wait_reset: "Attesa dell'azzeramento",
    ph_wait_unknown: "Attesa della quota (nessun orario)",
    ph_refresh: "Aggiornamento forzato",
    ph_act: "Invio della ripresa",
    ph_cooldown: "Osservazione dopo l'azione",
    ph_needs_human: "Richiede il tuo intervento",
    ph_app_missing: "Attesa del client",
    ph_locked_not_open: "Conversazione di destinazione non aperta",
    pick_placeholder: "Seleziona una conversazione…",
  },
};

const STATE_KEY = {
  running: "st_running",
  paused: "st_paused",
  completed: "st_completed",
  blocked: "st_blocked",
  pending: "st_pending",
  missing: "st_missing",
  quota_exhausted: "st_quota",
  needs_permission: "st_needs_permission",
  needs_reply: "st_needs_reply",
  idle: "st_idle",
  app_missing: "st_app_missing",
  locked_thread_missing: "st_locked_not_open",
  locked_thread_not_open: "st_locked_not_open",
};

const PHASE_KEY = {
  off: "ph_off",
  monitor: "ph_monitor",
  wait_reset: "ph_wait_reset",
  wait_unknown: "ph_wait_unknown",
  refresh: "ph_refresh",
  act: "ph_act",
  cooldown: "ph_cooldown",
  needs_human: "ph_needs_human",
  app_missing: "ph_app_missing",
  locked_not_open: "ph_locked_not_open",
};

const GOAL_KEY = {
  none: "gm_none",
  active: "gm_active",
  paused: "gm_paused",
  blocked: "gm_blocked",
  completed: "gm_completed",
  limited: "gm_limited",
  blocked_by_quota: "gm_quota",
  limited_by_quota: "gm_quota",
};

const state = {
  lang: "en",
  config: null,
  snapshot: null,
  logs: [],
  banner: "",
  sidebarGroups: [],
  resetAt: null,
  latestUpdate: null,
  downloadedUpdatePath: "",
};

function t(key, vars = {}) {
  const table = STRINGS[state.lang] || STRINGS.en;
  let text = table[key] ?? STRINGS.en[key] ?? key;
  for (const [k, v] of Object.entries(vars)) {
    text = text.replaceAll(`{${k}}`, String(v));
  }
  return text;
}

function fmtTime(d) {
  return d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false });
}

function fmtMonthDayTime(d) {
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${m}-${day} ${fmtTime(d)}`;
}

function formatAgo(when) {
  const secs = Math.max(0, (Date.now() - when.getTime()) / 1000);
  if (secs < 60) return t("ago_now");
  if (secs < 3600) return t("ago_minutes", { n: Math.floor(secs / 60) });
  if (secs < 48 * 3600) return t("ago_hours", { n: Math.floor(secs / 3600) });
  return t("ago_days", { n: Math.floor(secs / 86400) });
}

function applyTranslations() {
  document.title = t("app_title");
  document.getElementById("app-title").textContent = t("app_title");
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    el.textContent = t(el.dataset.i18n);
  });
  const feedInput = document.getElementById("update-manifest-url");
  if (feedInput) feedInput.placeholder = t("upd_feed_placeholder");
  renderSidebarSelect(state.sidebarGroups);
  renderWatchedList();
  if (state.snapshot) renderSnapshot(state.snapshot);
}

function renderSidebarSelect(groups) {
  state.sidebarGroups = groups || [];
  const select = document.getElementById("thread-select");
  const prev = select.value;

  select.innerHTML = "";
  const placeholder = document.createElement("option");
  placeholder.value = "";
  placeholder.textContent = t("pick_placeholder");
  select.appendChild(placeholder);

  for (const group of state.sidebarGroups) {
    const optgroup = document.createElement("optgroup");
    optgroup.label = group.project;
    for (const conv of group.conversations) {
      const opt = document.createElement("option");
      const projValue = group.is_project ? group.project : "";
      const val = `${projValue}|||${conv}`;
      opt.value = val;
      opt.textContent = conv;
      if (val === prev) opt.selected = true;
      optgroup.appendChild(opt);
    }
    select.appendChild(optgroup);
  }
}

function currentWatchedItems() {
  if (state.snapshot && Array.isArray(state.snapshot.watched_statuses)) {
    return state.snapshot.watched_statuses;
  }
  const cfgList = state.config?.watched_conversations || [];
  return cfgList.map((w) => ({
    project: w.project || "",
    thread: w.thread,
    enabled: w.enabled !== false,
    status: "pending",
    phase: w.enabled !== false ? "monitor" : "off",
    goal_mode: "none",
    goal_status: "",
    reset_clock: "",
    reset_at: null,
    last_checked_at: null,
    last_action: "",
    is_open: state.snapshot?.thread === w.thread,
    attempts: 0,
    halted: false,
  }));
}

function renderWatchedList() {
  const container = document.getElementById("watched-list");
  const countBadge = document.getElementById("watched-count");
  const items = currentWatchedItems();
  countBadge.textContent = String(items.length);

  container.innerHTML = "";
  if (items.length === 0) {
    const empty = document.createElement("div");
    empty.className = "watched-empty";
    empty.textContent = t("empty_watched");
    container.appendChild(empty);
    return;
  }

  for (const item of items) {
    const el = document.createElement("div");
    el.className = "watched-item";
    if (item.is_open) el.classList.add("is-open");
    if (!item.enabled) el.classList.add("is-disabled");

    // Top row: dot + title + status badge
    const top = document.createElement("div");
    top.className = "watched-item-top";

    const titleWrap = document.createElement("div");
    titleWrap.className = "watched-title-wrap";

    const dot = document.createElement("span");
    dot.className = `status-dot ${item.status || "pending"}`;

    const title = document.createElement("span");
    title.className = "watched-title";
    title.textContent = item.thread;
    title.title = item.thread;

    titleWrap.appendChild(dot);
    titleWrap.appendChild(title);

    const badge = document.createElement("span");
    badge.className = `status-badge ${item.status || "pending"}`;
    badge.textContent = t(STATE_KEY[item.status] || item.status || "st_pending");

    top.appendChild(titleWrap);
    top.appendChild(badge);

    // Middle meta row: tags + checked timestamp
    const meta = document.createElement("div");
    meta.className = "watched-item-meta";

    const tags = document.createElement("div");
    tags.className = "watched-tags";

    if (item.project) {
      const p = document.createElement("span");
      p.className = "badge-project";
      p.textContent = item.project;
      tags.appendChild(p);
    }

    if (item.is_open) {
      const o = document.createElement("span");
      o.className = "badge-open";
      o.textContent = t("badge_open");
      tags.appendChild(o);
    }

    const sub = document.createElement("span");
    sub.className = "watched-sub";
    if (item.last_checked_at) {
      const d = new Date(item.last_checked_at);
      sub.textContent = t("checked_at", { time: fmtTime(d) });
    } else {
      sub.textContent = t("never_checked");
    }
    if (item.reset_clock) {
      sub.textContent += ` · ${t("bal_reset_at", { time: item.reset_clock })}`;
    }

    meta.appendChild(tags);
    meta.appendChild(sub);

    // Action row: Enable/Pause, Check, Continue, Remove
    const actions = document.createElement("div");
    actions.className = "watched-actions";

    const btnToggle = document.createElement("button");
    btnToggle.className = "btn btn-ghost btn-xs";
    btnToggle.textContent = item.enabled ? t("btn_pause") : t("btn_resume");
    btnToggle.addEventListener("click", async () => {
      state.config = await invoke("toggle_watched", {
        thread: item.thread,
        enabled: !item.enabled,
      });
      if (state.snapshot) {
        const ws = state.snapshot.watched_statuses.find((w) => w.thread === item.thread);
        if (ws) ws.enabled = !item.enabled;
      }
      renderWatchedList();
    });

    const btnCheck = document.createElement("button");
    btnCheck.className = "btn btn-secondary btn-xs";
    btnCheck.textContent = t("btn_check");
    btnCheck.addEventListener("click", () => invoke("check_thread", { thread: item.thread }));

    const btnCont = document.createElement("button");
    btnCont.className = "btn btn-primary btn-xs";
    btnCont.textContent = t("btn_continue");
    btnCont.addEventListener("click", () => invoke("act_thread", { thread: item.thread }));

    const btnRemove = document.createElement("button");
    btnRemove.className = "btn btn-danger-ghost btn-xs";
    btnRemove.textContent = t("btn_remove");
    btnRemove.addEventListener("click", async () => {
      state.config = await invoke("remove_watched", { thread: item.thread });
      if (state.snapshot && Array.isArray(state.snapshot.watched_statuses)) {
        state.snapshot.watched_statuses = state.snapshot.watched_statuses.filter(
          (w) => w.thread !== item.thread
        );
      }
      renderWatchedList();
    });

    actions.appendChild(btnToggle);
    actions.appendChild(btnCheck);
    actions.appendChild(btnCont);
    actions.appendChild(btnRemove);

    el.appendChild(top);
    el.appendChild(meta);
    el.appendChild(actions);
    container.appendChild(el);
  }
}

function renderWindowTile(prefix, resetDate, pct) {
  const pctEl = document.getElementById(`${prefix}-pct`);
  const barEl = document.getElementById(`${prefix}-bar`);
  const resetEl = document.getElementById(`${prefix}-reset`);
  const now = new Date();

  if (resetDate && now >= resetDate) {
    pctEl.textContent = "—";
    pctEl.className = "quota-pct mid";
    barEl.style.width = "0%";
    barEl.className = "progress-fill mid";
    resetEl.textContent = t("bal_window_reset");
    return;
  }

  if (pct !== null && pct !== undefined) {
    const rounded = Math.round(pct);
    pctEl.textContent = t("bal_remaining", { pct: rounded });
    const cls = rounded <= 10 ? "low" : rounded <= 30 ? "mid" : "good";
    pctEl.className = `quota-pct ${cls}`;
    barEl.style.width = `${Math.max(2, Math.min(100, rounded))}%`;
    barEl.className = `progress-fill ${cls}`;
  } else {
    pctEl.textContent = t("bal_pending");
    pctEl.className = "quota-pct pending";
    barEl.style.width = "0%";
    barEl.className = "progress-fill";
  }

  resetEl.textContent = resetDate ? t("bal_reset_at", { time: fmtMonthDayTime(resetDate) }) : "—";
}

function renderBalance(bal, liveResetAt) {
  const obsEl = document.getElementById("balance-observed");
  if (!bal || !bal.ok) {
    renderWindowTile("bal-5h", liveResetAt, null);
    renderWindowTile("bal-wk", null, null);
    obsEl.textContent = t("bal_unknown");
    return;
  }

  const five = bal.five_hour || {};
  const resetDisk = five.resets_at ? new Date(five.resets_at) : null;
  let pct5 = five.remaining_percent ?? null;
  if (liveResetAt) {
    const sameWindow = resetDisk && Math.abs(liveResetAt.getTime() - resetDisk.getTime()) <= 120000;
    if (!sameWindow) pct5 = null;
  }
  renderWindowTile("bal-5h", liveResetAt || resetDisk, pct5);

  const week = bal.weekly || {};
  const resetWk = week.resets_at ? new Date(week.resets_at) : null;
  renderWindowTile("bal-wk", resetWk, week.remaining_percent ?? null);

  if (bal.observed_at) {
    const obs = new Date(bal.observed_at);
    obsEl.textContent = t("bal_data_time", { time: fmtMonthDayTime(obs), ago: formatAgo(obs) });
  } else {
    obsEl.textContent = "";
  }
}

function renderSnapshot(snap) {
  state.snapshot = snap;

  const metaEl = document.getElementById("read-meta");
  if (snap.ok) {
    const model = snap.model ? ` · ${snap.model}` : "";
    metaEl.textContent = `ChatGPT connected${model} · ${snap.read_ms} ms`;
  } else {
    metaEl.textContent = snap.error || t("st_app_missing");
  }

  const chkAuto = document.getElementById("chk-auto");
  chkAuto.checked = !!snap.enabled;
  document.getElementById("auto-sub").textContent = snap.enabled ? t("word_on") : t("word_off");

  const dot = document.getElementById("status-dot");
  dot.className = "status-dot";
  if (snap.state === "running") dot.classList.add("running");
  else if (snap.state === "paused") dot.classList.add("paused");
  else if (snap.state === "completed") dot.classList.add("completed");
  else if (snap.state === "quota_exhausted" || snap.state === "locked_thread_not_open") dot.classList.add("quota");
  else if (snap.state === "needs_permission" || snap.state === "needs_reply") dot.classList.add("attention");
  else if (snap.state === "idle") dot.classList.add("idle");

  document.getElementById("status-text").textContent = t(STATE_KEY[snap.state] || snap.state);

  const phasePill = document.getElementById("phase-pill");
  phasePill.textContent = t(PHASE_KEY[snap.phase] || snap.phase);
  phasePill.className = snap.enabled ? "pill pill-accent" : "pill";

  const goalPill = document.getElementById("goal-pill");
  const goalText = t(GOAL_KEY[snap.goal_mode] || "gm_none");
  goalPill.textContent = `${t("lbl_goal")}: ${goalText}`;
  goalPill.className =
    snap.goal_mode === "blocked" || snap.goal_mode === "completed" ? "pill pill-danger" : "pill";

  const openPill = document.getElementById("open-thread-pill");
  if (snap.thread) {
    openPill.textContent = `${t("badge_open")}: ${snap.thread}`;
    openPill.classList.remove("hidden");
  } else {
    openPill.classList.add("hidden");
  }

  const resetStrip = document.getElementById("reset-strip");
  const resetAt = snap.reset_at ? new Date(snap.reset_at) : null;
  state.resetAt = resetAt;
  if (resetAt || snap.state === "quota_exhausted") {
    resetStrip.classList.remove("hidden");
    const detail = document.getElementById("reset-detail");
    const bannerMsg = document.getElementById("reset-banner-msg");
    detail.textContent = resetAt ? `${fmtTime(resetAt)} (${fmtMonthDayTime(resetAt)})` : t("reset_unknown");
    bannerMsg.textContent = (snap.quota_msgs && snap.quota_msgs[0]) || "";
    updateCountdown();
  } else {
    resetStrip.classList.add("hidden");
  }

  if (snap.sidebar_groups && snap.sidebar_groups.length > 0) {
    renderSidebarSelect(snap.sidebar_groups);
  }

  renderWatchedList();

  const alertStrip = document.getElementById("alert-strip");
  const alertText = document.getElementById("alert-text");
  const watchedCount = (snap.watched_statuses || []).length;
  if (state.banner) {
    alertText.textContent = state.banner;
    alertStrip.classList.remove("hidden");
  } else if (snap.state === "locked_thread_not_open" && snap.thread) {
    alertText.textContent = t("hint_locked_not_open", { open: snap.thread, n: watchedCount });
    alertStrip.classList.remove("hidden");
  } else {
    alertStrip.classList.add("hidden");
  }

  renderBalance(snap.balance, resetAt);
}

function updateCountdown() {
  const el = document.getElementById("countdown-digits");
  if (!state.resetAt) {
    el.textContent = "--:--:--";
    return;
  }
  const diff = Math.floor((state.resetAt.getTime() - Date.now()) / 1000);
  if (diff <= 0) {
    el.textContent = "00:00:00";
    return;
  }
  const h = String(Math.floor(diff / 3600)).padStart(2, "0");
  const m = String(Math.floor((diff % 3600) / 60)).padStart(2, "0");
  const s = String(diff % 60).padStart(2, "0");
  el.textContent = `${h}:${m}:${s}`;
}

function summarizeRecord(rec) {
  const keys = ["state", "phase", "action", "ok", "detail", "level_detail", "thread", "target", "reset_clock", "read_ms"];
  const parts = [];
  for (const k of keys) {
    if (rec[k] !== undefined && rec[k] !== null && rec[k] !== "") {
      let val = rec[k];
      if (k === "state") val = t(STATE_KEY[val] || val);
      else if (k === "phase") val = t(PHASE_KEY[val] || val);
      parts.push(`${k}=${val}`);
    }
  }
  return parts.join(" ");
}

function renderLogs() {
  const feed = document.getElementById("log-feed");
  const last20 = state.logs.slice(-20);
  document.getElementById("log-count").textContent = `${last20.length}`;
  feed.innerHTML = "";
  for (const rec of last20) {
    const row = document.createElement("div");
    row.className = "log-line";
    const stamp = (rec.ts || "").length >= 19 ? rec.ts.slice(11, 19) : rec.ts || "";
    const lvl = rec.level || "info";
    const mark = lvl === "error" ? "×" : lvl === "warn" ? "!" : "·";
    row.innerHTML = `<span class="log-ts">${stamp}</span><span class="log-lvl ${lvl}">${mark}</span><span class="log-ev">${rec.event || ""}</span><span class="log-msg"></span>`;
    row.querySelector(".log-msg").textContent = summarizeRecord(rec);
    feed.appendChild(row);
  }
  feed.scrollTop = feed.scrollHeight;
}

async function init() {
  try {
    await listen("keepgoing://event", (ev) => {
      const payload = ev.payload;
      if (!payload) return;
      if (payload.type === "snapshot") {
        renderSnapshot(payload);
      } else if (payload.type === "banner") {
        state.banner = payload.text || "";
        if (state.snapshot) renderSnapshot(state.snapshot);
      } else if (payload.type === "disabled") {
        document.getElementById("chk-auto").checked = false;
        document.getElementById("auto-sub").textContent = t("word_off");
      }
    });

    await listen("keepgoing://log", (ev) => {
      if (!ev.payload) return;
      state.logs.push(ev.payload);
      if (state.logs.length > 50) state.logs.shift();
      renderLogs();
    });

    const initial = await invoke("get_initial_state");
    state.config = initial.config;
    state.lang = initial.config.language || "en";
    state.logs = initial.logs || [];
    if (initial.app_version) {
      document.getElementById("app-version").textContent = `v${initial.app_version}`;
    }

    const langSelect = document.getElementById("lang-select");
    langSelect.innerHTML = "";
    for (const l of initial.languages) {
      const opt = document.createElement("option");
      opt.value = l.code;
      opt.textContent = l.native_name;
      if (l.code === state.lang) opt.selected = true;
      langSelect.appendChild(opt);
    }

    document.getElementById("chk-follow").checked = !!initial.config.follow_open_thread;
    document.getElementById("chk-autostart").checked = !!initial.autostart_enabled;
    document.getElementById("chk-auto").checked = !!initial.config.auto_resume;
    document.getElementById("continue-text").value = initial.config.continue_text || "Continue";
    document.getElementById("update-manifest-url").value = initial.config.update_manifest_url || "";

    applyTranslations();
    renderLogs();
    if (initial.snapshot) {
      renderSnapshot(initial.snapshot);
    } else {
      invoke("check_now");
    }

    langSelect.addEventListener("change", async (e) => {
      const code = e.target.value;
      state.config = await invoke("set_language", { lang: code });
      state.lang = state.config.language;
      document.getElementById("continue-text").value = state.config.continue_text || "Continue";
      applyTranslations();
      renderLogs();
    });

    const contInput = document.getElementById("continue-text");
    contInput.addEventListener("change", async () => {
      state.config = await invoke("set_continue_text", { text: contInput.value });
    });

    const modal = document.getElementById("confirm-modal");
    const chkAuto = document.getElementById("chk-auto");
    chkAuto.addEventListener("change", async () => {
      if (chkAuto.checked) {
        modal.classList.remove("hidden");
      } else {
        state.config = await invoke("set_auto_resume", { enabled: false });
        document.getElementById("auto-sub").textContent = t("word_off");
      }
    });

    document.getElementById("confirm-cancel").addEventListener("click", () => {
      modal.classList.add("hidden");
      chkAuto.checked = false;
    });

    document.getElementById("confirm-ok").addEventListener("click", async () => {
      modal.classList.add("hidden");
      state.config = await invoke("set_auto_resume", { enabled: true });
      document.getElementById("auto-sub").textContent = t("word_on");
    });

    document.getElementById("btn-add-selected").addEventListener("click", async () => {
      const raw = document.getElementById("thread-select").value;
      if (!raw) return;
      const [project, thread] = raw.split("|||");
      state.config = await invoke("add_watched", { project: project || "", thread });
      renderWatchedList();
    });

    document.getElementById("btn-refresh").addEventListener("click", async () => {
      const btn = document.getElementById("btn-refresh");
      btn.disabled = true;
      try {
        const groups = await invoke("refresh_threads");
        renderSidebarSelect(groups);
        state.banner = !groups || groups.length === 0 ? t("hint_no_threads") : "";
        if (state.snapshot) renderSnapshot(state.snapshot);
      } finally {
        btn.disabled = false;
      }
    });

    document.getElementById("btn-use-current").addEventListener("click", async () => {
      if (!state.snapshot || !state.snapshot.thread) {
        state.banner = t("hint_need_read");
        if (state.snapshot) renderSnapshot(state.snapshot);
        return;
      }
      state.banner = "";
      state.config = await invoke("add_watched", {
        project: state.snapshot.project || "",
        thread: state.snapshot.thread,
      });
      renderWatchedList();
    });

    document.getElementById("chk-follow").addEventListener("change", async (e) => {
      state.config = await invoke("set_follow_open", { follow: e.target.checked });
    });

    document.getElementById("chk-autostart").addEventListener("change", async (e) => {
      try {
        await invoke("set_autostart", { enabled: e.target.checked });
      } catch (err) {
        e.target.checked = !e.target.checked;
        state.banner = `Autostart error: ${err}`;
        if (state.snapshot) renderSnapshot(state.snapshot);
      }
    });

    document.getElementById("btn-act-now").addEventListener("click", () => invoke("act_now"));
    document.getElementById("btn-check-now").addEventListener("click", () => invoke("check_now"));
    document.getElementById("btn-open-logs").addEventListener("click", () => invoke("open_log_folder"));

    const feedInput = document.getElementById("update-manifest-url");
    feedInput.addEventListener("change", async () => {
      state.config = await invoke("set_update_manifest_url", { url: feedInput.value.trim() });
    });

    const updStatus = document.getElementById("update-status");
    const updActions = document.getElementById("update-actions");
    const btnCheckUpd = document.getElementById("btn-check-updates");
    const btnDlUpd = document.getElementById("btn-download-update");
    const btnInstallUpd = document.getElementById("btn-install-update");
    const btnOpenUpd = document.getElementById("btn-open-updates");

    btnCheckUpd.addEventListener("click", async () => {
      btnCheckUpd.disabled = true;
      updStatus.className = "update-status muted-text small";
      updStatus.textContent = t("upd_checking");
      updStatus.classList.remove("hidden");
      updActions.classList.add("hidden");
      btnInstallUpd.classList.add("hidden");
      btnOpenUpd.classList.add("hidden");
      state.downloadedUpdatePath = "";
      try {
        // Persist any edited feed URL before checking
        if (feedInput.value.trim() !== (state.config?.update_manifest_url || "")) {
          state.config = await invoke("set_update_manifest_url", { url: feedInput.value.trim() });
        }
        const res = await invoke("check_for_updates");
        state.latestUpdate = res;
        document.getElementById("app-version").textContent = `v${res.current_version}`;
        if (res.error) {
          updStatus.className = res.auth_required ? "update-status warn small" : "update-status err small";
          updStatus.textContent = res.error;
        } else if (res.update_available) {
          updStatus.className = "update-status ok small";
          updStatus.textContent = t("upd_available", { ver: res.latest_version });
          if (res.download_url) {
            updActions.classList.remove("hidden");
            btnDlUpd.classList.remove("hidden");
          }
        } else {
          updStatus.className = "update-status ok small";
          updStatus.textContent = t("upd_up_to_date", { ver: res.current_version });
        }
      } catch (err) {
        updStatus.className = "update-status err small";
        updStatus.textContent = String(err);
      } finally {
        btnCheckUpd.disabled = false;
      }
    });

    btnDlUpd.addEventListener("click", async () => {
      if (!state.latestUpdate || !state.latestUpdate.download_url) return;
      btnDlUpd.disabled = true;
      updStatus.className = "update-status muted-text small";
      updStatus.textContent = t("upd_downloading");
      try {
        const res = await invoke("download_update", {
          downloadUrl: state.latestUpdate.download_url,
          expectedSha256: state.latestUpdate.sha256 || "",
        });
        if (res.ok) {
          state.downloadedUpdatePath = res.saved_path;
          updStatus.className = "update-status ok small";
          updStatus.textContent = res.verified
            ? t("upd_downloaded", { path: res.saved_path })
            : t("upd_downloaded_unverified", { path: res.saved_path });
          btnDlUpd.classList.add("hidden");
          btnInstallUpd.classList.remove("hidden");
          btnOpenUpd.classList.remove("hidden");
        } else {
          updStatus.className = "update-status err small";
          updStatus.textContent = res.error || "Download failed";
        }
      } catch (err) {
        updStatus.className = "update-status err small";
        updStatus.textContent = String(err);
      } finally {
        btnDlUpd.disabled = false;
      }
    });

    btnInstallUpd.addEventListener("click", async () => {
      if (!state.downloadedUpdatePath) return;
      btnInstallUpd.disabled = true;
      updStatus.className = "update-status ok small";
      updStatus.textContent = t("upd_installing");
      try {
        await invoke("apply_update", { savedPath: state.downloadedUpdatePath });
      } catch (err) {
        updStatus.className = "update-status err small";
        updStatus.textContent = String(err);
        btnInstallUpd.disabled = false;
      }
    });

    btnOpenUpd.addEventListener("click", () => invoke("open_updates_folder"));

    setInterval(updateCountdown, 1000);
  } catch (err) {
    const metaEl = document.getElementById("read-meta");
    if (metaEl) metaEl.textContent = `Init error: ${err}`;
  }
}

window.addEventListener("DOMContentLoaded", init);
