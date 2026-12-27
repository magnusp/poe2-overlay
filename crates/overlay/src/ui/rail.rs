//! The Rail view: frame, tool nav, five tools, header plates, status line.

use gpui::{
    AnyElement, App, ClickEvent, Context, Div, FontWeight, IntoElement, ParentElement, Render,
    SharedString, Stateful, Styled, Window, div, linear_color_stop, linear_gradient, prelude::*, px,
};

use overlay_core::craft::{EntryIn, ProfileAction, RowView};
use overlay_core::danger::{DangerLevel, DangerReport};
use overlay_core::item_engine::wish::Need;
use overlay_core::trade::PriceStatus;
use overlay_core::view_model::stale_note;

use crate::app;
use crate::state::{Action, ProfileEdit, Tool};
use crate::Dismiss;
use crate::OverlayShell;
use crate::ui::theme;
use crate::ui::view_model as vm;

fn c(hex: u32) -> gpui::Rgba {
    theme::rgb(hex)
}

fn body_font() -> SharedString {
    "DejaVu Serif".into()
}

fn smallcaps_font() -> SharedString {
    "DejaVu Serif".into()
}

fn mono_font() -> SharedString {
    "JetBrains Mono".into()
}

fn plate_tint_rarity(rarity: &str) -> Option<(u32, u32)> {
    match rarity.to_lowercase().as_str() {
        "rare" => Some((theme::rarity::RARE_PLATE, theme::rarity::RARE_TEXT)),
        "unique" => Some((theme::rarity::UNIQUE_PLATE, theme::rarity::UNIQUE_TEXT)),
        "magic" => Some((theme::rarity::MAGIC_PLATE, theme::rarity::MAGIC_TEXT)),
        _ => None,
    }
}

fn danger_color(level: DangerLevel) -> u32 {
    match level {
        DangerLevel::Safe => theme::danger::SAFE,
        DangerLevel::Caution => theme::danger::CAUTION,
        DangerLevel::Dangerous => theme::danger::DANGEROUS,
        DangerLevel::Deadly => theme::danger::DEADLY,
    }
}

fn danger_word(level: DangerLevel) -> &'static str {
    match level {
        DangerLevel::Safe => "Safe",
        DangerLevel::Caution => "Caution",
        DangerLevel::Dangerous => "Dangerous",
        DangerLevel::Deadly => "Deadly",
    }
}

fn craft_level_color(level: &str) -> u32 {
    match level {
        "craft" => theme::danger::SAFE,
        "maybe" => theme::danger::CAUTION,
        _ => theme::danger::DANGEROUS,
    }
}

fn craft_level_word(level: &str) -> &'static str {
    match level {
        "craft" => "Craft",
        "maybe" => "Maybe",
        _ => "Skip",
    }
}

fn button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .px(px(8.0))
        .py(px(3.0))
        .border_1()
        .border_color(c(theme::surfaces::BORDER_BASE))
        .bg(linear_gradient(
            180.,
            linear_color_stop(c(theme::surfaces::ACTION_GRADIENT_START), 0.),
            linear_color_stop(c(theme::surfaces::ACTION_GRADIENT_END), 1.),
        ))
        .text_color(c(theme::text::EMPHASIS))
        .font_family(smallcaps_font())
        .text_size(px(12.0))
        .cursor_pointer()
        .hover(|s| s.border_color(c(theme::surfaces::BORDER_STRONG)).text_color(c(theme::text::STRONG)))
        .child(label.into())
        .on_click(handler)
}

fn quiet_button(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .px(px(7.0))
        .py(px(2.0))
        .border_1()
        .border_color(c(theme::surfaces::BORDER_SUBTLE))
        .text_color(c(theme::text::ACCENT))
        .font_family(smallcaps_font())
        .text_size(px(12.0))
        .cursor_pointer()
        .hover(|s| s.border_color(c(theme::surfaces::BORDER_STRONG)).text_color(c(theme::text::STRONG)))
        .child(label.into())
        .on_click(handler)
}

fn severity_tag(level: DangerLevel, word: &'static str) -> impl IntoElement {
    let color = c(danger_color(level));
    div()
        .flex()
        .flex_shrink_0()
        .px(px(5.0))
        .py(px(1.0))
        .border_1()
        .border_color(color)
        .bg(c(theme::surfaces::INSET))
        .text_color(color)
        .font_family(smallcaps_font())
        .text_size(px(11.0))
        .child(word)
}

fn price_text(text: &str) -> AnyElement {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(2.0))
        .children(vm::price_segments(text).into_iter().map(|seg| match seg {
            vm::PriceSeg::Text(t) => div().child(t).into_any_element(),
            vm::PriceSeg::Amount { number, unit, .. } => div()
                .flex()
                .items_center()
                .gap(px(2.0))
                .child(div().child(number))
                .child(
                    div()
                        .w(px(5.0))
                        .h(px(5.0))
                        .rounded_full()
                        .bg(match unit {
                            "ex" => c(theme::text::ACCENT),
                            "div" => c(theme::text::EMPHASIS),
                            _ => c(theme::danger::CAUTION),
                        }),
                )
                .child(
                    div()
                        .text_color(c(theme::text::ACCENT))
                        .child(unit.to_string()),
                )
                .into_any_element(),
        }))
        .into_any_element()
}

fn rule() -> impl IntoElement {
    div()
        .w_full()
        .h(px(1.0))
        .my(px(6.0))
        .bg(c(theme::surfaces::BORDER_BASE))
}

fn section_title(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .text_color(c(theme::text::ACCENT))
        .font_family(smallcaps_font())
        .text_size(px(12.0))
        .mt(px(8.0))
        .mb(px(3.0))
        .child(text.into())
}

fn note(text: impl Into<SharedString>, warn: bool) -> impl IntoElement {
    div()
        .text_color(if warn {
            c(theme::danger::CAUTION)
        } else {
            c(theme::text::MUTED)
        })
        .text_size(px(12.0))
        .my(px(3.0))
        .child(text.into())
}

fn checkbox(active: bool) -> impl IntoElement {
    div()
        .w(px(12.0))
        .h(px(12.0))
        .flex_shrink_0()
        .border_1()
        .border_color(if active {
            c(theme::surfaces::BORDER_STRONG)
        } else {
            c(theme::surfaces::BORDER_SUBTLE)
        })
        .bg(if active {
            c(theme::surfaces::ACTION_GRADIENT_START)
        } else {
            c(theme::surfaces::RAISED)
        })
}

