//! Central desktop application configuration.
//!
//! This module is the single place that defines the initial window, render,
//! input and diagnostics settings for the desktop shell. Values are
//! conservative Bevy defaults with explicit project overrides only where
//! needed for a readable first-run experience.

use bevy::prelude::*;
use bevy::window::{PresentMode, WindowResolution};

/// Top-level desktop configuration applied at application construction.
///
/// Inserted as a Bevy [`Resource`] by the composition root so runtime systems
/// (and tests) can inspect the active settings.
#[derive(Resource, Debug, Clone, Default)]
pub struct DesktopConfig {
    pub window: WindowConfig,
    /// Reserved for measured render settings (M01 config boundary).
    #[expect(
        dead_code,
        reason = "intentional M01 config boundary; reserved for measured render settings in later milestones"
    )]
    pub render: RenderConfig,
    pub input: InputConfig,
    pub diagnostics: DiagnosticsConfig,
}

/// Primary window settings for the initial desktop shell.
#[derive(Debug, Clone)]
pub struct WindowConfig {
    /// Window title shown by the OS.
    pub title: String,
    /// Initial physical resolution (width, height) passed to [`WindowResolution::new`].
    pub resolution: (u32, u32),
    /// Whether the window can be resized by the user.
    pub resizable: bool,
    /// Present mode. Fifo (vsync) is the conservative default for predictable
    /// frame timing on first desktop runs.
    pub present_mode: PresentMode,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "Bekratos Metropolis".to_string(),
            resolution: (1280, 720),
            resizable: true,
            present_mode: PresentMode::Fifo,
        }
    }
}

impl WindowConfig {
    /// Build the Bevy [`Window`] that will be used as the primary window.
    pub fn to_window(&self) -> Window {
        Window {
            title: self.title.clone(),
            resolution: WindowResolution::new(self.resolution.0, self.resolution.1),
            resizable: self.resizable,
            present_mode: self.present_mode,
            ..default()
        }
    }
}

/// Rendering-related options.
///
/// Kept deliberately minimal. No MSAA, shadow, or quality overrides are applied
/// yet; those require measured evidence (later milestones).
#[derive(Debug, Clone, Default)]
pub struct RenderConfig {
    // Intentionally empty. Placeholder for future measured settings.
}

/// Input subsystem options.
///
/// Flags are captured into plugin-internal state at construction time.
/// Mutating this resource later does **not** reconfigure the plugins.
#[derive(Debug, Clone)]
pub struct InputConfig {
    /// Whether keyboard input is processed by the desktop input layer.
    pub keyboard_enabled: bool,
    /// Whether mouse button input is processed by the desktop input layer.
    pub mouse_enabled: bool,
    /// Whether touch input is processed by the mobile touch prototype.
    pub touch_enabled: bool,
}

impl Default for InputConfig {
    fn default() -> Self {
        Self {
            keyboard_enabled: true,
            mouse_enabled: true,
            // Enabled by default so the prototype is active when events arrive;
            // headless desktop runs simply never produce TouchInput events.
            touch_enabled: true,
        }
    }
}

/// Diagnostics configuration boundary.
///
/// When `enabled` is true at app construction, frame-time diagnostics and the
/// fixed-tick counter are registered. Default remains `false` so ordinary
/// desktop runs pay no diagnostics cost.
#[derive(Debug, Clone, Default)]
pub struct DiagnosticsConfig {
    /// When true, register FPS/frame-time plugins and the fixed-tick counter.
    pub enabled: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_config_defaults_are_conservative() {
        let cfg = DesktopConfig::default();

        assert_eq!(cfg.window.title, "Bekratos Metropolis");
        assert_eq!(cfg.window.resolution, (1280, 720));
        assert!(cfg.window.resizable);
        assert_eq!(cfg.window.present_mode, PresentMode::Fifo);

        assert!(cfg.input.keyboard_enabled);
        assert!(cfg.input.mouse_enabled);
        assert!(cfg.input.touch_enabled);

        assert!(!cfg.diagnostics.enabled);
    }

    #[test]
    fn window_config_produces_matching_bevy_window() {
        let cfg = WindowConfig::default();
        let window = cfg.to_window();

        assert_eq!(window.title, "Bekratos Metropolis");
        assert_eq!(window.resolution.physical_width(), 1280);
        assert_eq!(window.resolution.physical_height(), 720);
        assert!(window.resizable);
        assert_eq!(window.present_mode, PresentMode::Fifo);
    }
}
