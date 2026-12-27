//! Warm application services and flag dispatch.
//!
//! The listener thread hands flags to [`dispatch`], which spawns short worker
//! threads for the blocking copy/poll/pricing flow and sends [`Action`] values
//! back to the gpui state on the UI thread.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock, mpsc};
use std::thread;
use std::time::Duration;

use overlay_core::cheatsheet::cheatsheet;
use overlay_core::craft::{CraftState, EntryIn, ProfileAction};
use overlay_core::item_engine::ModTable;
use overlay_core::mod_data::{self, LoadOutcome};
use overlay_core::trade::{ParsedItem, PriceResult, Pricing};
use tokio::runtime::Runtime;

use crate::cli::Flag;
use crate::flow::{self, CopyConfig, InFlight, Pricer};
use crate::ipc;
use crate::platform::{
    Capturer, ClipboardWrite, SystemClipboard, TabCapture, UinputSynth, WaylandClipboard,
};
use crate::state::Action;

/// Shared services for the warm process.
pub struct Services {
    pub tx: mpsc::Sender<Action>,
    pub runtime: Arc<Runtime>,
    pub pricing: Arc<Pricing>,
    pub craft: Arc<CraftState>,
    pub synth: Option<Arc<UinputSynth>>,
    pub clipboard: Arc<SystemClipboard>,
    pub clip_write: Option<Arc<WaylandClipboard>>,
    pub capture: Result<Arc<Capturer>, String>,
    pub mod_data: Arc<RwLock<Option<Arc<ModTable>>>>,
    pub in_flight: Arc<InFlight>,
    pub copy_config: CopyConfig,
    pub visible: Arc<AtomicBool>,
}

impl Services {
    fn table(&self) -> Option<Arc<ModTable>> {
        self.mod_data.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

struct BlockingPricer {
    runtime: Arc<Runtime>,
    pricing: Arc<Pricing>,
}

impl Pricer for BlockingPricer {
    fn price(&self, item: &ParsedItem) -> PriceResult {
        self.runtime.block_on(self.pricing.price(item))
    }
}

fn data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
        return Some(PathBuf::from(dir).join("io.olund.poe2overlay"));
    }
    std::env::var_os("HOME").map(|home| {
        PathBuf::from(home)
            .join(".local/share")
            .join("io.olund.poe2overlay")
    })
}

fn cache_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("XDG_CACHE_HOME") {
        return Some(PathBuf::from(dir).join("io.olund.poe2overlay"));
    }
    std::env::var_os("HOME").map(|home| {
        PathBuf::from(home)
            .join(".cache")
            .join("io.olund.poe2overlay")
    })
}

/// Build the warm services, start the mod-table refresh and capture/input probes.
pub fn build_services(tx: mpsc::Sender<Action>) -> Arc<Services> {
    let runtime = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio runtime builds"),
    );
    let pricing = Arc::new(Pricing::new());
    let craft = Arc::new(CraftState::load(data_dir()));

    let synth = match UinputSynth::build() {
        Ok(s) => Some(Arc::new(s)),
        Err(error) => {
            eprintln!("[hotkey] input synth unavailable ({error}); item copy disabled");
            None
        }
    };
    let clip_write = match WaylandClipboard::build() {
        Ok(clip) => Some(Arc::new(clip)),
        Err(error) => {
            eprintln!("[clipboard] cannot use Wayland clipboard ({error}); regex copy disabled");
            None
        }
    };
    let capture = Capturer::probe()
        .map(Arc::new)
        .map_err(|error| {
            eprintln!("[capture] unavailable: {error}");
            error
        });
    let mod_data = Arc::new(RwLock::new(None));
    if let Some(dir) = cache_dir() {
        let runtime = runtime.clone();
        let client = pricing.client();
        let table_slot = mod_data.clone();
        thread::spawn(move || {
            let outcome = runtime.block_on(mod_data::load_or_refresh(
                &dir,
                &client,
                mod_data::now(),
            ));
            let table = match outcome {
                LoadOutcome::Fresh(t) | LoadOutcome::Downloaded(t) => Some(t),
                LoadOutcome::CachedAfterFailure(t, error) => {
                    eprintln!("[mods] mod data download failed ({error}); keeping the cached table");
                    Some(t)
                }
                LoadOutcome::None(error) => {
                    eprintln!("[mods] mod data download failed ({error}); no table yet");
                    None
                }
            };
            if let Some(t) = &table {
                eprintln!(
                    "[mods] mod table for game version {}: {} classes, {} mods, {} essences",
                    t.game_version,
                    t.classes.len(),
                    t.mods.len(),
                    t.essences.len()
                );
            } else {
                eprintln!("[mods] no mod table yet");
            }
            *table_slot.write().unwrap_or_else(|e| e.into_inner()) = table.map(Arc::new);
        });
    } else {
        eprintln!("[mods] no cache folder; mod table disabled");
    }

    Arc::new(Services {
        tx,
        runtime,
        pricing,
        craft,
        synth,
        clipboard: Arc::new(SystemClipboard),
        clip_write,
        capture,
        mod_data,
        in_flight: InFlight::new(),
        copy_config: CopyConfig::default(),
        visible: Arc::new(AtomicBool::new(false)),
    })
}

