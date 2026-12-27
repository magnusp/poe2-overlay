//! Hotkey and capture flows behind adapter traits.
//!
//! Each flow takes a synth, clipboard, pricer and capture adapter plus a
//! callback that receives state actions. Tests drive the same functions with
//! fakes and assert the observable action sequence and call counts.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use overlay_core::craft::CraftState;
use overlay_core::item_engine::ModTable;
use overlay_core::routing::{route_price_check, PriceCheckRoute};
use overlay_core::trade::{display_name, ParsedItem, PriceResult};

use crate::platform::{ClipboardRead, InputSynth, ReadTabResult, TabCapture, read_tab_once};
use crate::state::Action;

/// Guards against overlapping checks so a re-triggered hotkey cannot spawn two
/// synth-and-search runs (ADR-0004 IP-ban safety).
#[derive(Default)]
pub struct InFlight(AtomicBool);

impl InFlight {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Enter the guard, or `None` when another check is already in flight.
    pub fn try_enter(self: &Arc<Self>) -> Option<InFlightToken> {
        if self.0.swap(true, Ordering::SeqCst) {
            None
        } else {
            Some(InFlightToken(self.clone()))
        }
    }
}

/// RAII reset of the in-flight guard.
pub struct InFlightToken(Arc<InFlight>);

impl Drop for InFlightToken {
    fn drop(&mut self) {
        self.0 .0.store(false, Ordering::SeqCst);
    }
}

/// Polling parameters for the clipboard copy wait.
#[derive(Debug, Clone, Copy)]
pub struct CopyConfig {
    pub attempts: u32,
    pub interval: Duration,
    /// Attempt index at which to re-fire the copy if nothing changed yet.
    pub refresh_at: u32,
}

impl Default for CopyConfig {
    fn default() -> Self {
        Self {
            attempts: 30,
            interval: Duration::from_millis(50),
            refresh_at: 10,
        }
    }
}

/// What the copy step found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Copied {
    Item(String),
    Nothing,
    Failed,
}

/// The pricing adapter: blocks on pricing for the worker thread and is a
/// counting fake in tests.
pub trait Pricer {
    fn price(&self, item: &ParsedItem) -> PriceResult;
}

/// Hide, synthesize the copy, poll for a changed item on the clipboard, and
/// re-check the unchanged clipboard only when it already holds an item.
pub fn copy_hovered(
    synth: &dyn InputSynth,
    clipboard: &dyn ClipboardRead,
    advanced: bool,
    config: &CopyConfig,
) -> Copied {
    let before = clipboard.read();
    if let Err(error) = synth.synth_copy(advanced) {
        eprintln!("[hotkey] synth copy failed: {error}");
        return Copied::Failed;
    }
    let mut item = None;
    for i in 0..config.attempts {
        if !config.interval.is_zero() {
            thread::sleep(config.interval);
        }
        let now = clipboard.read();
        if now != before && now.contains("Item Class:") {
            item = Some(now);
            break;
        }
        if i == config.refresh_at {
            let _ = synth.synth_copy(advanced);
        }
    }
    match item {
        Some(text) => Copied::Item(text),
        None if before.contains("Item Class:") => {
            eprintln!(
                "[hotkey] clipboard unchanged but holds an item — re-checking it (same-item re-check)"
            );
            Copied::Item(before)
        }
        None => Copied::Nothing,
    }
}

/// Run a price check: hide, copy, parse + route, then emit loading/result or
/// danger actions.
pub fn run_price_check(
    synth: &dyn InputSynth,
    clipboard: &dyn ClipboardRead,
    pricer: &dyn Pricer,
    config: &CopyConfig,
    emit: &mut dyn FnMut(Action),
) {
    emit(Action::Hide);
    let text = match copy_hovered(synth, clipboard, false, config) {
        Copied::Item(text) => text,
        Copied::Nothing => {
            emit(Action::PriceResult(PriceResult::invalid()));
            emit(Action::Show);
            return;
        }
        Copied::Failed => return,
    };
    eprintln!("[hotkey] price check: {} chars copied", text.len());
    let Some(route) = route_price_check(&text) else {
        emit(Action::PriceResult(PriceResult::invalid()));
        emit(Action::Show);
        return;
    };
    match route {
        PriceCheckRoute::Danger(report) => {
            eprintln!(
                "[hotkey] waystone danger: {:?} ({} flag(s))",
                report.level,
                report.flags.len()
            );
            emit(Action::Danger(report));
            emit(Action::Show);
        }
        PriceCheckRoute::Price(item) => {
            let name = display_name(&item);
            emit(Action::PriceLoading(name.clone()));
            emit(Action::Show);
            let result = pricer.price(&item);
            eprintln!(
                "[hotkey] {name} → {:?} ({} listings)",
                result.status,
                result.listings.len()
            );
            emit(Action::PriceResult(result));
        }
    }
}

