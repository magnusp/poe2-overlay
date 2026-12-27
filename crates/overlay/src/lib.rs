//! gpui shell and platform adapters for the PoE2 overlay.
//!
//! Domain logic lives in `overlay-core`; this crate owns the gpui application,
//! layer-shell surface, Rail state/views, CLI parsing, IPC, and Linux platform
//! adapters.

pub mod app;
pub mod cli;
pub mod flow;
pub mod ipc;
pub mod overlay_spec;
pub mod platform;
pub mod portal;
pub mod state;
pub mod ui;

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use gpui::{App, AppContext, Context, Entity, FocusHandle, Focusable, KeyBinding, Window, WindowOptions, actions};
use gpui::prelude::*;
use gpui_platform::application;

use app::Services;
use overlay_spec::OverlaySpec;
use state::{Action, RailState};
use ui::text_input::TextInput;

actions!(overlay, [Dismiss]);

/// Application shell view.
pub struct OverlayShell {
    pub(crate) state: RailState,
    pub(crate) spec: OverlaySpec,
    pub(crate) services: Arc<Services>,
    pub(crate) sheet_filter: Entity<TextInput>,
    pub(crate) craft_query: Entity<TextInput>,
    pub(crate) profile_name: Entity<TextInput>,
    pub(crate) bound_inputs: HashMap<String, Entity<TextInput>>,
    pub(crate) focus_handle: FocusHandle,
}

