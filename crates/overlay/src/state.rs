//! Pure Rail state reducer. UI renders this state; flags, hotkeys, IPC and
//! async flows map to actions applied here.

use overlay_core::cheatsheet::Cheatsheet;
use overlay_core::craft::{CraftResult, FamilyView};
use overlay_core::danger::DangerReport;
use overlay_core::trade::{BaseProp, Market, ParsedStat, PriceResult, PriceSheet, PriceStatus};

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
        }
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
