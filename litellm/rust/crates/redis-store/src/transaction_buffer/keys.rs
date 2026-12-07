#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    strum::IntoStaticStr,
    strum::EnumString,
    strum::VariantArray,
)]
pub enum LegacyQueue {
    #[strum(serialize = "litellm_spend_logs_buffer")]
    SpendLogs,
    #[strum(serialize = "litellm_spend_update_buffer")]
    Balances,
    #[strum(serialize = "litellm_daily_spend_update_buffer")]
    DailyUser,
    #[strum(serialize = "litellm_daily_team_spend_update_buffer")]
    DailyTeam,
    #[strum(serialize = "litellm_daily_org_spend_update_buffer")]
    DailyOrg,
    #[strum(serialize = "litellm_daily_end_user_spend_update_buffer")]
    DailyEndUser,
    #[strum(serialize = "litellm_daily_tag_spend_update_buffer")]
    DailyTag,
    #[strum(serialize = "litellm_daily_agent_spend_update_buffer")]
    DailyAgent,
    #[strum(serialize = "litellm_daily_customer_member_spend_update_buffer")]
    DailyCustomerMember,
    #[strum(serialize = "litellm_window_spend_update_buffer")]
    Window,
}
