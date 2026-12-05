//! Central desktop application configuration.
//!
//! This module is the single place that defines the initial window, render,
//! input and diagnostics settings for the desktop shell. Values are
//! conservative Bevy defaults with explicit project overrides only where
//! needed for a readable first-run experience.
//!
//! Platform-specific assumptions are documented; mobile profiles are out of
//! scope for M01-A–C.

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
    /// Not read in production or tests yet; expect applies to all targets.
    #[expect(
        dead_code,
        reason = "intentional M01 config boundary; reserved for measured render settings in later milestones"
    )]
    pub render: RenderConfig,
    pub input: InputConfig,
    /// Diagnostics boundary reserved for M01-D. Read by unit tests; production
    /// consumer is intentionally deferred, so the expectation is non-test only.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "intentional M01-D config boundary; no production consumer until diagnostics systems land"
        )
    )]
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
            // 1280×720 is a common, modest desktop default that fits most
            // developer machines without assuming a particular display size.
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
    // Intentionally empty for M01-A–C. Placeholder for future measured settings.
}

/// Input subsystem options for the desktop path.
#[derive(Debug, Clone)]
pub struct InputConfig {
    /// Whether keyboard input is processed by the desktop input layer.
    pub keyboard_enabled: bool,
    /// Whether mouse button / motion input is processed by the desktop input layer.
    pub mouse_enabled: bool,
}

impl Default for InputConfig {
    fn default() -> Self {
        Self {
            keyboard_enabled: true,
            mouse_enabled: true,
        }
    }
}

/// Diagnostics configuration boundary.
///
/// The presence of this struct establishes the configuration surface for
/// FPS / frame-time / simulation-tick instrumentation. Actual diagnostics
/// plugins and systems belong to M01-D and are not enabled here.
#[derive(Debug, Clone, Default)]
pub struct DiagnosticsConfig {
    /// When true, later work may enable FrameTimeDiagnosticsPlugin and related
    /// systems. Currently always false so that M01-A–C introduce no runtime cost.
    /// Read by unit tests; production consumer is deferred to M01-D.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "intentional M01-D field; no production consumer until diagnostics systems land"
        )
    )]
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

        // Diagnostics must stay off until M01-D.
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
