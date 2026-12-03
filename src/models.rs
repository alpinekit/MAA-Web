use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WakeUpConfig {
    pub client_type: String,
    pub start_game_enabled: bool,
    pub auto_login: bool,
    pub account_name: String,
    pub multi_account: bool,
}

impl Default for WakeUpConfig {
    fn default() -> Self {
        Self {
            client_type: "Official".to_string(),
            start_game_enabled: true,
            auto_login: true,
            account_name: String::new(),
            multi_account: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FightConfig {
    pub use_medicine: bool,
    pub medicine_number: i32,
    pub use_expiring_medicine: bool,
    pub medicine_expire_days: i32,
    pub use_stone: bool,
    pub stone_number: i32,
    pub has_times_limited: bool,
    pub max_times: i32,
    pub is_specified_drops: bool,
    pub drops_item_id: String,
    pub drops_quantity: i32,
    pub is_inventory_target: bool,
    pub series: i32,
    pub stage1: String,
    pub alternate_stages: Vec<String>,
    pub use_custom_annihilation: bool,
    pub annihilation_stage: String,
    pub is_dr_grandet: bool,
    pub custom_stage_code: bool,
    pub use_alternate_stage: bool,
    pub hide_unavailable_stage: bool,
    pub allow_use_stone_save: bool,
    pub stage_reset_mode: String,
    pub client_type: String,
}

impl Default for FightConfig {
    fn default() -> Self {
        Self {
            use_medicine: false,
            medicine_number: 0,
            use_expiring_medicine: false,
            medicine_expire_days: 7,
            use_stone: false,
            stone_number: 0,
            has_times_limited: false,
            max_times: 999,
            is_specified_drops: false,
            drops_item_id: String::new(),
            drops_quantity: 5,
            is_inventory_target: false,
            series: 0,
            stage1: "".to_string(),
            alternate_stages: vec![],
            use_custom_annihilation: false,
            annihilation_stage: "Annihilation".to_string(),
            is_dr_grandet: false,
            custom_stage_code: false,
            use_alternate_stage: false,
            hide_unavailable_stage: false,
            allow_use_stone_save: false,
            stage_reset_mode: "CURRENT".to_string(),
            client_type: "Official".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct InfrastConfig {
    pub mode: i32,
    pub facility: Vec<String>,
    pub drones: String,
    pub threshold: f64,
    pub replenish: bool,
    pub dorm_notstationed_enabled: bool,
    pub dorm_trust_enabled: bool,
    pub continue_training: bool,
    pub reception_message_board: bool,
    pub reception_clue_exchange: bool,
    pub reception_send_clue: bool,
    pub fiammetta_recovery_enabled: bool,
    pub fiammetta_targets: Vec<String>,
    pub use_pinus_sylvestris: bool,
    pub use_perception_information: bool,
    pub use_worldly_plight: bool,
    pub use_abyssal_hunter: bool,
    pub custom_schedule_json: String,
    pub custom_filename: String,
    pub plan_index: i32,
}

impl Default for InfrastConfig {
    fn default() -> Self {
        Self {
            mode: 0,
            facility: vec![
                "Mfg".into(),
                "Trade".into(),
                "Power".into(),
                "Control".into(),
                "Reception".into(),
                "Office".into(),
                "Dorm".into(),
            ],
            drones: "_NotUse".to_string(),
            threshold: 0.30,
            replenish: false,
            dorm_notstationed_enabled: false,
            dorm_trust_enabled: true,
            continue_training: false,
            reception_message_board: true,
            reception_clue_exchange: true,
            reception_send_clue: true,
            fiammetta_recovery_enabled: false,
            fiammetta_targets: vec!["清流".into(), "可露希尔".into(), "但书".into()],
            use_pinus_sylvestris: false,
            use_perception_information: false,
            use_worldly_plight: false,
            use_abyssal_hunter: false,
            custom_schedule_json: String::new(),
            custom_filename: String::new(),
            plan_index: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MallConfig {
    pub visit_friends: bool,
    pub visit_once_daily: bool,
    pub credit_fight: bool,
    pub formation_index: i32,
    pub shopping: bool,
    pub buy_first: Vec<String>,
    pub blacklist: Vec<String>,
    pub force_shopping_if_credit_full: bool,
    pub only_buy_discount: bool,
    pub reserve_max_credit: bool,
}

impl Default for MallConfig {
    fn default() -> Self {
        Self {
            visit_friends: true,
            visit_once_daily: true,
            credit_fight: false,
            formation_index: 0,
            shopping: true,
            buy_first: vec!["招聘许可".into(), "龙门币".into()],
            blacklist: vec!["加急许可".into(), "家具零件".into()],
            force_shopping_if_credit_full: false,
            only_buy_discount: false,
            reserve_max_credit: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AwardConfig {
    pub award: bool,
    pub mail: bool,
    pub recruit: bool,
    pub orundum: bool,
    pub mining: bool,
    pub specialaccess: bool,
    pub signinevent: bool,
}

impl Default for AwardConfig {
    fn default() -> Self {
        Self {
            award: true,
            mail: true,
            recruit: true,
            orundum: true,
            mining: true,
            specialaccess: true,
            signinevent: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RecruitConfig {
    pub times: i32,
    pub expedite: bool,
    pub refresh: bool,
    pub select_levels: Vec<i32>,
    pub confirm_levels: Vec<i32>,
    pub time_3: i32,
    pub time_4: i32,
    pub time_5: i32,
    pub time_6: i32,
    pub first_tags: Vec<String>,
    pub extra_tags_mode: i32,
    pub level3_recruitment_permit_reserve: i32,
    pub preserve_tags: Vec<String>,
    pub set_time: bool,
    pub server: String,
}

impl Default for RecruitConfig {
    fn default() -> Self {
        Self {
            times: 32,
            expedite: false,
            refresh: true,
            select_levels: vec![4, 5, 6],
            confirm_levels: vec![3, 4, 5],
            time_3: 540,
            time_4: 540,
            time_5: 540,
            time_6: 540,
            first_tags: vec!["高级资深干员".into()],
            extra_tags_mode: 0,
            level3_recruitment_permit_reserve: 0,
            preserve_tags: vec!["支援机械".into()],
            set_time: true,
            server: "CN".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RoguelikeConfig {
    pub theme: String,
    pub mode: i32,
    pub squad: String,
    pub roles: String,
    pub core_char: String,
    pub use_support: bool,
    pub use_nonfriend_support: bool,
    pub starts_count: i32,
    pub difficulty: i32,
    pub stop_at_final_boss: bool,
    pub stop_at_max_level: bool,
    pub investment_enabled: bool,
    pub investments_count: i32,
    pub stop_when_investment_full: bool,
    pub investment_with_more_score: bool,
    pub start_with_elite_two: bool,
    pub only_start_with_elite_two: bool,
    pub refresh_trader_with_dice: bool,
    pub first_floor_foldartal: String,
    pub use_foldartal: bool,
    pub check_collapsal_paradigms: bool,
    pub expected_collapsal_paradigms: Vec<String>,
    pub monthly_squad_auto_iterate: bool,
    pub deep_exploration_auto_iterate: bool,
    pub collectible_mode_shopping: bool,
    pub start_with_seed: String,
    pub find_playtime_target: i32,
}

impl Default for RoguelikeConfig {
    fn default() -> Self {
        Self {
            theme: "Sami".to_string(),
            mode: 0,
            squad: "指挥分队".to_string(),
            roles: "取长补短".to_string(),
            core_char: String::new(),
            use_support: false,
            use_nonfriend_support: false,
            starts_count: 999,
            difficulty: -1,
            stop_at_final_boss: false,
            stop_at_max_level: false,
            investment_enabled: true,
            investments_count: 999,
            stop_when_investment_full: false,
            investment_with_more_score: false,
            start_with_elite_two: false,
            only_start_with_elite_two: false,
            refresh_trader_with_dice: false,
            first_floor_foldartal: String::new(),
            use_foldartal: true,
            check_collapsal_paradigms: false,
            expected_collapsal_paradigms: vec!["目空一些".into(), "睁眼瞎".into()],
            monthly_squad_auto_iterate: false,
            deep_exploration_auto_iterate: false,
            collectible_mode_shopping: false,
            start_with_seed: String::new(),
            find_playtime_target: 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UserDataUpdateConfig {
    pub update_oper_box: bool,
    pub update_depot: bool,
    pub trigger_interval: String, // "EVERY_TIME" | "DAILY" | "THREE_DAYS" | "WEEKLY"
}

impl Default for UserDataUpdateConfig {
    fn default() -> Self {
        Self {
            update_oper_box: true,
            update_depot: true,
            trigger_interval: "DAILY".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskNode {
    pub id: String,
    pub task_type: String,
    pub name: String,
    pub enabled: bool,
    pub config: Value,
}

impl Default for TaskNode {
    fn default() -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            task_type: "Fight".to_string(),
            name: "理智作战".to_string(),
            enabled: true,
            config: Value::Object(Default::default()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectionSettings {
    pub auto_connect: bool,
    pub preset: String,
    pub adb_path: String,
    pub address: String,
    pub touch_mode: String,
    pub adb_lite_enabled: bool,
    pub kill_adb_on_exit: bool,
    pub deployment_with_pause: bool,
    pub mumu_extras_enabled: bool,
    pub mumu_install_path: String,
    pub min_screencap_interval_ms: i32,
    pub restart_adb_on_fail: bool,
}

impl Default for ConnectionSettings {
    fn default() -> Self {
        Self {
            auto_connect: true,
            preset: "General".to_string(),
            adb_path: "adb".to_string(),
            address: "127.0.0.1:5555".to_string(),
            touch_mode: "maatouch".to_string(),
            adb_lite_enabled: false,
            kill_adb_on_exit: false,
            deployment_with_pause: true,
            mumu_extras_enabled: false,
            mumu_install_path: String::new(),
            min_screencap_interval_ms: 0,
            restart_adb_on_fail: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TimerSlot {
    pub id: usize,
    pub enabled: bool,
    pub time: String,
    pub profile_id: String,
}

impl Default for TimerSlot {
    fn default() -> Self {
        Self {
            id: 1,
            enabled: false,
            time: "00:00".to_string(),
            profile_id: "default".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TimerSettings {
    pub auto_start_maa: bool,
    pub force_run_on_timer: bool,
    pub notify_before_run: bool,
    pub custom_profile_per_slot: bool,
    pub slots: Vec<TimerSlot>,
}

impl Default for TimerSettings {
    fn default() -> Self {
        let defaults = ["00:00", "03:00", "06:00", "09:00", "12:00", "15:00", "18:00", "21:00"];
        Self {
            auto_start_maa: false,
            force_run_on_timer: false,
            notify_before_run: false,
            custom_profile_per_slot: false,
            slots: defaults
                .iter()
                .enumerate()
                .map(|(i, t)| TimerSlot {
                    id: i + 1,
                    enabled: false,
                    time: (*t).to_string(),
                    profile_id: "default".to_string(),
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RunSettings {
    pub client_type: String,
    pub afk_mode: bool,
    pub pre_run_script: String,
    pub post_run_script: String,
    pub max_run_minutes: i32,
    pub limit_max_run_time: bool,
    pub after_completed_action: String, // "none" | "close_game" | "close_emulator" | "post_script"
}

impl Default for RunSettings {
    fn default() -> Self {
        Self {
            client_type: "Official".to_string(),
            afk_mode: false,
            pre_run_script: String::new(),
            post_run_script: String::new(),
            max_run_minutes: 120,
            limit_max_run_time: false,
            after_completed_action: "none".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationSettings {
    pub update_changelog_popup: bool,
    pub long_task_timeout_enabled: bool,
    pub long_task_timeout_minutes: i32,
    pub important_info_popup: bool,
    pub external_enabled: bool,
    pub include_log_details: bool,
    pub send_image: bool,
    pub channels: Vec<NotificationChannel>,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            update_changelog_popup: true,
            long_task_timeout_enabled: false,
            long_task_timeout_minutes: 30,
            important_info_popup: true,
            external_enabled: false,
            include_log_details: true,
            send_image: false,
            channels: vec![
                NotificationChannel::new("Webhook", false),
                NotificationChannel::new("ServerChan", false),
                NotificationChannel::new("Bark", false),
                NotificationChannel::new("DingTalk", false),
                NotificationChannel::new("Feishu", false),
                NotificationChannel::new("Telegram", false),
                NotificationChannel::new("PushPlus", false),
                NotificationChannel::new("Gotify", false),
                NotificationChannel::new("OneBot", false),
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationChannel {
    pub id: String,
    pub enabled: bool,
    pub endpoint: String,
    pub token: String,
    pub extra: String,
}

impl Default for NotificationChannel {
    fn default() -> Self {
        Self {
            id: "Webhook".to_string(),
            enabled: false,
            endpoint: String::new(),
            token: String::new(),
            extra: String::new(),
        }
    }
}

impl NotificationChannel {
    pub fn new(id: &str, enabled: bool) -> Self {
        Self {
            id: id.to_string(),
            enabled,
            endpoint: String::new(),
            token: String::new(),
            extra: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateSettings {
    pub auto_check_update: bool,
    pub auto_download_update: bool,
    pub show_update_notes_core: bool,
    pub show_update_notes_res: bool,
    pub update_channel: String, // "Stable" | "Beta" | "Alpha"
    pub update_source: String,  // "GitHub" | "MirrorChyan"
    pub mirror_chyan_cdk: String,
    pub github_token: String,
    pub proxy_url: String,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            auto_check_update: true,
            auto_download_update: false,
            show_update_notes_core: true,
            show_update_notes_res: true,
            update_channel: "Stable".to_string(),
            update_source: "GitHub".to_string(),
            mirror_chyan_cdk: String::new(),
            github_token: String::new(),
            proxy_url: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RemoteControlSettings {
    pub enabled: bool,
    pub user_id: String,
    pub device_id: String,
    pub get_task_endpoint: String,
    pub report_status_endpoint: String,
    pub poll_interval_ms: u64,
}

impl Default for RemoteControlSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            user_id: uuid::Uuid::new_v4().to_string(),
            device_id: uuid::Uuid::new_v4().to_string(),
            get_task_endpoint: String::new(),
            report_status_endpoint: String::new(),
            poll_interval_ms: 1000,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ThirdPartySettings {
    pub report_to_penguin: bool,
    pub penguin_id: String,
    pub report_to_yituliu: bool,
    pub openapi_token: String,
    pub operbox_from_yituliu: bool,
    pub copilot_from_yituliu: bool,
}

impl Default for ThirdPartySettings {
    fn default() -> Self {
        Self {
            report_to_penguin: false,
            penguin_id: String::new(),
            report_to_yituliu: false,
            openapi_token: String::new(),
            operbox_from_yituliu: false,
            copilot_from_yituliu: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PerformanceSettings {
    pub ocr_mode: String, // "cpu" | "0" | "webgpu:0"
    pub simd_enabled: bool,
    pub task_delay_ms: i32,
    pub frame_diff_skip: bool,
}

impl Default for PerformanceSettings {
    fn default() -> Self {
        Self {
            ocr_mode: "cpu".to_string(),
            simd_enabled: true,
            task_delay_ms: 500,
            frame_diff_skip: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GuiSettings {
    pub theme: String,
    pub language: String,
    pub background_image: String,
    pub background_opacity: f64,
    pub background_blur: f64,
    pub show_live_screen_panel: bool,
    pub show_advanced_settings: bool,
    pub hotkey_toggle_ui: String,
    pub hotkey_link_start: String,
}

impl Default for GuiSettings {
    fn default() -> Self {
        Self {
            theme: "Dark".to_string(),
            language: "zh-cn".to_string(),
            background_image: String::new(),
            background_opacity: 0.25,
            background_blur: 0.0,
            show_live_screen_panel: false,
            show_advanced_settings: false,
            hotkey_toggle_ui: String::new(),
            hotkey_link_start: "Ctrl + Shift + Alt + L".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MaaProfile {
    pub id: String,
    pub name: String,
    pub tasks: Vec<TaskNode>,
    pub connection: ConnectionSettings,
    pub timer: TimerSettings,
    pub run: RunSettings,
    pub gui: GuiSettings,
    pub notification: NotificationSettings,
    pub update: UpdateSettings,
    pub remote_control: RemoteControlSettings,
    pub third_party: ThirdPartySettings,
    pub performance: PerformanceSettings,
    pub daily_report_retention_days: i32,
}

impl Default for MaaProfile {
    fn default() -> Self {
        Self {
            id: "default".to_string(),
            name: "默认配置".to_string(),
            tasks: default_task_chain(),
            connection: ConnectionSettings::default(),
            timer: TimerSettings::default(),
            run: RunSettings::default(),
            gui: GuiSettings::default(),
            notification: NotificationSettings::default(),
            update: UpdateSettings::default(),
            remote_control: RemoteControlSettings::default(),
            third_party: ThirdPartySettings::default(),
            performance: PerformanceSettings::default(),
            daily_report_retention_days: 0,
        }
    }
}

pub fn default_task_chain() -> Vec<TaskNode> {
    vec![
        TaskNode {
            id: "wake_up".into(),
            task_type: "WakeUp".into(),
            name: "开始唤醒".into(),
            enabled: true,
            config: serde_json::to_value(WakeUpConfig::default()).unwrap(),
        },
        TaskNode {
            id: "fight_1".into(),
            task_type: "Fight".into(),
            name: "理智作战".into(),
            enabled: true,
            config: serde_json::to_value(FightConfig::default()).unwrap(),
        },
        TaskNode {
            id: "infrast".into(),
            task_type: "Infrast".into(),
            name: "基建换班".into(),
            enabled: true,
            config: serde_json::to_value(InfrastConfig::default()).unwrap(),
        },
        TaskNode {
            id: "mall".into(),
            task_type: "Mall".into(),
            name: "信用收支".into(),
            enabled: true,
            config: serde_json::to_value(MallConfig::default()).unwrap(),
        },
        TaskNode {
            id: "award".into(),
            task_type: "Award".into(),
            name: "领取奖励".into(),
            enabled: true,
            config: serde_json::to_value(AwardConfig::default()).unwrap(),
        },
        TaskNode {
            id: "recruit".into(),
            task_type: "Recruit".into(),
            name: "自动公招".into(),
            enabled: true,
            config: serde_json::to_value(RecruitConfig::default()).unwrap(),
        },
        TaskNode {
            id: "roguelike".into(),
            task_type: "Roguelike".into(),
            name: "自动肉鸽".into(),
            enabled: false,
            config: serde_json::to_value(RoguelikeConfig::default()).unwrap(),
        },
        TaskNode {
            id: "user_data_update".into(),
            task_type: "UserDataUpdate".into(),
            name: "更新数据".into(),
            enabled: true,
            config: serde_json::to_value(UserDataUpdateConfig::default()).unwrap(),
        },
    ]
}
