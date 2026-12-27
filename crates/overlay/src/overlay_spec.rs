//! Pure specification of the overlay layer-shell surface.
//!
//! The surface is a bounded 628×640 panel centered on the selected output. It
//! is never full-output: a bounded surface cannot become a pointer or keyboard
//! trap, and the compositor always leaves the rest of the screen interactive.

use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
use gpui::{
    App, Bounds, DisplayId, Pixels, Size, WindowBackgroundAppearance, WindowBounds, WindowKind,
    WindowOptions, point, px, size,
};

use crate::ui::theme::layout;

/// Logical size of the Rail panel.
pub const PANEL_SIZE: Size<Pixels> = Size {
    width: px(layout::PANEL_WIDTH),
    height: px(layout::PANEL_HEIGHT),
};

/// Inset of the framed panel inside the surface. The frame fills the full
/// 628×640 surface, so there is no outer transparent margin.
pub const FRAME_INSET: f32 = 0.0;

/// The layer-shell surface the overlay opens.
#[derive(Debug, Clone, PartialEq)]
pub struct OverlaySpec {
    pub width: f32,
    pub height: f32,
    pub layer: Layer,
    pub namespace: String,
    pub keyboard_interactivity: KeyboardInteractivity,
    /// Empty anchors keep the surface at its requested size; the compositor
    /// centers an unanchored layer surface on its target output.
    pub anchor: Anchor,
    pub margin: Option<(Pixels, Pixels, Pixels, Pixels)>,
    pub exclusive_zone: Option<Pixels>,
    pub transparent: bool,
}

impl Default for OverlaySpec {
    fn default() -> Self {
        Self {
            width: layout::PANEL_WIDTH,
            height: layout::PANEL_HEIGHT,
            layer: Layer::Overlay,
            namespace: "poe2-overlay".to_string(),
            keyboard_interactivity: KeyboardInteractivity::OnDemand,
            anchor: Anchor::empty(),
            margin: None,
            // -1 asks layer-shell not to reserve space or occlude the game.
            exclusive_zone: Some(px(-1.0)),
            transparent: true,
        }
    }
}

impl OverlaySpec {
    pub fn size(&self) -> Size<Pixels> {
        size(px(self.width), px(self.height))
    }

    /// The `LayerShellOptions` passed in `WindowKind::LayerShell`.
    pub fn layer_shell_options(&self) -> LayerShellOptions {
        LayerShellOptions {
            namespace: self.namespace.clone(),
            layer: self.layer,
            anchor: self.anchor,
            exclusive_zone: self.exclusive_zone,
            exclusive_edge: None,
            margin: self.margin,
            keyboard_interactivity: self.keyboard_interactivity,
        }
    }

    /// Bounds centered on `display_id` (or the primary display when `None`).
    pub fn window_bounds(&self, display_id: Option<DisplayId>, cx: &App) -> WindowBounds {
        WindowBounds::centered(display_id, self.size(), cx)
    }

    /// Window options for the layer-shell surface.
    ///
    /// `visible` starts false in the warm app; the shell still maps a bounded
    /// transparent surface with an empty input region until a trigger shows it.
    pub fn window_options(
        &self,
        display_id: Option<DisplayId>,
        cx: &App,
        visible: bool,
    ) -> WindowOptions {
        WindowOptions {
            window_bounds: Some(self.window_bounds(display_id, cx)),
            titlebar: None,
            focus: false,
            show: visible,
            kind: WindowKind::LayerShell(self.layer_shell_options()),
            is_movable: false,
            app_owns_titlebar_drag: false,
            inactive_frame_interval: None,
            low_power_frame_interval: None,
            thermal_frame_interval: None,
            is_resizable: false,
            is_minimizable: false,
            display_id,
            window_background: if self.transparent {
                WindowBackgroundAppearance::Transparent
            } else {
                WindowBackgroundAppearance::Opaque
            },
            app_id: Some("io.olund.poe2overlay".to_string()),
            window_min_size: Some(self.size()),
            window_decorations: None,
            icon: None,
            tabbing_identifier: None,
            use_display_p3: false,
        }
    }

    /// Pointer-input rectangles in window coordinates.
    ///
    /// Pointer-input rectangles. The frame fills the surface, so the whole
    /// bounded panel receives pointer input; everything outside the surface
    /// still passes through to the game.
    pub fn input_rectangles(&self) -> Vec<Bounds<Pixels>> {
        let inset = px(FRAME_INSET);
        let width = px((self.width - 2.0 * FRAME_INSET).max(1.0));
        let height = px((self.height - 2.0 * FRAME_INSET).max(1.0));
        vec![Bounds::new(point(inset, inset), size(width, height))]
    }
}

/// Input region for the shell: empty while hidden so clicks pass through,
/// the panel rectangles while visible.
pub fn input_region(visible: bool, spec: &OverlaySpec) -> Vec<Bounds<Pixels>> {
    if visible {
        spec.input_rectangles()
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_to_overlay_layer_shell_options() {
        let spec = OverlaySpec::default();
        let options = spec.layer_shell_options();
        assert_eq!(options.namespace, "poe2-overlay");
        assert_eq!(options.layer, Layer::Overlay);
        assert_eq!(options.keyboard_interactivity, KeyboardInteractivity::OnDemand);
        assert_eq!(options.anchor, Anchor::empty());
        assert_eq!(options.exclusive_zone, Some(px(-1.0)));
        assert!(spec.transparent);
        assert_eq!(spec.size(), size(px(628.0), px(640.0)));
        assert_eq!(spec.width, 628.0);
        assert_eq!(spec.height, 640.0);
    }

    #[test]
    fn surface_is_bounded_and_never_full_output() {
        let spec = OverlaySpec::default();
        let bounds = spec.size();
        // A full-output surface would be anchored to opposite edges or sized to
        // the display; this one is always the fixed panel rectangle.
        assert_eq!(spec.anchor, Anchor::empty());
        assert_eq!(bounds.width, px(628.0));
        assert_eq!(bounds.height, px(640.0));
        assert!(bounds.width < px(1920.0) && bounds.height < px(1080.0));
        let region = spec.input_rectangles();
        assert_eq!(region.len(), 1);
        assert_eq!(region[0].origin, point(px(0.0), px(0.0)));
        assert_eq!(region[0].size, size(px(628.0), px(640.0)));
    }

    #[test]
    fn hidden_lifecycle_input_region_is_empty() {
        let spec = OverlaySpec::default();
        assert!(input_region(false, &spec).is_empty());
        assert_eq!(input_region(true, &spec), spec.input_rectangles());
    }
}