/// Dispatch one action flag from IPC. Fast actions update state immediately;
/// check flows run on worker threads.
pub fn dispatch(services: &Arc<Services>, flag: Flag) {
    match flag {
        Flag::Hide => {
            services.visible.store(false, Ordering::SeqCst);
            let _ = services.tx.send(Action::Hide);
        }
        Flag::PriceCheck => {
            let Some(token) = services.in_flight.try_enter() else {
                eprintln!("[hotkey] price check already in flight; ignoring re-trigger");
                return;
            };
            let Some(synth) = services.synth.clone() else {
                eprintln!("[hotkey] synth device unavailable (is /dev/uinput writable?)");
                return;
            };
            let services = services.clone();
            thread::spawn(move || {
                let _token = token;
                let pricer = BlockingPricer {
                    runtime: services.runtime.clone(),
                    pricing: services.pricing.clone(),
                };
                let tx = services.tx.clone();
                flow::run_price_check(
                    synth.as_ref(),
                    services.clipboard.as_ref(),
                    &pricer,
                    &services.copy_config,
                    &mut |action| {
                        update_visible(&services.visible, &action);
                        let _ = tx.send(action);
                    },
                );
            });
        }
        Flag::CraftCheck => {
            let Some(token) = services.in_flight.try_enter() else {
                eprintln!("[hotkey] a check is already in flight; ignoring re-trigger");
                return;
            };
            let Some(synth) = services.synth.clone() else {
                eprintln!("[hotkey] synth device unavailable (is /dev/uinput writable?)");
                return;
            };
            let services = services.clone();
            thread::spawn(move || {
                let _token = token;
                let table = services.table();
                let pricer = BlockingPricer {
                    runtime: services.runtime.clone(),
                    pricing: services.pricing.clone(),
                };
                let tx = services.tx.clone();
                flow::run_craft_check(
                    synth.as_ref(),
                    services.clipboard.as_ref(),
                    &services.craft,
                    table.as_deref(),
                    &pricer,
                    &services.copy_config,
                    &mut |action| {
                        update_visible(&services.visible, &action);
                        let _ = tx.send(action);
                    },
                );
            });
        }
        Flag::ReadTab => {
            let Some(token) = services.in_flight.try_enter() else {
                eprintln!("[hotkey] a check is already in flight; ignoring re-trigger");
                return;
            };
            let services = services.clone();
            thread::spawn(move || {
                let _token = token;
                let was_visible = services.visible.swap(false, Ordering::SeqCst);
                let _ = services.tx.send(Action::Hide);
                if was_visible {
                    thread::sleep(Duration::from_millis(100));
                }
                let source = match &services.capture {
                    Ok(capturer) => Ok(capturer.as_ref() as &dyn TabCapture),
                    Err(error) => Err(error.as_str()),
                };
                let tx = services.tx.clone();
                flow::run_read_tab(source, &mut |action| {
                    update_visible(&services.visible, &action);
                    let _ = tx.send(action);
                });
            });
        }
        Flag::Runes => {
            services.visible.store(true, Ordering::SeqCst);
            let _ = services.tx.send(Action::SelectTool(crate::state::Tool::Sheet));
            let _ = services.tx.send(Action::Show);
            load_sheet(services, String::new());
        }
        Flag::Regex => {
            services.visible.store(true, Ordering::SeqCst);
            let _ = services.tx.send(Action::CheatsheetLoaded(cheatsheet()));
            let _ = services.tx.send(Action::SelectTool(crate::state::Tool::Regex));
            let _ = services.tx.send(Action::Show);
        }
    }
}

fn update_visible(visible: &AtomicBool, action: &Action) {
    match action {
        Action::Show => visible.store(true, Ordering::SeqCst),
        Action::Hide => visible.store(false, Ordering::SeqCst),
        _ => {}
    }
}

/// Load a price-sheet category on a worker thread.
pub fn load_sheet(services: &Arc<Services>, category: String) {
    let services = services.clone();
    thread::spawn(move || {
        let sheet = services
            .runtime
            .block_on(services.pricing.price_sheet(&category));
        let _ = services.tx.send(Action::SheetLoaded(sheet));
    });
}