impl OverlayShell {
    pub(crate) fn dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        self.hide_now(window, cx);
    }

    pub(crate) fn hide_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.apply(Action::Hide);
        self.services
            .visible
            .store(false, std::sync::atomic::Ordering::SeqCst);
        window.set_input_region(Some(&crate::overlay_spec::input_region(
            false,
            &self.spec,
        )));
        cx.notify();
    }

    fn select_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        self.state.apply(Action::SelectTool(tool));
        match tool {
            Tool::Sheet if self.state.sheet.sheet.is_none() => {
                self.state.apply(Action::SheetBusy(true));
                app::load_sheet(&self.services, String::new());
            }
            Tool::Regex if self.state.regex.cheatsheet.is_none() => {
                self.state
                    .apply(Action::CheatsheetLoaded(overlay_core::cheatsheet::cheatsheet()));
            }
            Tool::Craft if self.state.craft.result.is_none() => {
                app::craft_current(&self.services);
            }
            _ => {}
        }
        app::refresh_market(&self.services);
        cx.notify();
    }

    fn on_search_again(&mut self, cx: &mut Context<Self>) {
        let previous = self.state.begin_search_again();
        if previous.is_none() && self.state.price.result.is_none() {
            return;
        }
        let request = self
            .state
            .price
            .requery_request(&self.state.selected_league);
        app::requery(&self.services, request, previous);
        cx.notify();
    }

    fn on_league_click(&mut self, cx: &mut Context<Self>) {
        if self.state.league_busy || self.state.price.busy || self.state.price.rate_wait > 0 {
            return;
        }
        let Some(market) = &self.state.market else { return };
        if market.leagues.len() < 2 {
            return;
        }
        let current = self.state.selected_league.as_str();
        let idx = market
            .leagues
            .iter()
            .position(|l| l == current)
            .unwrap_or(0);
        let next = market.leagues[(idx + 1) % market.leagues.len()].clone();
        self.state.apply(Action::LeagueSelected(next.clone()));
        self.state.apply(Action::LeagueBusy(true));
        if self.state.active_tool == Tool::Price && self.state.price.result.is_some() {
            self.state.price.prev_verdict = None;
            self.state.price.busy = true;
            let request = self.state.price.requery_request(&next);
            app::requery(&self.services, request, None);
        } else {
            let reload_sheet = if self.state.active_tool == Tool::Sheet {
                self.state
                    .sheet
                    .sheet
                    .as_ref()
                    .map(|s| s.category.clone())
            } else {
                None
            };
            app::set_league(&self.services, next, reload_sheet);
        }
        cx.notify();
    }

    pub(crate) fn submit_profile(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.state.craft.profile_edit else {
            return;
        };
        let name = self.state.craft.profile_name.clone();
        let action = match edit {
            ProfileEdit::New => ProfileAction::New,
            ProfileEdit::Rename => ProfileAction::Rename,
        };
        app::craft_profile(&self.services, action, name);
        self.state.apply(Action::CraftProfileEdit(None));
        cx.notify();
    }

    fn render_plate_price(&self) -> AnyElement {
        let p = &self.state.price;
        let rarity = p
            .base_props
            .iter()
            .find(|b| b.id == "rarity")
            .map(|b| b.value.as_str())
            .unwrap_or("");
        let tint = plate_tint_rarity(rarity);
        let parts = vm::split_name(&p.item_name);
        let dps = p
            .base_props
            .iter()
            .find(|b| b.id == "dps")
            .map(|b| b.text.clone())
            .unwrap_or_default();

        let mut plate = div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .px(px(10.0))
            .py(px(7.0))
            .bg(if let Some((plate, _)) = tint {
                c(plate)
            } else {
                c(theme::surfaces::INSET)
            })
            .border_b_1()
            .border_color(c(theme::surfaces::BORDER_BASE));
        if p.item_name.is_empty() && !p.loading {
            plate = plate.child(
                div()
                    .text_color(c(theme::text::EMPHASIS))
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(theme::type_scale::ITEM_NAME_SIZE))
                    .child("PoE2 Overlay"),
            );
            return plate.child(rule()).into_any_element();
        }
        let name_color = tint.map(|(_, text)| c(text)).unwrap_or_else(|| c(theme::text::EMPHASIS));
        plate = plate.child(
            div()
                .text_color(name_color)
                .font_weight(FontWeight::BOLD)
                .text_size(px(theme::type_scale::ITEM_NAME_SIZE))
                .child(parts.first().cloned().unwrap_or_default()),
        );
        if let Some(base) = parts.get(1) {
            plate = plate.child(
                div()
                    .text_color(name_color)
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(15.0))
                    .child(base.clone()),
            );
        }
        if !dps.is_empty() {
            plate = plate.child(
                div()
                    .text_color(c(theme::text::MUTED))
                    .text_size(px(12.0))
                    .child(dps),
            );
        }
        if p.loading {
            plate = plate.child(
                div()
                    .my(px(4.0))
                    .text_color(c(theme::text::MUTED))
                    .child("Searching market…"),
            );
        } else if let Some(result) = &p.result {
            if p.result.as_ref().is_some_and(|r| r.stack_value.is_some()) {
                let display = result
                    .listings
                    .first()
                    .map(|l| l.display.as_str())
                    .unwrap_or("");
                plate = plate.child(
                    div()
                        .my(px(3.0))
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(theme::type_scale::VERDICT_SIZE))
                        .text_color(c(theme::text::STRONG))
                        .when(p.busy, |d| d.opacity(theme::motion::BUSY_OPACITY))
                        .child(price_text(display)),
                );
                plate = plate.child(
                    div()
                        .text_color(c(theme::text::MUTED))
                        .text_size(px(12.0))
                        .child(format!(
                            "for 1 {} · poe.ninja, {}",
                            result.item, result.league
                        )),
                );
                if let Some(stack) = &result.stack_value {
                    if let Some(line) = stack.stack_note() {
                        plate = plate.child(
                            div()
                                .text_color(c(theme::text::EMPHASIS))
                                .text_size(px(12.0))
                                .child(line),
                        );
                    }
                }
            } else if let Some(verdict) = &result.verdict {
                let text = overlay_core::price_axis::verdict_text(verdict);
                let mut row = div()
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .justify_center()
                    .gap(px(8.0))
                    .my(px(2.0))
                    .when(p.busy, |d| d.opacity(theme::motion::BUSY_OPACITY))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(theme::type_scale::VERDICT_SIZE))
                            .text_color(c(theme::text::STRONG))
                            .child(price_text(&text)),
                    );
                if let Some(prev) = &p.prev_verdict {
                    row = row.child(
                        div()
                            .line_through()
                            .text_color(c(theme::text::MUTED))
                            .text_size(px(12.0))
                            .child(format!("was {prev}")),
                    );
                }
                plate = plate.child(row);
                let n = result.total.unwrap_or(result.listings.len() as u64);
                plate = plate.child(
                    div()
                        .text_color(c(theme::text::MUTED))
                        .text_size(px(12.0))
                        .child(format!(
                            "{n} listed in {} · range of the cheapest that are not stale",
                            result.league
                        )),
                );
                let left_out_age = result
                    .listings
                    .iter()
                    .find(|l| l.exalt_val > 0.0)
                    .map(|l| l.age.as_str());
                if let Some(stale) = stale_note(verdict, left_out_age) {
                    plate = plate.child(
                        div()
                            .text_color(c(theme::danger::CAUTION))
                            .text_size(px(12.0))
                            .child(stale),
                    );
                }
            } else {
                let message = if result.status == PriceStatus::RateLimited {
                    if p.rate_wait > 0 {
                        format!("Trade site rate limit. Search again in {}s.", p.rate_wait)
                    } else {
                        "Rate limit cleared. You can search again.".into()
                    }
                } else if result.status == PriceStatus::Error {
                    result
                        .message
                        .clone()
                        .unwrap_or_else(|| "Something went wrong.".into())
                } else if !p.stats.is_empty() || !p.base_props.is_empty() {
                    "No listings match. Untick a line and search again.".into()
                } else {
                    result.message.clone().unwrap_or_else(|| "No listings.".into())
                };
                plate = plate.child(
                    div()
                        .text_color(if result.status == PriceStatus::Error {
                            c(theme::text::ERROR)
                        } else if result.status == PriceStatus::RateLimited {
                            c(theme::danger::CAUTION)
                        } else {
                            c(theme::text::BODY)
                        })
                        .my(px(4.0))
                        .child(message),
                );
            }
        }
        plate.child(rule()).into_any_element()
    }

    fn render_price_body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = &self.state.price;
        if p.item_name.is_empty() && !p.loading {
            return div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_color(c(theme::text::MUTED))
                        .child("Nothing checked yet. Hover an item in the game and press Ctrl+Alt+D."),
                )
                .children(
                    [
                        ("Ctrl+Alt+D", "price-check the hovered item"),
                        ("Ctrl+Alt+E", "judge the hovered item for crafting"),
                        ("Ctrl+Alt+F", "open the price sheet"),
                        ("Ctrl+Alt+X", "hide the overlay"),
                    ]
                    .into_iter()
                    .map(|(key, label)| {
                        div()
                            .flex()
                            .gap(px(8.0))
                            .items_center()
                            .child(
                                div()
                                    .px(px(4.0))
                                    .border_1()
                                    .border_color(c(theme::surfaces::BORDER_SUBTLE))
                                    .bg(c(theme::surfaces::RAISED))
                                    .text_color(c(theme::text::ACCENT))
                                    .font_family(mono_font())
                                    .text_size(px(11.0))
                                    .child(key),
                            )
                            .child(
                                div()
                                    .text_color(c(theme::text::MUTED))
                                    .text_size(px(12.0))
                                    .child(label),
                            )
                    }),
                )
                .into_any_element();
        }
        let Some(result) = &p.result else {
            return div().into_any_element();
        };
        if p.loading {
            return div().into_any_element();
        }
        let is_bulk = result.stack_value.is_some();
        let mut body = div().flex().flex_col().gap(px(4.0));
        if is_bulk {
            let chaos = self
                .state
                .market
                .as_ref()
                .and_then(|m| m.chaos)
                .map(|chaos| {
                    let unit = result.listings.first().map(|l| l.exalt_val).unwrap_or(0.0);
                    if chaos > 0.0
                        && !result.item.eq_ignore_ascii_case("Chaos Orb")
                        && unit > 0.0
                    {
                        let n = ((unit / chaos) * 100.0).round() / 100.0;
                        format!("{n} C")
                    } else {
                        String::new()
                    }
                })
                .unwrap_or_default();
            if !chaos.is_empty() {
                body = body
                    .child(section_title("Also worth"))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(
                                div()
                                    .text_color(c(theme::text::MUTED))
                                    .child("in chaos"),
                            )
                            .child(price_text(&chaos)),
                    );
            }
            return body.into_any_element();
        }

        // Price axis.
        if let Some(verdict) = &result.verdict {
            if let Some(axis) = overlay_core::price_axis::build_price_axis(
                &result.listings,
                verdict,
                self.state.market.as_ref().and_then(|m| m.divine),
            ) {
                let mut chart = div()
                    .relative()
                    .w(px(axis.width))
                    .h(px(axis.height))
                    .when(p.busy, |d| d.opacity(theme::motion::BUSY_OPACITY));
                // Band.
                chart = chart.child(
                    div()
                        .absolute()
                        .left(px(axis.bracket_start))
                        .top(px(14.0))
                        .w(px(axis.bracket_end - axis.bracket_start))
                        .h(px(56.0))
                        .border_1()
                        .border_color(c(theme::surfaces::BORDER_BASE))
                        .bg(c(theme::surfaces::INSET)),
                );
                // Baseline.
                chart = chart.child(
                    div()
                        .absolute()
                        .left(px(axis.left))
                        .top(px(axis.axis_y))
                        .w(px(axis.width - axis.left - axis.right))
                        .h(px(1.0))
                        .bg(c(theme::surfaces::BORDER_SUBTLE)),
                );
                // Dots.
                for dot in &axis.dots {
                    let (fill, border) = match dot.kind {
                        overlay_core::price_axis::AgeKind::Fresh => {
                            (c(theme::text::STRONG), c(theme::text::STRONG))
                        }
                        overlay_core::price_axis::AgeKind::Mid => {
                            (c(theme::text::MUTED), c(theme::text::MUTED))
                        }
                        overlay_core::price_axis::AgeKind::Old => {
                            (c(theme::surfaces::PANEL), c(theme::danger::CAUTION))
                        }
                    };
                    chart = chart
                        .child(
                            div()
                                .absolute()
                                .left(px(dot.cx - 4.5))
                                .top(px(dot.cy - 4.5))
                                .w(px(9.0))
                                .h(px(9.0))
                                .rounded_full()
                                .bg(fill)
                                .border_1()
                                .border_color(border),
                        )
                        .child(
                            div()
                                .absolute()
                                .left(px((dot.cx - 40.0).max(0.0)))
                                .top(px(dot.cy + 6.0))
                                .w(px(80.0))
                                .flex()
                                .justify_center()
                                .text_size(px(1.0))
                                .child(""),
                        );
                }
                for tick in &axis.ticks {
                    chart = chart.child(
                        div()
                            .absolute()
                            .left(px(tick.x - 30.0))
                            .top(px(axis.axis_y + 6.0))
                            .w(px(60.0))
                            .flex()
                            .justify_center()
                            .text_size(px(10.0))
                            .text_color(c(theme::text::MUTED))
                            .child(tick.label.clone()),
                    );
                }
                chart = chart
                    .child(
                        div()
                            .absolute()
                            .left(px(axis.label_x - 60.0))
                            .top(px(0.0))
                            .w(px(120.0))
                            .flex()
                            .justify_center()
                            .text_size(px(11.0))
                            .text_color(c(theme::text::EMPHASIS))
                            .child(price_text(&axis.label)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(axis.left))
                            .top(px(axis.height - 13.0))
                            .text_size(px(9.0))
                            .text_color(c(theme::text::MUTED))
                            .child("bright: listed within 12 h · dim: within 3 days · hollow: older"),
                    );
                body = body.child(chart);
            }
        }

        let has_filters = !p.stats.is_empty() || !p.base_props.is_empty();
        let summary = vm::filter_summary(&p.stats, &p.base_props);
        if has_filters {
            let line = div()
                .flex()
                .justify_between()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(3.0))
                        .text_size(px(12.0))
                        .text_color(c(theme::text::BODY))
                        .child(format!(
                            "Matching {} of {} lines{}",
                            summary.on.len(),
                            summary.total,
                            if summary.on.is_empty() { "" } else { ":" }
                        ))
                        .children(summary.on.iter().flat_map(|part| {
                            vec![
                                div()
                                    .text_color(c(theme::text::MUTED))
                                    .child(" · "),
                                div()
                                    .text_color(if part.is_mod {
                                        c(theme::text::MOD)
                                    } else {
                                        c(theme::text::BODY)
                                    })
                                    .child(part.text.clone()),
                            ]
                        })),
                )
                .child(quiet_button(
                    "filters-toggle",
                    if p.filters_open { "Done" } else { "Change" },
                    cx.listener(|this, _, _, cx| {
                        this.state.price.filters_open = !this.state.price.filters_open;
                        cx.notify();
                    }),
                ));
            body = body.child(line);
        }

        if p.filters_open && has_filters {
            let mut lines = div().flex().flex_col().gap(px(3.0));
            for (idx, prop) in p.base_props.iter().enumerate() {
                if !vm::is_range_prop(&prop.id) {
                    lines = lines.child(
                        div()
                            .id(("option-prop", idx))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .when(!prop.active, |d| d.opacity(0.65))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.state.price.toggle_prop(idx);
                                cx.notify();
                            }))
                            .child(checkbox(prop.active))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(c(theme::text::ACCENT))
                                    .font_family(smallcaps_font())
                                    .child(vm::prop_kind(&prop.id)),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(c(theme::text::BODY))
                                    .child(prop.text.clone()),
                            ),
                    );
                }
            }
            for (idx, prop) in p.base_props.iter().enumerate() {
                if !vm::is_range_prop(&prop.id) {
                    continue;
                }
                let input = self
                    .bound_inputs
                    .get(&format!("prop:{idx}"))
                    .cloned()
                    .map(|e| e.into_any_element());
                lines = lines.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .when(!prop.active, |d| d.opacity(0.65))
                        .child(
                            div()
                                .id(("range-prop", idx))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state.price.toggle_prop(idx);
                                    cx.notify();
                                }))
                                .child(checkbox(prop.active)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(13.0))
                                .child(prop.text.clone()),
                        )
                        .child(
                            div()
                                .w(px(86.0))
                                .text_size(px(11.0))
                                .text_color(c(theme::text::MUTED))
                                .child(vm::bound_kind(prop))
                                .children(input),
                        ),
                );
            }
            for (idx, stat) in p.stats.iter().enumerate() {
                let input = self
                    .bound_inputs
                    .get(&format!("stat:{idx}"))
                    .cloned()
                    .map(|e| e.into_any_element());
                lines = lines.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .when(!stat.active, |d| d.opacity(0.65))
                        .child(
                            div()
                                .id(("stat-row", idx))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state.price.toggle_stat(idx);
                                    cx.notify();
                                }))
                                .child(checkbox(stat.active)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(13.0))
                                .text_color(c(theme::text::MOD))
                                .child(stat.text.clone()),
                        )
                        .child(
                            div()
                                .w(px(86.0))
                                .text_size(px(11.0))
                                .text_color(c(theme::text::MUTED))
                                .child(if stat.min.is_empty() && !stat.max.is_empty() { "max" } else { "min" })
                                .children(input),
                        ),
                );
            }
            let wait = p.rate_wait;
            let busy = p.busy;
            let label = if busy {
                "Searching…".to_string()
            } else if wait > 0 {
                format!("Wait {wait}s…")
            } else {
                "Search again".to_string()
            };
            lines = lines.child(
                button("search-again", label, cx.listener(|this, _, _, cx| {
                    this.on_search_again(cx);
                }))
                .when(busy || wait > 0, |d| d.opacity(0.5)),
            );
            body = body.child(lines);
        }

        // Listings, two columns.
        let verdict = result.verdict.as_ref();
        let rows: Vec<_> = result.listings.chunks(2).collect();
        let mut grid = div().flex().flex_col().gap(px(2.0));
        if !result.listings.is_empty() {
            grid = grid.when(p.busy, |d| d.opacity(theme::motion::BUSY_OPACITY));
        }
        for pair in rows {
            let mut row = div().flex().gap(px(10.0));
            for listing in pair {
                let stale = verdict.is_some_and(|v| listing.exalt_val > 0.0 && listing.exalt_val < v.low);
                row = row.child(
                    div()
                        .flex_1()
                        .flex()
                        .justify_between()
                        .items_center()
                        .text_size(px(13.0))
                        .when(stale, |d| d.text_color(c(theme::danger::CAUTION)))
                        .child(price_text(&listing.display))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(c(theme::text::MUTED))
                                .child(format!(
                                    "{}{}",
                                    if stale { "stale · " } else { "" },
                                    listing.age
                                )),
                        ),
                );
            }
            if pair.len() == 1 {
                row = row.child(div().flex_1());
            }
            grid = grid.child(row);
        }
        body = body.child(grid);
        body.into_any_element()
    }

    fn render_plate_waystone(&self) -> AnyElement {
        let Some(report) = &self.state.waystone.report else {
            return div()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .px(px(10.0))
                .py(px(7.0))
                .bg(c(theme::surfaces::INSET))
                .border_b_1()
                .border_color(c(theme::surfaces::BORDER_BASE))
                .child(
                    div()
                        .text_color(c(theme::text::EMPHASIS))
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(theme::type_scale::ITEM_NAME_SIZE))
                        .child("Waystone"),
                )
                .child(rule())
                .into_any_element();
        };
        let tint_hex = match report.level {
            DangerLevel::Safe => theme::rarity::MAGIC_PLATE,
            DangerLevel::Caution => theme::surfaces::INSET,
            DangerLevel::Dangerous => theme::rarity::RARE_PLATE,
            DangerLevel::Deadly => theme::rarity::UNIQUE_PLATE,
        };
        let parts = vm::split_name(&report.item);
        let counts = danger_counts(report);
        let mut plate = div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .px(px(10.0))
            .py(px(7.0))
            .bg(c(tint_hex))
            .border_b_1()
            .border_color(c(theme::surfaces::BORDER_BASE))
            .child(
                div()
                    .text_color(c(theme::text::EMPHASIS))
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(theme::type_scale::ITEM_NAME_SIZE))
                    .child(parts.first().cloned().unwrap_or_default()),
            );
        if let Some(base) = parts.get(1) {
            plate = plate.child(
                div()
                    .text_color(c(theme::text::EMPHASIS))
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(15.0))
                    .child(base.clone()),
            );
        }
        plate = plate.child(
            div()
                .font_weight(FontWeight::BOLD)
                .text_size(px(theme::type_scale::VERDICT_SIZE))
                .text_color(c(danger_color(report.level)))
                .child(danger_word(report.level)),
        );
        plate = plate.child(
            div()
                .text_color(c(theme::text::MUTED))
                .text_size(px(12.0))
                .text_align(gpui::TextAlign::Center)
                .child(if counts.is_empty() {
                    "No dangerous mods. Safe to run.".to_string()
                } else {
                    counts
                }),
        );
        plate.child(rule()).into_any_element()
    }

    fn render_waystone_body(&self) -> AnyElement {
        let Some(report) = &self.state.waystone.report else {
            return div()
                .text_color(c(theme::text::MUTED))
                .child("No waystone checked yet. Hover a waystone in the game and press Ctrl+Alt+D.")
                .into_any_element();
        };
        let mut body = div().flex().flex_col().gap(px(6.0));
        for flag in &report.flags {
            body = body.child(
                div()
                    .flex()
                    .gap(px(7.0))
                    .items_start()
                    .child(severity_tag(flag.severity, danger_word(flag.severity)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(c(theme::text::BODY))
                                    .child(flag.label.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(c(theme::text::MUTED))
                                    .child(flag.why.clone()),
                            )
                            .when(!flag.matched.is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(c(theme::text::MOD))
                                        .child(flag.matched.clone()),
                                )
                            }),
                    ),
            );
        }
        if report.flags.is_empty() {
            body = body.child(note(
                format!(
                    "{} {}, none flagged.",
                    report.unflagged,
                    if report.unflagged == 1 { "mod" } else { "mods" }
                ),
                false,
            ));
        } else if report.unflagged > 0 {
            body = body.child(note(
                format!(
                    "{} other {} not flagged.",
                    report.unflagged,
                    if report.unflagged == 1 { "mod is" } else { "mods are" }
                ),
                false,
            ));
        }
        body.into_any_element()
    }

    fn render_plate_sheet(&self) -> AnyElement {
        let title = self
            .state
            .sheet
            .sheet
            .as_ref()
            .map(|s| s.category.clone())
            .unwrap_or_else(|| "Price sheet".into());
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .px(px(10.0))
            .py(px(7.0))
            .bg(c(theme::surfaces::INSET))
            .border_b_1()
            .border_color(c(theme::surfaces::BORDER_BASE))
            .child(
                div()
                    .text_color(c(theme::text::EMPHASIS))
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(theme::type_scale::ITEM_NAME_SIZE))
                    .child(title),
            )
            .child(rule())
            .into_any_element()
    }

    fn render_sheet_body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(sheet) = &self.state.sheet.sheet else {
            return div()
                .text_color(c(theme::text::MUTED))
                .child("Loading prices from poe.ninja…")
                .into_any_element();
        };
        let mut body = div().flex().flex_col().gap(px(4.0));
        if let Some(rates) = &sheet.rates {
            body = body.child(
                div()
                    .bg(c(theme::surfaces::INSET))
                    .border_1()
                    .border_color(c(theme::surfaces::BORDER_SUBTLE))
                    .px(px(6.0))
                    .py(px(3.0))
                    .child(price_text(rates)),
            );
        }
        let active_group = sheet
            .groups
            .iter()
            .find(|g| g.categories.iter().any(|cat| cat == &sheet.category))
            .or_else(|| sheet.groups.first())
            .cloned();
        let group_name = active_group.as_ref().map(|g| g.name.clone()).unwrap_or_default();
        let categories = active_group
            .as_ref()
            .map(|g| g.categories.clone())
            .unwrap_or_default();
        let group_buttons = sheet.groups.iter().map(|g| {
            let name = g.name.clone();
            let first_cat = g.categories.first().cloned().unwrap_or_default();
            let selected = name == group_name;
            button(
                format!("sheet-group-{}", g.name),
                name,
                cx.listener(move |this, _, _, cx| {
                    this.state.apply(Action::SheetBusy(true));
                    app::load_sheet(&this.services, first_cat.clone());
                    cx.notify();
                }),
            )
            .when(selected, |d| d.border_color(c(theme::surfaces::BORDER_STRONG)))
        });
        body = body.child(div().flex().flex_wrap().gap(px(4.0)).children(group_buttons));
        let category_buttons = categories.iter().map(|cat| {
            let label = cat.clone();
            let selected = label == sheet.category;
            button(
                format!("sheet-cat-{}", cat),
                cat.clone(),
                cx.listener(move |this, _, _, cx| {
                    this.state.apply(Action::SheetBusy(true));
                    app::load_sheet(&this.services, label.clone());
                    cx.notify();
                }),
            )
            .when(selected, |d| d.border_color(c(theme::surfaces::BORDER_STRONG)))
        });
        body = body.child(div().flex().flex_wrap().gap(px(4.0)).children(category_buttons));
        let filter_input = self.sheet_filter.clone();
        body = body.child(div().w_full().child(filter_input));
        let entries = vm::filtered_sheet_entries(sheet, &self.state.sheet.filter);
        if !entries.is_empty() {
            let mut list = div().flex().flex_col().gap(px(1.0));
            if self.state.sheet.busy {
                list = list.opacity(theme::motion::BUSY_OPACITY);
            }
            for entry in entries {
                list = list.child(
                    div()
                        .flex()
                        .justify_between()
                        .items_center()
                        .px(px(2.0))
                        .py(px(1.0))
                        .text_size(px(13.0))
                        .child(div().child(entry.name.clone()))
                        .child(price_text(&entry.display)),
                );
            }
            body = body.child(list);
        } else if !sheet.entries.is_empty() {
            body = body.child(note(
                format!("Nothing matches “{}”.", self.state.sheet.filter),
                false,
            ));
        } else {
            body = body.child(div().text_color(c(theme::text::ERROR)).child(format!(
                "poe.ninja did not answer for {}. Pick another category, or press Ctrl+Alt+F to try again.",
                sheet.category
            )));
        }
        body.into_any_element()
    }

    fn render_plate_craft(&self) -> AnyElement {
        let Some(craft) = &self.state.craft.result else {
            return div()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .px(px(10.0))
                .py(px(7.0))
                .bg(c(theme::surfaces::INSET))
                .border_b_1()
                .border_color(c(theme::surfaces::BORDER_BASE))
                .child(
                    div()
                        .text_color(c(theme::text::EMPHASIS))
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(theme::type_scale::ITEM_NAME_SIZE))
                        .child("Craft"),
                )
                .child(rule())
                .into_any_element();
        };
        let tint = plate_tint_rarity(&craft.rarity);
        let parts = vm::split_name(&craft.item);
        let mut plate = div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .px(px(10.0))
            .py(px(7.0))
            .bg(if let Some((plate, _)) = tint {
                c(plate)
            } else {
                c(theme::surfaces::INSET)
            })
            .border_b_1()
            .border_color(c(theme::surfaces::BORDER_BASE));
        if craft.item.is_empty() {
            plate = plate.child(
                div()
                    .text_color(c(theme::text::EMPHASIS))
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(theme::type_scale::ITEM_NAME_SIZE))
                    .child("Craft"),
            );
        } else {
            let color = tint
                .map(|(_, text)| c(text))
                .unwrap_or_else(|| c(theme::text::EMPHASIS));
            plate = plate.child(
                div()
                    .text_color(color)
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(theme::type_scale::ITEM_NAME_SIZE))
                    .child(parts.first().cloned().unwrap_or_default()),
            );
            if let Some(base) = parts.get(1) {
                plate = plate.child(
                    div()
                        .text_color(color)
                        .font_weight(FontWeight::BOLD)
                        .text_size(px(15.0))
                        .child(base.clone()),
                );
            }
        }
        if let Some(verdict) = &craft.verdict {
            let word = craft_level_word(verdict.level);
            plate = plate.child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(theme::type_scale::VERDICT_SIZE))
                    .text_color(c(craft_level_color(verdict.level)))
                    .child(word),
            );
            let dps = vm::craft_dps_text(craft);
            plate = plate.child(
                div()
                    .text_color(c(theme::text::MUTED))
                    .text_size(px(12.0))
                    .child(format!(
                        "{} list · {}{}",
                        craft.slot_name,
                        craft.profile,
                        if dps.is_empty() { String::new() } else { format!(" · {dps}") }
                    )),
            );
            if verdict.level == "skip" {
                let line = match &self.state.craft.price {
                    None => "Pricing it…".to_string(),
                    Some(price) => match &price.verdict {
                        Some(v) => format!(
                            "Sells for {} in {}",
                            overlay_core::price_axis::verdict_text(v),
                            price.league
                        ),
                        None => price
                            .message
                            .clone()
                            .unwrap_or_else(|| "No listings to price it by.".into()),
                    },
                };
                plate = plate.child(
                    div()
                        .text_color(c(theme::text::EMPHASIS))
                        .text_size(px(12.0))
                        .child(line),
                );
            }
        } else if let Some(message) = &craft.message {
            if craft.status != overlay_core::craft::CraftStatus::Empty {
                plate = plate.child(
                    div()
                        .text_color(c(theme::danger::CAUTION))
                        .text_size(px(12.0))
                        .text_align(gpui::TextAlign::Center)
                        .child(message.clone()),
                );
            }
        }
        plate.child(rule()).into_any_element()
    }

    fn craft_save_rows(&self, rows: Vec<EntryIn>) {
        app::craft_set_entries(&self.services, rows);
    }

    fn render_craft_body(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut body = div().flex().flex_col().gap(px(4.0));
        let Some(craft) = self.state.craft.result.clone() else {
            return body
                .child(note("Loading…", false))
                .into_any_element();
        };
        if craft.status == overlay_core::craft::CraftStatus::Empty {
            if let Some(message) = &craft.message {
                body = body.child(note(message.clone(), false));
            }
        }
        if let Some(notice) = &craft.notice {
            body = body.child(note(notice.clone(), true));
        }
        if let Some(error) = &craft.list_error {
            body = body.child(
                div()
                    .text_color(c(theme::text::ERROR))
                    .text_size(px(12.0))
                    .child(error.clone()),
            );
        }
        let locked = self.state.craft.busy || craft.list_error.is_some();
        if let Some(verdict) = &craft.verdict {
            for reason in &verdict.reasons {
                body = body.child(
                    div()
                        .flex()
                        .gap(px(6.0))
                        .items_start()
                        .child(severity_tag(
                            match reason.level {
                                "craft" => DangerLevel::Safe,
                                "maybe" => DangerLevel::Caution,
                                _ => DangerLevel::Dangerous,
                            },
                            craft_level_word(reason.level),
                        ))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .child(reason.text.clone()),
                        ),
                );
            }
            for n in &verdict.notes {
                body = body.child(note(n.clone(), false));
            }
            body = body.child(section_title(format!("{} wish list", craft.slot_name)));
            if verdict.rows.is_empty() {
                body = body.child(note(
                    "Empty. Set your worn piece below to seed it, or add mods by name.",
                    false,
                ));
            } else {
                for (idx, row) in verdict.rows.iter().enumerate() {
                    let rows = verdict.rows.clone();
                    let need_label = if row.need == Need::Must { "Must" } else { "Nice" };
                    let tier_count = row.tiers.max(row.min_tier.unwrap_or(0));
                    let tier_label = match row.min_tier {
                        Some(t) => format!("T{t} or better"),
                        None => "any tier".to_string(),
                    };
                    let rows_changed = |idx: usize,
                                        f: &dyn Fn(&mut RowView)|
                     -> Vec<EntryIn> {
                        let mut rows = rows.clone();
                        if let Some(r) = rows.get_mut(idx) {
                            f(r);
                        }
                        rows.into_iter()
                            .map(|r| EntryIn {
                                family: r.family,
                                need: r.need,
                                min_tier: r.min_tier,
                            })
                            .collect()
                    };
                    let rows_toggle = rows_changed(
                        idx,
                        &|r| r.need = if r.need == Need::Must { Need::Nice } else { Need::Must },
                    );
                    let rows_tier = {
                        let current_next = match row.min_tier {
                            None if tier_count > 0 => Some(1),
                            Some(t) if t < tier_count => Some(t + 1),
                            _ => None,
                        };
                        rows_changed(
                            idx,
                            &|r| r.min_tier = current_next,
                        )
                    };
                    let rows_remove: Vec<EntryIn> = {
                        let mut rows = rows.clone();
                        if idx < rows.len() {
                            rows.remove(idx);
                        }
                        rows.into_iter()
                            .map(|r| EntryIn {
                                family: r.family,
                                need: r.need,
                                min_tier: r.min_tier,
                            })
                            .collect()
                    };
                    let mut wtop = div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(13.0))
                                .child(row.label.clone()),
                        )
                        .child(
                            quiet_button(
                                format!("craft-need-{idx}"),
                                need_label,
                                cx.listener(move |this, _, _, cx| {
                                    if !locked {
                                        this.craft_save_rows(rows_toggle.clone());
                                    }
                                    cx.notify();
                                }),
                            )
                            .when(locked, |d| d.opacity(0.5)),
                        )
                        .child(
                            quiet_button(
                                format!("craft-tier-{idx}"),
                                tier_label,
                                cx.listener(move |this, _, _, cx| {
                                    if !locked {
                                        this.craft_save_rows(rows_tier.clone());
                                    }
                                    cx.notify();
                                }),
                            )
                            .when(locked, |d| d.opacity(0.5)),
                        )
                        .child(
                            quiet_button(
                                format!("craft-remove-{idx}"),
                                "×",
                                cx.listener(move |this, _, _, cx| {
                                    if !locked {
                                        this.craft_save_rows(rows_remove.clone());
                                    }
                                    cx.notify();
                                }),
                            )
                            .when(locked, |d| d.opacity(0.5)),
                        );
                    if locked {
                        wtop = wtop.opacity(0.75);
                    }
                    body = body.child(
                        div()
                            .flex()
                            .flex_col()
                            .py(px(2.0))
                            .child(wtop)
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(c(theme::text::MUTED))
                                    .child(vm::craft_tier_line(row)),
                            ),
                    );
                }
            }
            let query_input = self.craft_query.clone();
            body = body.child(div().w_full().child(query_input));
            let new_hits = vm::craft_new_hits(&verdict.rows, &self.state.craft.hits);
            if !new_hits.is_empty() {
                for (idx, hit) in new_hits.into_iter().enumerate() {
                    let hit = hit.clone();
                    let mut entries: Vec<EntryIn> = verdict
                        .rows
                        .iter()
                        .map(|r| EntryIn {
                            family: r.family.clone(),
                            need: r.need,
                            min_tier: r.min_tier,
                        })
                        .collect();
                    entries.push(EntryIn {
                        family: hit.family.clone(),
                        need: Need::Must,
                        min_tier: None,
                    });
                    body = body.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .id(("craft-hit", idx))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !locked {
                                    this.craft_save_rows(entries.clone());
                                }
                                cx.notify();
                            }))
                            .child(div().text_size(px(13.0)).child(hit.label.clone()))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(c(theme::text::MUTED))
                                    .child(format!("{} · {} tiers", hit.side, hit.tiers)),
                            ),
                    );
                }
            }
            body = body.child(section_title("Worn"));
            if craft.worn.is_empty() {
                body = body.child(note(
                    "None stored. Copy the piece you wear with Ctrl+Alt+E and set it as worn: its mods seed the list.",
                    false,
                ));
            } else {
                for (idx, worn) in craft.worn.iter().enumerate() {
                    let label = if craft.worn_max > 1 {
                        format!("Ring {}: {}", idx + 1, worn.name)
                    } else {
                        worn.name.clone()
                    };
                    body = body.child(
                        div()
                            .flex()
                            .justify_between()
                            .text_size(px(13.0))
                            .child(label)
                            .when(worn.dps.is_some(), |d| {
                                d.child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(c(theme::text::MUTED))
                                        .child(format!(
                                            "DPS {}",
                                            worn.dps.unwrap_or(0.0).round() as i64
                                        )),
                                )
                            }),
                    );
                }
            }
            if craft.is_worn {
                body = body.child(note("This is your worn piece.", false));
            } else {
                let mut worn_buttons = div().flex().gap(px(4.0));
                if craft.worn_max > 1 && craft.worn.len() >= craft.worn_max {
                    for i in 0..craft.worn.len() {
                        let services = self.services.clone();
                        worn_buttons = worn_buttons.child(
                            quiet_button(
                                format!("craft-worn-{i}"),
                                format!("Replace ring {}", i + 1),
                                cx.listener(move |_this, _, _, cx| {
                                    if !locked {
                                        app::craft_set_worn(&services, Some(i));
                                    }
                                    cx.notify();
                                }),
                            )
                            .when(locked, |d| d.opacity(0.5)),
                        );
                    }
                } else {
                    let services = self.services.clone();
                    worn_buttons = worn_buttons.child(
                        quiet_button(
                            "craft-set-worn",
                            "Set as worn",
                            cx.listener(move |_this, _, _, cx| {
                                if !locked {
                                    app::craft_set_worn(&services, None);
                                }
                                cx.notify();
                            }),
                        )
                        .when(locked, |d| d.opacity(0.5)),
                    );
                }
                body = body.child(worn_buttons);
            }
            if let Some(moves) = &craft.moves {
                body = body.child(section_title("Moves"));
                if moves.groups.is_empty() {
                    body = body.child(note("No crafting item can add a missing wish-list mod now.", false));
                }
                for group in &moves.groups {
                    body = body.child(
                        div()
                            .text_size(px(11.0))
                            .text_color(c(theme::text::MUTED))
                            .child(vm::group_title(group.group)),
                    );
                    for mv in &group.moves {
                        let hits: Vec<String> = mv
                            .hits
                            .iter()
                            .map(|h| {
                                format!(
                                    "{}{}",
                                    h.label,
                                    if h.must { " (must)" } else { "" }
                                )
                            })
                            .collect();
                        let risk = if mv.at_risk.is_empty() {
                            String::new()
                        } else {
                            format!(" · may remove {}", mv.at_risk.join(", "))
                        };
                        body = body.child(
                            div()
                                .text_size(px(13.0))
                                .child(format!(
                                    "{} {} {}{}",
                                    mv.item,
                                    mv.verb,
                                    hits.join(", "),
                                    risk
                                )),
                        );
                    }
                }
                if !moves.no_help.is_empty() {
                    body = body.child(note(
                        format!(
                            "Usable, but no help ({}): {}",
                            moves.no_help.len(),
                            moves.no_help.join(", ")
                        ),
                        false,
                    ));
                }
                if !moves.blocked.is_empty() {
                    for b in &moves.blocked {
                        body = body.child(
                            div()
                                .flex()
                                .justify_between()
                                .text_size(px(12.0))
                                .child(b.item.clone())
                                .child(
                                    div()
                                        .text_color(c(theme::text::MUTED))
                                        .child(b.why),
                                ),
                        );
                    }
                }
            }
        }
        // Footer: profile + mod data controls.
        if !craft.profiles.is_empty() || craft.game_version.is_some() {
            body = body.child(rule());
            let mut prof_row = div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap(px(4.0))
                .child(div().text_size(px(12.0)).text_color(c(theme::text::MUTED)).child("Profile"));
            for profile in &craft.profiles {
                let name = profile.clone();
                let active = profile == &craft.profile;
                let services = self.services.clone();
                prof_row = prof_row.child(
                    quiet_button(
                        format!("profile-{profile}"),
                        profile.clone(),
                        cx.listener(move |_this, _, _, cx| {
                            if !locked {
                                app::craft_profile(&services, ProfileAction::Select, name.clone());
                            }
                            cx.notify();
                        }),
                    )
                    .when(active, |d| d.border_color(c(theme::surfaces::BORDER_STRONG))),
                );
            }
            prof_row = prof_row
                .child(quiet_button("profile-new", "New", cx.listener(|this, _, _, cx| {
                    this.state.apply(Action::CraftProfileEdit(Some(ProfileEdit::New)));
                    this.state.apply(Action::CraftProfileName(String::new()));
                    cx.notify();
                })))
                .child(quiet_button("profile-rename", "Rename", cx.listener(|this, _, _, cx| {
                    this.state.apply(Action::CraftProfileEdit(Some(ProfileEdit::Rename)));
                    this.state
                        .apply(Action::CraftProfileName(this.state.craft.result.as_ref().map(|c| c.profile.clone()).unwrap_or_default()));
                    cx.notify();
                })));
            body = body.child(prof_row);
            if let Some(edit) = self.state.craft.profile_edit {
                let profile_input = self.profile_name.clone();
                let label = if edit == ProfileEdit::New { "Create" } else { "Rename" };
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(div().flex_1().child(profile_input))
                        .child(button("profile-submit", label, cx.listener(|this, _, _, cx| {
                            this.submit_profile(cx);
                        })))
                        .child(quiet_button("profile-cancel", "Cancel", cx.listener(|this, _, _, cx| {
                            this.state.apply(Action::CraftProfileEdit(None));
                            cx.notify();
                        }))),
                );
            }
            let version = craft
                .game_version
                .as_ref()
                .map(|v| format!("Mod data for game version {v}"))
                .unwrap_or_else(|| "No mod data yet".into());
            let services = self.services.clone();
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(div().text_size(px(11.0)).text_color(c(theme::text::MUTED)).child(version))
                    .child(
                        quiet_button(
                            "craft-refresh",
                            if self.state.craft.busy { "Working…" } else { "Refresh now" },
                            cx.listener(move |_this, _, _, cx| {
                                app::craft_refresh_data(&services);
                                cx.notify();
                            }),
                        ),
                    ),
            );
        }
        body.into_any_element()
    }

    fn render_plate_regex(&self) -> AnyElement {
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .px(px(10.0))
            .py(px(7.0))
            .bg(c(theme::surfaces::INSET))
            .border_b_1()
            .border_color(c(theme::surfaces::BORDER_BASE))
            .child(
                div()
                    .text_color(c(theme::text::EMPHASIS))
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(theme::type_scale::ITEM_NAME_SIZE))
                    .child("Regex cheat-sheet"),
            )
            .child(rule())
            .into_any_element()
    }

    fn render_regex_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(sheet) = &self.state.regex.cheatsheet else {
            return div()
                .text_color(c(theme::text::MUTED))
                .child("Loading…")
                .into_any_element();
        };
        let mut body = div().flex().flex_col().gap(px(4.0));
        if let Some(error) = &self.state.regex.copy_error {
            body = body.child(note(error.clone(), true));
        }
        for cat in &sheet.categories {
            body = body.child(section_title(cat.name.clone()));
            for pattern in &cat.patterns {
                let copied = self.state.regex.copied.as_deref() == Some(pattern.regex.as_str());
                let services = self.services.clone();
                let regex = pattern.regex.clone();
                let label = pattern.label.clone();
                let mut row = div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .py(px(2.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .child(label)
                                    .child(
                                        div()
                                            .font_family(mono_font())
                                            .text_color(c(theme::text::ACCENT))
                                            .text_size(px(12.0))
                                            .child(pattern.regex.clone()),
                                    ),
                            ),
                    )
                    .child(
                        quiet_button(
                            format!("copy-{}", pattern.regex),
                            if copied { "Copied" } else { "Copy" },
                            cx.listener(move |_this, _, _, cx| {
                                app::copy_regex(&services, regex.clone());
                                cx.notify();
                            }),
                        )
                        .when(copied, |d| d.border_color(c(theme::surfaces::BORDER_STRONG))),
                    );
                if !pattern.note.is_empty() {
                    row = row.child(
                        div()
                            .text_size(px(10.0))
                            .text_color(c(theme::text::MUTED))
                            .child(pattern.note.clone()),
                    );
                }
                body = body.child(row);
            }
        }
        body = body.child(note(
            format!(
                "Paste with Ctrl+V into the in-game search box. It takes {} characters at most.",
                sheet.char_limit
            ),
            false,
        ));
        body.into_any_element()
    }

    fn render_status(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut footer = div()
            .w_full()
            .px(px(8.0))
            .py(px(5.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .bg(c(theme::surfaces::CHROME))
            .border_t_1()
            .border_color(c(theme::surfaces::BORDER_SUBTLE))
            .text_size(px(11.0))
            .text_color(c(theme::text::MUTED));
        if let Some(market) = &self.state.market {
            let league = if self.state.selected_league.is_empty() {
                market.league.clone()
            } else {
                self.state.selected_league.clone()
            };
            if !market.leagues.is_empty() {
                footer = footer.child(
                    quiet_button(
                        "league-picker",
                        league,
                        cx.listener(|this, _, _, cx| {
                            this.on_league_click(cx);
                        }),
                    )
                    .when(
                        self.state.league_busy || self.state.price.busy || self.state.price.rate_wait > 0,
                        |d| d.opacity(0.5),
                    ),
                );
            }
            match market.status_line().rates {
                overlay_core::status_line::RatesDisplay::Ready {
                    divine,
                    chaos,
                    marker,
                    age,
                    tooltip,
                    ..
                } => {
                    footer = footer
                        .child(
                            div()
                                .child(format!("1 div = {divine} E"))
                                .hover(|s| s.text_color(c(theme::text::STRONG))),
                        )
                        .child(
                            div()
                                .child(format!("1 chaos = {chaos} E"))
                                .hover(|s| s.text_color(c(theme::text::STRONG))),
                        );
                    if let Some(marker) = marker {
                        footer = footer.child(div().text_color(c(theme::danger::CAUTION)).child(marker));
                    }
                    if let Some(age) = age {
                        footer = footer.child(
                            div()
                                .text_color(c(theme::danger::CAUTION))
                                .child(age),
                        );
                    }
                    let _ = tooltip;
                }
                overlay_core::status_line::RatesDisplay::Absent { label } => {
                    footer = footer.child(div().child(label));
                }
            }
        }
        footer.into_any_element()
    }
}

fn danger_counts(report: &DangerReport) -> String {
    let mut worst: std::collections::HashMap<&str, DangerLevel> = std::collections::HashMap::new();
    for flag in &report.flags {
        if flag.matched.is_empty() {
            continue;
        }
        let entry = worst.entry(flag.matched.as_str()).or_insert(flag.severity);
        if flag.severity > *entry {
            *entry = flag.severity;
        }
    }
    let order = [DangerLevel::Deadly, DangerLevel::Dangerous, DangerLevel::Caution];
    let parts: Vec<String> = order
        .iter()
        .filter_map(|sev| {
            let n = worst.values().filter(|v| *v == sev).count();
            (n > 0).then(|| format!("{n} {}", danger_word(*sev).to_lowercase()))
        })
        .collect();
    let combos = report.flags.iter().filter(|f| f.matched.is_empty()).count();
    let head = if worst.is_empty() {
        String::new()
    } else {
        format!(
            "{} flagged {}: {}",
            worst.len(),
            if worst.len() == 1 { "mod" } else { "mods" },
            parts.join(", ")
        )
    };
    let tail = if combos > 0 {
        format!(
            "{combos} deadly {}",
            if combos == 1 { "combination" } else { "combinations" }
        )
    } else {
        String::new()
    };
    [head, tail]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

impl Render for OverlayShell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.state.visible {
            return div()
                .size_full()
                .bg(gpui::rgba(0x00000000))
                .into_any_element();
        }
        let active = self.state.active_tool;
        let tools = Tool::ALL.map(|tool| {
            let selected = tool == active;
            div()
                .id(("tool", tool as usize))
                .w_full()
                .flex_shrink_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .py(px(9.0))
                .px(px(2.0))
                .border_1()
                .border_color(if selected {
                    c(theme::surfaces::BORDER_BASE)
                } else {
                    c(theme::surfaces::CHROME)
                })
                .when(selected, |d| {
                    d.bg(linear_gradient(
                        180.,
                        linear_color_stop(c(theme::surfaces::ACTION_GRADIENT_START), 0.),
                        linear_color_stop(c(theme::surfaces::ACTION_GRADIENT_END), 1.),
                    ))
                })
                .text_color(if selected {
                    c(theme::text::STRONG)
                } else {
                    c(theme::text::MUTED)
                })
                .font_family(smallcaps_font())
                .text_size(px(11.0))
                .whitespace_nowrap()
                .cursor_pointer()
                .child(tool.label())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.select_tool(tool, cx);
                }))
        });
        let hide = div()
            .id("rail-hide")
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .py(px(9.0))
            .px(px(2.0))
            .text_color(c(theme::text::MUTED))
            .font_family(smallcaps_font())
            .text_size(px(11.0))
            .whitespace_nowrap()
            .cursor_pointer()
            .child("Hide")
            .on_click(cx.listener(|this, _, window, cx| {
                this.hide_now(window, cx);
            }));

        let plate = match active {
            Tool::Price => self.render_plate_price(),
            Tool::Waystone => self.render_plate_waystone(),
            Tool::Sheet => self.render_plate_sheet(),
            Tool::Craft => self.render_plate_craft(),
            Tool::Regex => self.render_plate_regex(),
        };
        let body = match active {
            Tool::Price => self.render_price_body(cx),
            Tool::Waystone => self.render_waystone_body(),
            Tool::Sheet => self.render_sheet_body(cx),
            Tool::Craft => self.render_craft_body(cx),
            Tool::Regex => self.render_regex_body(cx),
        };
        let status = self.render_status(cx);

        div()
            .id("rail-root")
            .size_full()
            .relative()
            .p(px(crate::overlay_spec::FRAME_INSET))
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::dismiss))
            .text_color(c(theme::text::BODY))
            .font_family(body_font())
            .text_size(px(theme::type_scale::BODY_SIZE))
            .font_weight(FontWeight::NORMAL)
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .bg(c(theme::surfaces::PANEL))
                    .border_1()
                    .border_color(c(theme::surfaces::BORDER_BASE))
                    .child(
                        div()
                            .w(px(theme::layout::RAIL_WIDTH))
                            .flex_shrink_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .bg(c(theme::surfaces::CHROME))
                            .border_r_1()
                            .border_color(c(theme::surfaces::BORDER_SUBTLE))
                            .children(tools)
                            .child(div().flex_grow(1.0))
                            .child(hide),
                    )
                    .child(
                        div()
                            .flex_grow(1.0)
                            .h_full()
                            .flex()
                            .flex_col()
                            .child(plate)
                            .child(
                                div()
                                    .id("tool-body")
                                    .flex_grow(1.0)
                                    .overflow_y_scroll()
                                    .p(px(10.0))
                                    .child(body),
                            )
                            .child(status),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .top(px(crate::overlay_spec::FRAME_INSET + theme::layout::BRACKET_INSET))
                    .left(px(crate::overlay_spec::FRAME_INSET + theme::layout::BRACKET_INSET))
                    .w(px(theme::layout::BRACKET_SIZE))
                    .h(px(theme::layout::BRACKET_SIZE))
                    .border_t_1()
                    .border_l_1()
                    .border_color(c(theme::surfaces::BORDER_STRONG)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(crate::overlay_spec::FRAME_INSET + theme::layout::BRACKET_INSET))
                    .right(px(crate::overlay_spec::FRAME_INSET + theme::layout::BRACKET_INSET))
                    .w(px(theme::layout::BRACKET_SIZE))
                    .h(px(theme::layout::BRACKET_SIZE))
                    .border_t_1()
                    .border_r_1()
                    .border_color(c(theme::surfaces::BORDER_STRONG)),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(crate::overlay_spec::FRAME_INSET + theme::layout::BRACKET_INSET))
                    .left(px(crate::overlay_spec::FRAME_INSET + theme::layout::BRACKET_INSET))
                    .w(px(theme::layout::BRACKET_SIZE))
                    .h(px(theme::layout::BRACKET_SIZE))
                    .border_b_1()
                    .border_l_1()
                    .border_color(c(theme::surfaces::BORDER_STRONG)),
            )
            .child(
                div()
                    .absolute()
                    .bottom(px(crate::overlay_spec::FRAME_INSET + theme::layout::BRACKET_INSET))
                    .right(px(crate::overlay_spec::FRAME_INSET + theme::layout::BRACKET_INSET))
                    .w(px(theme::layout::BRACKET_SIZE))
                    .h(px(theme::layout::BRACKET_SIZE))
                    .border_b_1()
                    .border_r_1()
                    .border_color(c(theme::surfaces::BORDER_STRONG)),
            )
            .into_any_element()
    }
}