/// Run a craft check: advanced copy, judge against the wish list, and price a
/// Skip once through the same pricer.
pub fn run_craft_check(
    synth: &dyn InputSynth,
    clipboard: &dyn ClipboardRead,
    state: &CraftState,
    table: Option<&ModTable>,
    pricer: &dyn Pricer,
    config: &CopyConfig,
    emit: &mut dyn FnMut(Action),
) {
    emit(Action::Hide);
    let result = match copy_hovered(synth, clipboard, true, config) {
        Copied::Item(text) => state.check(table, text),
        Copied::Nothing => state.nothing(table),
        Copied::Failed => return,
    };
    let level = result.verdict.as_ref().map(|v| v.level);
    eprintln!(
        "[hotkey] craft check: {} → {:?} {:?}",
        result.item, result.status, level
    );
    emit(Action::CraftResult(result));
    emit(Action::Show);
    if level != Some("skip") {
        return;
    }
    let Some(item) = state.last_item() else {
        return;
    };
    let priced = pricer.price(&item);
    eprintln!(
        "[hotkey] skip priced: {:?} ({} listings)",
        priced.status,
        priced.listings.len()
    );
    emit(Action::CraftPrice(priced));
}

/// Take one capture for a read-tab keypress and report it once; never retried.
pub fn run_read_tab(
    source: Result<&dyn TabCapture, &str>,
    emit: &mut dyn FnMut(Action),
) -> ReadTabResult {
    eprintln!("[hotkey] read tab: requesting one capture");
    let result = read_tab_once(source);
    eprintln!(
        "[hotkey] read tab: {:?} {}x{} in {} ms",
        result.status, result.width, result.height, result.millis
    );
    emit(Action::ReadTab(result.clone()));
    emit(Action::Show);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    use overlay_core::craft::CraftStatus;
    use overlay_core::danger::DangerLevel;
    use overlay_core::trade::{PriceStatus, ParsedStat};

    use crate::platform::{Frame, ReadStatus};

    struct FakeSynth {
        fail: bool,
        calls: AtomicUsize,
    }

    impl FakeSynth {
        fn ok() -> Self {
            Self { fail: false, calls: AtomicUsize::new(0) }
        }
        fn failing() -> Self {
            Self { fail: true, calls: AtomicUsize::new(0) }
        }
    }

    impl InputSynth for FakeSynth {
        fn synth_copy(&self, _advanced: bool) -> Result<(), String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.fail {
                Err("no uinput".into())
            } else {
                Ok(())
            }
        }
    }

    struct FakeClipboard {
        before: String,
        after: String,
        reads: AtomicUsize,
    }

    impl FakeClipboard {
        fn changing(after: &str) -> Self {
            Self { before: String::new(), after: after.into(), reads: AtomicUsize::new(0) }
        }
        fn unchanged(text: &str) -> Self {
            Self { before: text.into(), after: text.into(), reads: AtomicUsize::new(0) }
        }
    }

    impl ClipboardRead for FakeClipboard {
        fn read(&self) -> String {
            let n = self.reads.fetch_add(1, Ordering::SeqCst);
            if n == 0 {
                self.before.clone()
            } else {
                self.after.clone()
            }
        }
    }

    struct FakePricer {
        calls: AtomicUsize,
        result: PriceResult,
    }

    impl FakePricer {
        fn returning(result: PriceResult) -> Self {
            Self { calls: AtomicUsize::new(0), result }
        }
    }

    impl Pricer for FakePricer {
        fn price(&self, _item: &ParsedItem) -> PriceResult {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.result.clone()
        }
    }

    fn fast() -> CopyConfig {
        CopyConfig { attempts: 2, interval: Duration::ZERO, refresh_at: 1 }
    }

    fn empty_result() -> PriceResult {
        PriceResult {
            status: PriceStatus::Empty,
            item: "Item".into(),
            message: None,
            listings: Vec::new(),
            total: None,
            parsed_stats: vec![ParsedStat {
                id: "x".into(),
                text: "x".into(),
                tier: None,
                value: None,
                min: String::new(),
                max: String::new(),
                active: true,
            }],
            base_properties: Vec::new(),
            league: "Standard".into(),
            leagues: vec!["Standard".into()],
            verdict: None,
            market: None,
            stack_value: None,
        }
    }

    const WAYSTONE: &str = "Item Class: Waystones\nRarity: Rare\nDread Core\nWaystone (Tier 15)\n--------\nWaystone Tier: 15\n--------\nMonsters fire 2 additional Projectiles";

    #[test]
    fn in_flight_guard_rejects_a_duplicate_and_recovers_after_drop() {
        let guard = InFlight::new();
        let first = guard.try_enter().expect("first enters");
        assert!(guard.try_enter().is_none(), "duplicate is rejected");
        drop(first);
        assert!(guard.try_enter().is_some(), "guard resets on drop");
    }

    #[test]
    fn waystone_routes_to_danger_and_never_calls_pricing() {
        let synth = FakeSynth::ok();
        let clipboard = FakeClipboard::changing(WAYSTONE);
        let pricer = FakePricer::returning(empty_result());
        let mut actions = Vec::new();
        run_price_check(&synth, &clipboard, &pricer, &fast(), &mut |a| actions.push(a));
        assert_eq!(pricer.calls.load(Ordering::SeqCst), 0);
        assert!(actions.iter().any(|a| matches!(a, Action::Danger(report) if report.level == DangerLevel::Dangerous)));
        assert!(!actions.iter().any(|a| matches!(a, Action::PriceLoading(_))));
        assert!(actions.iter().any(|a| matches!(a, Action::Show)));
    }

    #[test]
    fn copy_failure_reports_nothing_and_never_prices() {
        let synth = FakeSynth::failing();
        let clipboard = FakeClipboard::changing(WAYSTONE);
        let pricer = FakePricer::returning(empty_result());
        let mut actions = Vec::new();
        run_price_check(&synth, &clipboard, &pricer, &fast(), &mut |a| actions.push(a));
        assert_eq!(pricer.calls.load(Ordering::SeqCst), 0);
        assert!(matches!(actions.as_slice(), [Action::Hide]));
    }

    #[test]
    fn no_copied_item_shows_invalid_without_pricing() {
        let synth = FakeSynth::ok();
        let clipboard = FakeClipboard::changing("");
        let pricer = FakePricer::returning(empty_result());
        let mut actions = Vec::new();
        run_price_check(&synth, &clipboard, &pricer, &fast(), &mut |a| actions.push(a));
        assert_eq!(pricer.calls.load(Ordering::SeqCst), 0);
        assert!(actions.iter().any(|a| matches!(a, Action::PriceResult(r) if r.status == PriceStatus::Error)));
    }

    #[test]
    fn unchanged_item_on_clipboard_is_rechecked() {
        let synth = FakeSynth::ok();
        let clipboard = FakeClipboard::unchanged(
            "Item Class: Bows\nRarity: Rare\nDoom Bow\nArtillery Bow\n--------\nItem Level: 60",
        );
        let pricer = FakePricer::returning(empty_result());
        let mut actions = Vec::new();
        run_price_check(&synth, &clipboard, &pricer, &fast(), &mut |a| actions.push(a));
        assert_eq!(pricer.calls.load(Ordering::SeqCst), 1);
        assert!(actions.iter().any(|a| matches!(a, Action::PriceResult(_))));
    }

    #[test]
    fn gear_emits_loading_then_result() {
        let synth = FakeSynth::ok();
        let clipboard = FakeClipboard::changing(
            "Item Class: Bows\nRarity: Rare\nDoom Bow\nArtillery Bow\n--------\nItem Level: 60",
        );
        let pricer = FakePricer::returning(empty_result());
        let mut actions = Vec::new();
        run_price_check(&synth, &clipboard, &pricer, &fast(), &mut |a| actions.push(a));
        assert_eq!(pricer.calls.load(Ordering::SeqCst), 1);
        let loading = actions
            .iter()
            .position(|a| matches!(a, Action::PriceLoading(_)))
            .expect("loading emitted");
        let result = actions
            .iter()
            .position(|a| matches!(a, Action::PriceResult(_)))
            .expect("result emitted");
        assert!(loading < result);
    }

    struct FakeCapture {
        result: Result<(), String>,
        calls: AtomicUsize,
    }

    impl TabCapture for FakeCapture {
        fn active_window(&self) -> Result<Frame, String> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            match &self.result {
                Ok(()) => Ok(Frame { width: 2, height: 1, rgb: vec![200; 6] }),
                Err(e) => Err(e.clone()),
            }
        }
    }

    #[test]
    fn capture_failure_is_reported_once_and_never_retried() {
        let capture = FakeCapture { result: Err("portal refused".into()), calls: AtomicUsize::new(0) };
        let mut actions = Vec::new();
        let result = run_read_tab(Ok(&capture), &mut |a| actions.push(a));
        assert_eq!(capture.calls.load(Ordering::SeqCst), 1);
        assert_eq!(result.status, ReadStatus::Failed);
        assert_eq!(result.message, "portal refused");
        assert!(actions.iter().any(|a| matches!(a, Action::ReadTab(r) if r.status == ReadStatus::Failed)));
    }

    #[test]
    fn unavailable_capture_reports_unavailable_without_attempting() {
        let mut actions = Vec::new();
        let result = run_read_tab(Err("portal is not running"), &mut |a| actions.push(a));
        assert_eq!(result.status, ReadStatus::Unavailable);
        assert_eq!(result.message, "portal is not running");
    }

    #[test]
    fn craft_check_nothing_still_opens_the_panel_with_a_message() {
        let synth = FakeSynth::ok();
        let clipboard = FakeClipboard::changing("");
        let state = CraftState::load(None);
        let pricer = FakePricer::returning(empty_result());
        let mut actions = Vec::new();
        run_craft_check(&synth, &clipboard, &state, None, &pricer, &fast(), &mut |a| actions.push(a));
        assert_eq!(pricer.calls.load(Ordering::SeqCst), 0);
        assert!(actions.iter().any(|a| matches!(a, Action::CraftResult(r) if r.status == CraftStatus::NoItem)));
    }
}