/// Refresh the league and rates for the status line.
pub fn refresh_market(services: &Arc<Services>) {
    let services = services.clone();
    thread::spawn(move || {
        let market = services.runtime.block_on(services.pricing.market());
        let _ = services.tx.send(Action::Market(market));
    });
}

/// Start the Unix-socket listener on the warm thread; returns the bound
/// listener. A second no-arg invocation gets a clean "already running" error.
pub fn start_listener(services: Arc<Services>) -> Result<(), ipc::IpcError> {
    let path = ipc::default_socket_path()?;
    let listener = ipc::Listener::bind(&path)?;
    eprintln!("[ipc] listening at {}", listener.path().display());
    thread::spawn(move || {
        listener.serve(move |flag| dispatch(&services, flag));
    });
    Ok(())
}

/// Re-run the last price check with edited filters. `previous` is the old
/// verdict text when this is a "Search again".
pub fn requery(services: &Arc<Services>, request: crate::state::RequeryRequest, previous: Option<String>) {
    let services = services.clone();
    thread::spawn(move || {
        let result = services.runtime.block_on(services.pricing.requery(
            request.league,
            request.parsed_stats,
            request.base_properties,
        ));
        let _ = services.tx.send(Action::SearchAgainResult { previous, result });
    });
}

/// Switch league: update the pricing override, refresh the market, and reload
/// the sheet category when requested.
pub fn set_league(services: &Arc<Services>, league: String, reload_sheet: Option<String>) {
    let services = services.clone();
    thread::spawn(move || {
        services.pricing.set_league(Some(league));
        let market = services.runtime.block_on(services.pricing.market());
        let _ = services.tx.send(Action::Market(market));
        if let Some(category) = reload_sheet {
            let sheet = services.runtime.block_on(services.pricing.price_sheet(&category));
            let _ = services.tx.send(Action::SheetLoaded(sheet));
        }
        let _ = services.tx.send(Action::LeagueBusy(false));
    });
}

pub fn craft_current(services: &Services) {
    let table = services.table();
    let result = services.craft.current(table.as_deref());
    let _ = services.tx.send(Action::CraftResult(result));
}

pub fn craft_set_entries(services: &Services, entries: Vec<EntryIn>) {
    let table = services.table();
    let result = services.craft.set_entries(table.as_deref(), entries);
    let _ = services.tx.send(Action::CraftResult(result));
}

pub fn craft_set_worn(services: &Services, replace: Option<usize>) {
    let table = services.table();
    let result = services.craft.set_worn(table.as_deref(), replace);
    let _ = services.tx.send(Action::CraftResult(result));
}

pub fn craft_profile(services: &Services, action: ProfileAction, name: String) {
    let table = services.table();
    let result = services.craft.profile(table.as_deref(), action, &name);
    let _ = services.tx.send(Action::CraftResult(result));
}

pub fn craft_search(services: &Services, query: String) {
    let table = services.table();
    let hits = services.craft.search(table.as_deref(), &query);
    let _ = services.tx.send(Action::CraftHits(hits));
}

pub fn craft_refresh_data(services: &Arc<Services>) {
    let services = services.clone();
    thread::spawn(move || {
        let mut result = {
            let table = services.table();
            services.craft.current(table.as_deref())
        };
        let outcome = match cache_dir() {
            Some(dir) => services.runtime.block_on(mod_data::refresh_now(
                &dir,
                &services.pricing.client(),
                mod_data::now(),
            )),
            None => Err("no cache folder".to_string()),
        };
        match outcome {
            Ok(table) => {
                result.notice = Some(format!(
                    "Downloaded the mod data for game version {}.",
                    table.game_version
                ));
                *services.mod_data.write().unwrap_or_else(|e| e.into_inner()) =
                    Some(Arc::new(table));
            }
            Err(error) => {
                result.notice = Some(format!(
                    "Download failed ({error}); the mod data in use stays."
                ));
            }
        }
        let _ = services.tx.send(Action::CraftResult(result));
    });
}

/// Write a cheat-sheet pattern to the Wayland clipboard and report the copy state.
pub fn copy_regex(services: &Arc<Services>, regex: String) {
    let services = services.clone();
    thread::spawn(move || {
        let action = match &services.clip_write {
            Some(clip) => match clip.write(&regex) {
                Ok(()) => Action::RegexCopied(regex),
                Err(error) => Action::RegexCopyFailed(error),
            },
            None => Action::RegexCopyFailed("Wayland clipboard is unavailable".into()),
        };
        let _ = services.tx.send(action);
    });
}
