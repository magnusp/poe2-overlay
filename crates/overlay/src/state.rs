//! Pure Rail state reducer. UI renders this state; flags, hotkeys, IPC and
//! async flows map to actions applied here.

use overlay_core::cheatsheet::Cheatsheet;
use overlay_core::craft::{CraftResult, FamilyView};
use overlay_core::danger::DangerReport;
use overlay_core::trade::{BaseProp, Market, ParsedStat, PriceResult, PriceSheet, PriceStatus};
use serde::{Deserialize, Serialize};

use crate::platform::ReadTabResult;

/// The five tools on the rail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Price,
    Craft,
    Sheet,
    Waystone,
    Regex,
}

impl Tool {
    pub const ALL: [Tool; 5] = [
        Tool::Price,
        Tool::Craft,
        Tool::Sheet,
        Tool::Waystone,
        Tool::Regex,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Price => "Price",
            Tool::Craft => "Craft",
            Tool::Sheet => "Sheet",
            Tool::Waystone => "Waystone",
            Tool::Regex => "Regex",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct PricePanel {
    pub item_name: String,
    pub loading: bool,
    pub busy: bool,
    pub result: Option<PriceResult>,
    pub stats: Vec<ParsedStat>,
    pub base_props: Vec<BaseProp>,
    pub filters_open: bool,
    pub prev_verdict: Option<String>,
    pub rate_wait: u64,
}

#[derive(Debug, Clone, Default)]
pub struct WaystonePanel {
    pub report: Option<DangerReport>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileEdit {
    New,
    Rename,
}

#[derive(Debug, Clone, Default)]
pub struct CraftPanel {
    pub result: Option<CraftResult>,
    pub price: Option<PriceResult>,
    pub read_tab: Option<ReadTabResult>,
    pub busy: bool,
    pub query: String,
    pub hits: Vec<FamilyView>,
    pub profile_edit: Option<ProfileEdit>,
    pub profile_name: String,
}

#[derive(Debug, Clone, Default)]
pub struct SheetPanel {
    pub sheet: Option<PriceSheet>,
    pub filter: String,
    pub busy: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RegexPanel {
    pub cheatsheet: Option<Cheatsheet>,
    pub copied: Option<String>,
    pub copy_error: Option<String>,
}

/// The filters carried from a price result into a requery.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequeryRequest {
    pub league: String,
    pub parsed_stats: Vec<ParsedStat>,
    pub base_properties: Vec<BaseProp>,
}

impl PricePanel {
    pub fn requery_request(&self, league: &str) -> RequeryRequest {
        RequeryRequest {
            league: league.to_string(),
            parsed_stats: self.stats.clone(),
            base_properties: self.base_props.clone(),
        }
    }

    pub fn toggle_stat(&mut self, index: usize) {
        if let Some(stat) = self.stats.get_mut(index) {
            stat.active = !stat.active;
        }
    }

    pub fn toggle_prop(&mut self, index: usize) {
        if let Some(prop) = self.base_props.get_mut(index) {
            prop.active = !prop.active;
        }
    }

    pub fn set_stat_bound(&mut self, index: usize, max: bool, value: String) {
        if let Some(stat) = self.stats.get_mut(index) {
            if max {
                stat.max = value;
            } else {
                stat.min = value;
            }
        }
    }

    pub fn set_prop_bound(&mut self, index: usize, max: bool, value: String) {
        if let Some(prop) = self.base_props.get_mut(index) {
            if max {
                prop.max = value;
            } else {
                prop.min = value;
            }
        }
    }

    pub fn verdict_text(&self) -> Option<String> {
        self.result
            .as_ref()?
            .verdict
            .as_ref()
            .map(overlay_core::price_axis::verdict_text)
    }
}

/// The whole Rail state.
#[derive(Debug, Clone)]
pub struct RailState {
    pub visible: bool,
    pub active_tool: Tool,
    pub price: PricePanel,
    pub waystone: WaystonePanel,
    pub craft: CraftPanel,
    pub sheet: SheetPanel,
    pub regex: RegexPanel,
    pub market: Option<Market>,
    pub selected_league: String,
    pub league_busy: bool,
}

impl Default for RailState {
    fn default() -> Self {
        Self {
            visible: false,
            active_tool: Tool::Price,
            price: PricePanel::default(),
            waystone: WaystonePanel::default(),
            craft: CraftPanel::default(),
            sheet: SheetPanel::default(),
            regex: RegexPanel::default(),
            market: None,
            selected_league: String::new(),
            league_busy: false,
        }
    }
}

/// State transitions emitted by flags and async workers.
#[derive(Debug, Clone)]
pub enum Action {
    Show,
    Hide,
    SelectTool(Tool),
    PriceLoading(String),
    PriceResult(PriceResult),
    Danger(DangerReport),
    CraftResult(CraftResult),
    CraftPrice(PriceResult),
    ReadTab(ReadTabResult),
    Market(Market),
    SheetLoaded(PriceSheet),
    CheatsheetLoaded(Cheatsheet),
    LeagueSelected(String),
    SetPriceBusy(bool),
    RequeryResult(PriceResult),
    SearchAgainResult { previous: Option<String>, result: PriceResult },
    SheetBusy(bool),
    LeagueBusy(bool),
    CraftBusy(bool),
    CraftQuery(String),
    CraftHits(Vec<FamilyView>),
    CraftProfileEdit(Option<ProfileEdit>),
    CraftProfileName(String),
    RegexCopied(String),
    RegexCopyFailed(String),
}

impl RailState {
    pub fn apply(&mut self, action: Action) {
        match action {
            Action::Show => self.visible = true,
            Action::Hide => self.visible = false,
            Action::SelectTool(tool) => self.active_tool = tool,
            Action::PriceLoading(name) => {
                self.active_tool = Tool::Price;
                let rate_wait = self.price.rate_wait;
                self.price = PricePanel {
                    item_name: name,
                    loading: true,
                    rate_wait,
                    ..Default::default()
                };
            }
            Action::PriceResult(result) => {
                self.active_tool = Tool::Price;
                self.apply_price_result(result);
                self.price.loading = false;
                self.price.busy = false;
            }
            Action::Danger(report) => {
                self.active_tool = Tool::Waystone;
                self.waystone.report = Some(report);
            }
            Action::CraftResult(result) => {
                self.active_tool = Tool::Craft;
                self.craft.result = Some(result);
                self.craft.price = None;
                self.craft.read_tab = None;
                self.craft.query.clear();
                self.craft.hits.clear();
                self.craft.profile_edit = None;
                self.craft.profile_name.clear();
            }
            Action::CraftPrice(result) => {
                self.craft.price = Some(result.clone());
                self.apply_price_result(result);
            }
            Action::ReadTab(result) => {
                self.active_tool = Tool::Craft;
                self.craft.read_tab = Some(result);
            }
            Action::Market(market) => self.apply_market(market),
            Action::SheetLoaded(sheet) => {
                if self
                    .sheet
                    .sheet
                    .as_ref()
                    .is_some_and(|old| old.category != sheet.category)
                {
                    self.sheet.filter.clear();
                }
                self.apply_market(sheet.market.clone());
                self.sheet.sheet = Some(sheet);
                self.sheet.busy = false;
            }
            Action::CheatsheetLoaded(cheatsheet) => {
                self.regex.cheatsheet = Some(cheatsheet);
            }
            Action::LeagueSelected(league) => self.selected_league = league,
            Action::SetPriceBusy(busy) => self.price.busy = busy,
            Action::RequeryResult(result) => {
                self.apply_price_result(result);
                self.price.busy = false;
            }
            Action::SearchAgainResult { previous, result } => {
                self.finish_search_again(previous, result);
            }
            Action::SheetBusy(busy) => self.sheet.busy = busy,
            Action::LeagueBusy(busy) => self.league_busy = busy,
            Action::CraftBusy(busy) => self.craft.busy = busy,
            Action::CraftQuery(query) => self.craft.query = query,
            Action::CraftHits(hits) => self.craft.hits = hits,
            Action::CraftProfileEdit(edit) => self.craft.profile_edit = edit,
            Action::CraftProfileName(name) => self.craft.profile_name = name,
            Action::RegexCopied(regex) => {
                self.regex.copied = Some(regex);
                self.regex.copy_error = None;
            }
            Action::RegexCopyFailed(error) => {
                self.regex.copy_error = Some(error);
                self.regex.copied = None;
            }
        }
    }

    /// "Search again": remember the current range before starting a requery.
    pub fn begin_search_again(&mut self) -> Option<String> {
        if self.price.result.is_none() || self.price.busy {
            return None;
        }
        self.price.busy = true;
        self.price.verdict_text()
    }

    /// Apply a requery result; keep the old range beside the new one, struck
    /// through, only when both exist and differ.
    pub fn finish_search_again(&mut self, previous: Option<String>, result: PriceResult) {
        self.apply_price_result(result);
        self.price.busy = false;
        let after = self.price.verdict_text();
        self.price.prev_verdict = match (previous, after) {
            (Some(before), Some(after)) if before != after => Some(before),
            _ => None,
        };
    }

    pub fn apply_price_result(&mut self, result: PriceResult) {
        if result.status == PriceStatus::RateLimited {
            let secs = result
                .message
                .as_deref()
                .and_then(|m| {
                    let at = m.find("wait ")? + 5;
                    let digits: String = m[at..].chars().take_while(char::is_ascii_digit).collect();
                    digits.parse::<u64>().ok()
                })
                .unwrap_or(0);
            self.price.rate_wait = secs;
        } else {
            self.price.rate_wait = 0;
        }
        self.price.item_name = result.item.clone();
        self.price.stats = result.parsed_stats.clone();
        self.price.base_props = result.base_properties.clone();
        if let Some(market) = result.market.clone() {
            self.apply_market(market);
        }
        self.price.result = Some(result);
    }

    pub fn apply_market(&mut self, market: Market) {
        if self.selected_league.is_empty() || self.selected_league != market.league {
            self.selected_league = market.league.clone();
        }
        self.market = Some(market);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use overlay_core::danger::{DangerLevel, DangerReport};
    use overlay_core::craft::CraftResult;

    fn price_result(item: &str, status: PriceStatus) -> PriceResult {
        PriceResult {
            status,
            item: item.into(),
            message: None,
            listings: Vec::new(),
            total: None,
            parsed_stats: Vec::new(),
            base_properties: Vec::new(),
            league: "Standard".into(),
            leagues: vec!["Standard".into()],
            verdict: None,
            market: None,
            stack_value: None,
        }
    }

    #[test]
    fn starts_hidden_and_show_hide_toggle_visibility() {
        let mut state = RailState::default();
        assert!(!state.visible);
        state.apply(Action::Show);
        assert!(state.visible);
        state.apply(Action::Hide);
        assert!(!state.visible);
    }

    #[test]
    fn switching_tools_keeps_each_tools_last_content() {
        let mut state = RailState::default();
        state.apply(Action::PriceResult(price_result("Bow", PriceStatus::Empty)));
        state.apply(Action::Danger(DangerReport {
            item: "Waystone".into(),
            level: DangerLevel::Safe,
            flags: Vec::new(),
            unflagged: 2,
        }));
        assert_eq!(state.active_tool, Tool::Waystone);
        state.apply(Action::SelectTool(Tool::Price));
        assert_eq!(state.active_tool, Tool::Price);
        assert_eq!(state.price.result.as_ref().unwrap().item, "Bow");
        state.apply(Action::SelectTool(Tool::Waystone));
        assert_eq!(state.waystone.report.as_ref().unwrap().unflagged, 2);
    }

    #[test]
    fn price_loading_then_result_replaces_the_price_panel() {
        let mut state = RailState::default();
        state.apply(Action::PriceResult(price_result("Old", PriceStatus::Empty)));
        state.apply(Action::PriceLoading("New".into()));
        assert_eq!(state.active_tool, Tool::Price);
        assert!(state.price.loading);
        assert_eq!(state.price.item_name, "New");
        assert!(state.price.result.is_none());
        state.apply(Action::PriceResult(price_result("New", PriceStatus::Success)));
        assert!(!state.price.loading);
        assert_eq!(state.price.result.as_ref().unwrap().item, "New");
    }

    #[test]
    fn craft_result_opens_craft_and_clears_a_previous_skip_price() {
        let mut state = RailState::default();
        state.apply(Action::SelectTool(Tool::Price));
        state.apply(Action::CraftPrice(price_result("Skip", PriceStatus::Empty)));
        assert_eq!(state.active_tool, Tool::Price);
        let mut craft = CraftResult {
            status: overlay_core::craft::CraftStatus::Empty,
            message: None,
            notice: None,
            item: "Bow".into(),
            rarity: "Rare".into(),
            slot: None,
            slot_name: String::new(),
            verdict: None,
            moves: None,
            dps: None,
            worn: Vec::new(),
            worn_max: 0,
            is_worn: false,
            profiles: Vec::new(),
            profile: String::new(),
            list_error: None,
            game_version: None,
        };
        craft.item = "Bow".into();
        state.apply(Action::CraftResult(craft));
        assert_eq!(state.active_tool, Tool::Craft);
        assert!(state.craft.price.is_none());
        assert_eq!(state.craft.result.as_ref().unwrap().item, "Bow");
    }

    #[test]
    fn sheet_and_regex_state_are_retained_across_tool_switches() {
        use overlay_core::cheatsheet::cheatsheet;
        use overlay_core::trade::{Market, PriceSheet};
        let mut state = RailState::default();
        let sheet = PriceSheet {
            league: "Standard".into(),
            category: "Runes".into(),
            groups: Vec::new(),
            entries: Vec::new(),
            rates: None,
            market: Market {
                league: "Standard".into(),
                leagues: vec!["Standard".into()],
                divine: None,
                chaos: None,
                rates_age_mins: None,
                rates_source: Some(overlay_core::trade::RateSource::Ninja),
            },
        };
        state.apply(Action::SheetLoaded(sheet));
        state.apply(Action::CheatsheetLoaded(cheatsheet()));
        assert_eq!(state.sheet.sheet.as_ref().unwrap().category, "Runes");
        assert!(state.regex.cheatsheet.is_some());
        state.apply(Action::SelectTool(Tool::Price));
        assert_eq!(state.sheet.sheet.as_ref().unwrap().category, "Runes");
        assert!(state.regex.cheatsheet.is_some());
    }

    #[test]
    fn regex_copy_action_sets_copied_label_or_error() {
        let mut state = RailState::default();
        state.apply(Action::RegexCopied("resistance".into()));
        assert_eq!(state.regex.copied.as_deref(), Some("resistance"));
        assert_eq!(state.regex.copy_error, None);
        state.apply(Action::RegexCopyFailed("no Wayland".into()));
        assert_eq!(state.regex.copied, None);
        assert_eq!(state.regex.copy_error.as_deref(), Some("no Wayland"));
    }

    #[test]
    fn price_filter_edits_round_trip_into_the_requery_payload() {
        use overlay_core::trade::{BaseProp, ParsedStat};
        let mut state = RailState::default();
        let result = PriceResult {
            status: PriceStatus::Success,
            item: "Bow".into(),
            message: None,
            listings: Vec::new(),
            total: None,
            parsed_stats: vec![
                ParsedStat {
                    id: "stat.hp".into(),
                    text: "+89 to maximum Life".into(),
                    tier: None,
                    value: Some(89.0),
                    min: "71".into(),
                    max: String::new(),
                    active: true,
                },
                ParsedStat {
                    id: "stat.cr".into(),
                    text: "+45% to Cold Resistance".into(),
                    tier: None,
                    value: Some(45.0),
                    min: "36".into(),
                    max: String::new(),
                    active: false,
                },
            ],
            base_properties: vec![BaseProp {
                id: "dps".into(),
                text: "Total DPS 235.8".into(),
                value: "235.8".into(),
                min: "212".into(),
                max: String::new(),
                active: true,
            }],
            league: "Standard".into(),
            leagues: vec!["Standard".into()],
            verdict: None,
            market: None,
            stack_value: None,
        };
        state.apply(Action::PriceResult(result));
        state.price.toggle_stat(1);
        state.price.set_stat_bound(0, false, "80".into());
        state.price.set_prop_bound(0, false, "200".into());
        state.price.toggle_prop(0);
        let request = state.price.requery_request("Standard");
        assert_eq!((request.parsed_stats[0].min.as_str(), request.parsed_stats[1].active, request.base_properties[0].active), ("80", true, false));
        let json = serde_json::to_string(&request).unwrap();
        let round: super::RequeryRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(round, request);
    }

    #[test]
    fn search_again_keeps_the_previous_verdict_only_when_it_changed() {
        use overlay_core::trade::{Listing, Verdict};
        fn with_verdict(low: f64, high: f64) -> PriceResult {
            let mut r = price_result("Bow", PriceStatus::Success);
            r.listings = vec![Listing {
                display: format!("{low} E"),
                exalt_val: low,
                age: "1h".into(),
                age_hours: Some(1.0),
            }];
            r.verdict = Some(Verdict {
                low,
                high,
                low_display: format!("{low} E"),
                high_display: format!("{high} E"),
                left_out: 0,
                left_out_from: None,
            });
            r
        }
        let mut state = RailState::default();
        state.apply(Action::PriceResult(with_verdict(40.0, 45.0)));
        let before = state.begin_search_again().expect("has before");
        assert!(state.price.busy);
        state.finish_search_again(Some(before), with_verdict(50.0, 55.0));
        assert_eq!(state.price.prev_verdict.as_deref(), Some("40–45 E"));
        // A requery with an unchanged range shows no struck-through previous range.
        let before = state.begin_search_again().expect("has before");
        state.finish_search_again(Some(before), with_verdict(50.0, 55.0));
        assert_eq!(state.price.prev_verdict, None);
    }

    #[test]
    fn rate_limit_result_arms_the_countdown() {
        let mut result = price_result("Bow", PriceStatus::RateLimited);
        result.message = Some("Rate limit approaching — wait 42s".into());
        let mut state = RailState::default();
        state.apply(Action::PriceResult(result));
        assert_eq!(state.price.rate_wait, 42);
    }

    #[test]
    fn read_tab_opens_craft_and_keeps_the_note() {
        let mut state = RailState::default();
        state.apply(Action::ReadTab(ReadTabResult {
            status: crate::platform::ReadStatus::Failed,
            message: "no screen".into(),
            width: 0,
            height: 0,
            millis: 0,
        }));
        assert_eq!(state.active_tool, Tool::Craft);
        assert_eq!(state.craft.read_tab.as_ref().unwrap().message, "no screen");
    }
}
