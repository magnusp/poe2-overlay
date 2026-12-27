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
pub mod state;
pub mod ui;

use std::sync::{Arc, mpsc};
use std::time::Duration;

use gpui::{
    App, AppContext, Context, FontWeight, IntoElement, ParentElement, Render, Styled, Window,
    WindowOptions, div, prelude::*, px,
};
use gpui_platform::application;

use app::Services;
use overlay_spec::OverlaySpec;
use state::{Action, RailState, Tool};
use ui::theme;

/// Application shell view.
pub struct OverlayShell {
    pub state: RailState,
    spec: OverlaySpec,
    services: Arc<Services>,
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

        Self {
            state: RailState::default(),
            spec,
            services,
        }
    }

    pub fn services(&self) -> &Arc<Services> {
        &self.services
    }

    fn apply_actions(
        &mut self,
        actions: impl IntoIterator<Item = Action>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = self.state.visible;
        for action in actions {
            self.state.apply(action);
        }
        if self.state.visible != before {
            self.services
                .visible
                .store(self.state.visible, std::sync::atomic::Ordering::SeqCst);
            window.set_input_region(Some(&overlay_spec::input_region(
                self.state.visible,
                &self.spec,
            )));
        }
        cx.notify();
    }
}

impl Render for OverlayShell {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        if !self.state.visible {
            return div()
                .size_full()
                .bg(gpui::rgba(0x00000000))
                .into_any_element();
        }

        let tools = Tool::ALL;

        div()
            .size_full()
            .p(px(overlay_spec::FRAME_INSET))
            .flex()
            .bg(theme::rgb(theme::surfaces::PANEL))
            .text_color(theme::rgb(theme::text::BODY))
            .text_size(px(theme::type_scale::BODY_SIZE))
            .font_weight(FontWeight::NORMAL)
            .child(
                div()
                    .size_full()
                    .flex()
                    .border_1()
                    .border_color(theme::rgb(theme::surfaces::BORDER_BASE))
                    .child(
                        div()
                            .w(px(theme::layout::RAIL_WIDTH))
                            .h_full()
                            .flex()
                            .flex_col()
                            .bg(theme::rgb(theme::surfaces::CHROME))
                            .border_r_1()
                            .border_color(theme::rgb(theme::surfaces::BORDER_SUBTLE))
                            .children(tools.into_iter().map(|tool| {
                                let selected = tool == self.state.active_tool;
                                div()
                                    .px(px(4.0))
                                    .py(px(8.0))
                                    .text_size(px(11.0))
                                    .text_color(if selected {
                                        theme::rgb(theme::text::STRONG)
                                    } else {
                                        theme::rgb(theme::text::MUTED)
                                    })
                                    .child(tool.label())
                            }))
                            .child(div().flex_grow(1.0).child(
                                div()
                                    .px(px(4.0))
                                    .py(px(8.0))
                                    .text_size(px(11.0))
                                    .text_color(theme::rgb(theme::text::MUTED))
                                    .child("Hide"),
                            )),
                    )
                    .child(
                        div()
                            .flex_grow(1.0)
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .w_full()
                                    .py(px(10.0))
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .bg(theme::rgb(theme::surfaces::INSET))
                                    .border_b_1()
                                    .border_color(theme::rgb(theme::surfaces::BORDER_BASE))
                                    .child(
                                        div()
                                            .text_size(px(theme::type_scale::ITEM_NAME_SIZE))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(theme::rgb(theme::text::EMPHASIS))
                                            .child("PoE2 Overlay"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_grow(1.0)
                                    .p(px(12.0))
                                    .child(
                                        div()
                                            .text_color(theme::rgb(theme::text::MUTED))
                                            .child(
                                                "Nothing checked yet. Hover an item in the game and press Ctrl+Alt+D.",
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .px(px(8.0))
                                    .py(px(5.0))
                                    .flex()
                                    .gap(px(8.0))
                                    .bg(theme::rgb(theme::surfaces::CHROME))
                                    .border_t_1()
                                    .border_color(theme::rgb(theme::surfaces::BORDER_SUBTLE))
                                    .text_size(px(11.0))
                                    .text_color(theme::rgb(theme::text::MUTED))
                                    .child("No rates yet"),
                            ),
                    ),
            )
            .into_any_element()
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

            application().run(|cx: &mut App| {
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
