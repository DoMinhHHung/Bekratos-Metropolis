//! Runtime diagnostics (M01-E).
//!
//! When [`crate::config::DiagnosticsConfig::enabled`] is true at composition
//! time, this module registers:
//!
//! - Bevy [`FrameTimeDiagnosticsPlugin`] — FPS, frame time, frame count
//! - Bevy [`LogDiagnosticsPlugin`] — periodic console output for developers
//! - Project-owned [`FixedTickCounter`] incremented on [`FixedUpdate`]
//! - A custom diagnostic path reporting the cumulative fixed-tick count
//!
//! Rendered frames (Update / frame-time diagnostics) and fixed simulation ticks
//! (FixedUpdate / FixedTickCounter) are intentionally separate measurements.
//! This counter does **not** imply city-simulation logic exists.
//!
//! Overflow policy: the counter is a `u64` that wraps on overflow (documented;
//! not reachable in practical session lengths at the default fixed timestep).

use bevy::diagnostic::{
    Diagnostic, DiagnosticPath, Diagnostics, FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin,
    RegisterDiagnostic,
};
use bevy::prelude::*;

/// Cumulative number of [`FixedUpdate`] schedules executed since app start.
///
/// Monotonic until `u64` wrap-around. Distinct from rendered frame count.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct FixedTickCounter {
    pub count: u64,
}

impl FixedTickCounter {
    /// Current cumulative fixed-tick count.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "intentional diagnostics API; exercised by unit tests and measurement path"
        )
    )]
    pub fn count(self) -> u64 {
        self.count
    }
}

/// Diagnostic path for the cumulative fixed-tick count.
pub const FIXED_TICK_COUNT: DiagnosticPath = DiagnosticPath::const_new("bekratos/fixed_tick_count");

/// Plugin that activates frame and fixed-tick diagnostics.
///
/// Construct only when `DiagnosticsConfig.enabled` is true. Adding this plugin
/// when diagnostics are disabled would still register systems and is avoided
/// by the composition root.
#[derive(Debug, Default)]
pub struct RuntimeDiagnosticsPlugin;

impl Plugin for RuntimeDiagnosticsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            FrameTimeDiagnosticsPlugin::default(),
            LogDiagnosticsPlugin::default(),
        ))
        .init_resource::<FixedTickCounter>()
        .register_diagnostic(Diagnostic::new(FIXED_TICK_COUNT).with_suffix(" ticks"))
        .add_systems(FixedUpdate, increment_fixed_tick_counter);
    }
}

fn increment_fixed_tick_counter(
    mut counter: ResMut<FixedTickCounter>,
    mut diagnostics: Diagnostics,
) {
    // Wrapping add documents overflow policy for the u64 counter.
    counter.count = counter.count.wrapping_add(1);
    let value = counter.count as f64;
    diagnostics.add_measurement(&FIXED_TICK_COUNT, || value);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::diagnostic::DiagnosticsStore;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    fn headless_with_diagnostics() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(RuntimeDiagnosticsPlugin);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )));
        app
    }

    #[test]
    fn fixed_tick_counter_increments_on_fixed_update() {
        let mut app = headless_with_diagnostics();
        assert_eq!(app.world().resource::<FixedTickCounter>().count(), 0);

        for _ in 0..10 {
            app.update();
        }

        assert!(
            app.world().resource::<FixedTickCounter>().count() > 0,
            "FixedTickCounter must increment when FixedUpdate runs"
        );
    }

    #[test]
    fn fixed_tick_counter_unaffected_by_update_only() {
        // Explicit schedule isolation: Update alone must not advance the counter;
        // FixedUpdate alone advances it by exactly one.
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(RuntimeDiagnosticsPlugin);

        let initial = app.world().resource::<FixedTickCounter>().count();
        assert_eq!(initial, 0);

        app.world_mut().run_schedule(Update);
        assert_eq!(
            app.world().resource::<FixedTickCounter>().count(),
            initial,
            "Update without FixedUpdate must not increment FixedTickCounter"
        );

        app.world_mut().run_schedule(FixedUpdate);
        assert_eq!(
            app.world().resource::<FixedTickCounter>().count(),
            initial + 1,
            "one FixedUpdate must increment the counter by exactly one"
        );

        app.world_mut().run_schedule(Update);
        assert_eq!(
            app.world().resource::<FixedTickCounter>().count(),
            initial + 1,
            "a subsequent Update must leave the counter unchanged"
        );
    }

    #[test]
    fn frame_time_diagnostic_paths_registered_when_enabled() {
        let mut app = headless_with_diagnostics();
        app.update();

        let store = app.world().resource::<DiagnosticsStore>();
        assert!(
            store.get(&FrameTimeDiagnosticsPlugin::FPS).is_some(),
            "FPS diagnostic must be registered"
        );
        assert!(
            store.get(&FrameTimeDiagnosticsPlugin::FRAME_TIME).is_some(),
            "FRAME_TIME diagnostic must be registered"
        );
        assert!(
            store
                .get(&FrameTimeDiagnosticsPlugin::FRAME_COUNT)
                .is_some(),
            "FRAME_COUNT diagnostic must be registered"
        );
        assert!(
            store.get(&FIXED_TICK_COUNT).is_some(),
            "fixed_tick_count diagnostic must be registered"
        );
    }

    #[test]
    fn diagnostics_plugin_not_present_means_no_fixed_tick_resource() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.update();

        assert!(
            app.world().get_resource::<FixedTickCounter>().is_none(),
            "FixedTickCounter must not exist when RuntimeDiagnosticsPlugin is absent"
        );
    }
}