impl OverlayShell {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        receiver: mpsc::Receiver<Action>,
        spec: OverlaySpec,
        services: Arc<Services>,
    ) -> Self {
        window.set_input_region(Some(&overlay_spec::input_region(false, &spec)));
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(20))
                .await;
            let mut actions = Vec::new();
            while let Ok(action) = receiver.try_recv() {
                actions.push(action);
            }
            if actions.is_empty() {
                continue;
            }
            if this
                .update_in(cx, |shell, window, cx| shell.apply_actions(actions, window, cx))
                .is_err()
            {
                break;
            }
        })
        .detach();

        let weak = cx.entity().downgrade();
        let sheet_filter = cx.new(|cx| TextInput::new_state(cx, "", "Filter by name, e.g. annul"));
        {
            let weak = weak.clone();
            sheet_filter.update(cx, |input, _| {
                input.set_on_change(move |text, _window, app| {
                    let _ = weak.update(app, |shell, cx| {
                        shell.state.sheet.filter = text.to_string();
                        cx.notify();
                    });
                });
            });
        }

        let craft_query =
            cx.new(|cx| TextInput::new_state(cx, "", "Add a mod by its words, e.g. chaos res"));
        {
            let weak = weak.clone();
            let services = services.clone();
            craft_query.update(cx, |input, _| {
                input.set_on_change(move |text, _window, app| {
                    let _ = weak.update(app, |shell, cx| {
                        shell.state.craft.query = text.to_string();
                        cx.notify();
                    });
                    app::craft_search(&services, text.to_string());
                });
            });
        }

        let profile_name = cx.new(|cx| TextInput::new_state(cx, "", "Profile name"));
        {
            let weak_change = weak.clone();
            let weak_submit = weak.clone();
            let services = services.clone();
            profile_name.update(cx, |input, _| {
                input.set_on_change(move |text, _window, app| {
                    let _ = weak_change.update(app, |shell, cx| {
                        shell.state.craft.profile_name = text.to_string();
                        cx.notify();
                    });
                });
                input.set_on_submit(move |_text, _window, app| {
                    let _ = weak_submit.update(app, |shell, cx| {
                        shell.submit_profile(cx);
                    });
                    let _ = &services;
                });
            });
        }

        let _ = cx.entity();
        Self {
            state: RailState::default(),
            spec,
            services,
            sheet_filter,
            craft_query,
            profile_name,
            bound_inputs: HashMap::new(),
            focus_handle,
        }
    }

    pub fn services(&self) -> &Arc<Services> {
        &self.services
    }

    /// Rebuild the per-row bound text fields for the current price result.
    pub(crate) fn rebuild_bound_inputs(&mut self, cx: &mut Context<Self>) {
        self.bound_inputs.clear();
        let weak = cx.entity().downgrade();
        let rows: Vec<(String, String, bool, String)> = {
            let mut rows = Vec::new();
            for (idx, prop) in self.state.price.base_props.iter().enumerate() {
                if !ui::view_model::is_range_prop(&prop.id) {
                    continue;
                }
                let max_bound = ui::view_model::bound_kind(prop) == "max";
                rows.push((
                    format!("prop:{idx}"),
                    prop.text.clone(),
                    max_bound,
                    if max_bound { prop.max.clone() } else { prop.min.clone() },
                ));
            }
            for (idx, stat) in self.state.price.stats.iter().enumerate() {
                let max_bound = stat.min.is_empty() && !stat.max.is_empty();
                rows.push((
                    format!("stat:{idx}"),
                    stat.text.clone(),
                    max_bound,
                    if max_bound { stat.max.clone() } else { stat.min.clone() },
                ));
            }
            rows
        };
        for (key, _text, max_bound, initial) in rows {
            let weak = weak.clone();
            let input = cx.new(|cx| TextInput::new_state(cx, initial, ""));
            let is_stat = key.starts_with("stat:");
            let idx: usize = key
                .split_once(':')
                .and_then(|(_, n)| n.parse().ok())
                .unwrap_or(0);
            input.update(cx, |input, _| {
                input.set_on_change(move |text, _window, app| {
                    let _ = weak.update(app, |shell, cx| {
                        if is_stat {
                            shell
                                .state
                                .price
                                .set_stat_bound(idx, max_bound, text.to_string());
                        } else {
                            shell
                                .state
                                .price
                                .set_prop_bound(idx, max_bound, text.to_string());
                        }
                        cx.notify();
                    });
                });
            });
            self.bound_inputs.insert(key, input);
        }
    }

    pub(crate) fn apply_actions(
        &mut self,
        actions: impl IntoIterator<Item = Action>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.state.visible;
        let mut rebuild_bounds = false;
        for action in actions {
            if matches!(
                action,
                Action::PriceResult(_) | Action::SearchAgainResult { .. } | Action::RequeryResult(_)
            ) {
                rebuild_bounds = true;
            }
            if matches!(action, Action::PriceLoading(_)) {
                self.bound_inputs.clear();
            }
            self.state.apply(action);
        }
        if rebuild_bounds {
            self.rebuild_bound_inputs(cx);
        }
        if self.state.visible != before {
            self.services
                .visible
                .store(self.state.visible, Ordering::SeqCst);
            window.set_input_region(Some(&overlay_spec::input_region(
                self.state.visible,
                &self.spec,
            )));
        }
        cx.notify();
    }
}

impl Focusable for OverlayShell {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// Run the binary: forward an action to the warm instance, or start it.
pub fn run(args: impl IntoIterator<Item = String>) -> Result<(), Box<dyn std::error::Error>> {
    match cli::parse_args(args)? {
        cli::Cli::Action(flag) => {
            ipc::forward_to_warm(flag)?;
            Ok(())
        }
        cli::Cli::Run => {
            let (tx, rx) = mpsc::channel();
            let services = app::build_services(tx);
            app::start_listener(services.clone())?;
            portal::start(services.clone());

            application().run(|cx: &mut App| {
                let mut bindings = ui::text_input::key_bindings();
                bindings.push(KeyBinding::new("escape", Dismiss, None));
                cx.bind_keys(bindings);
                let spec = OverlaySpec::default();
                let options: WindowOptions = spec.window_options(None, cx, false);
                cx.open_window(options, move |window, cx| {
                    cx.new(|cx| OverlayShell::new(window, cx, rx, spec.clone(), services.clone()))
                })
                .detach_and_log_err(cx);
            });
            Ok(())
        }
    }
}
