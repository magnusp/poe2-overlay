//! gpui shell and platform adapters for the PoE2 overlay.
//!
//! Domain logic lives in `overlay-core`; this crate owns the gpui application,
//! layer-shell surface, Rail views, CLI parsing, IPC, and Linux platform adapters.

pub mod cli;
pub mod overlay_spec;
pub mod ui;

use gpui::{
    App, AppContext, Context, FontWeight, IntoElement, ParentElement, Render, Styled,
    Window, WindowOptions, div, prelude::*, px,
};
use gpui_platform::application;

use overlay_spec::OverlaySpec;
use ui::theme;

/// Application shell state. Stage 1 keeps the visible/hidden flag here; later
/// stages drive it from hotkeys, flags and the single-instance IPC listener.
pub struct OverlayShell {
    visible: bool,
    spec: OverlaySpec,
}

impl OverlayShell {
    pub fn new(cx: &mut Context<Self>, visible: bool) -> Self {
        let _ = cx;
        Self {
            visible,
            spec: OverlaySpec::default(),
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, visible: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.visible = visible;
        let region = if visible {
            self.spec.input_rectangles()
        } else {
            Vec::new()
        };
        window.set_input_region(Some(&region));
        cx.notify();
    }
}

impl Render for OverlayShell {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        if !self.visible {
            return div()
                .size_full()
                .bg(gpui::rgba(0x00000000))
                .into_any_element();
        }

        let tools = ["Price", "Craft", "Sheet", "Waystone", "Regex"];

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
                    // Tool rail skeleton with the five tools and Hide.
                    .child(
                        div()
                            .w(px(theme::layout::RAIL_WIDTH))
                            .h_full()
                            .flex()
                            .flex_col()
                            .bg(theme::rgb(theme::surfaces::CHROME))
                            .border_r_1()
                            .border_color(theme::rgb(theme::surfaces::BORDER_SUBTLE))
                            .children(tools.into_iter().enumerate().map(|(i, label)| {
                                let selected = i == 0;
                                div()
                                    .px(px(4.0))
                                    .py(px(8.0))
                                    .text_size(px(11.0))
                                    .text_color(if selected {
                                        theme::rgb(theme::text::STRONG)
                                    } else {
                                        theme::rgb(theme::text::MUTED)
                                    })
                                    .child(label)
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
                    // Active tool column: header plate + body skeleton.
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

/// Open the layer-shell surface and run the gpui application.
pub fn run(args: impl IntoIterator<Item = String>) -> Result<(), cli::CliError> {
    let cli = cli::parse_args(args)?;
    if let cli::Cli::Action(flag) = cli {
        // Stage 1 has no IPC listener yet; keep the parsed action shape so the
        // forwarder and dispatch land in stage 3 without changing the grammar.
        eprintln!("[overlay] action {flag} is not wired until stage 3");
        return Ok(());
    }

    application().run(|cx: &mut App| {
        let spec = OverlaySpec::default();
        let options: WindowOptions = spec.window_options(None, cx, true);
        let visible = true;
        cx.open_window(options, move |_window, cx| {
            cx.new(|cx| OverlayShell::new(cx, visible))
        })
        .detach_and_log_err(cx);
    });
    Ok(())
}
