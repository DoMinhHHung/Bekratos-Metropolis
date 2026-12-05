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
/// Read the public `count` field directly; no redundant getter.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct FixedTickCounter {
    pub count: u64,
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
        // Cumulative counter: no history / no smoothing (do not average a counter).
        .register_diagnostic(
            Diagnostic::new(FIXED_TICK_COUNT)
                .with_suffix(" ticks")
                .with_max_history_length(0),
        )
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
        app
    }

    #[test]
    fn fixed_tick_counter_increments_exactly_on_fixed_update() {
        let mut app = headless_with_diagnostics();
        assert_eq!(app.world().resource::<FixedTickCounter>().count, 0);

        app.world_mut().run_schedule(Update);
        assert_eq!(
            app.world().resource::<FixedTickCounter>().count,
            0,
            "Update alone must not change the counter"
        );

        app.world_mut().run_schedule(FixedUpdate);
        assert_eq!(app.world().resource::<FixedTickCounter>().count, 1);

        for _ in 0..4 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        assert_eq!(app.world().resource::<FixedTickCounter>().count, 5);

        app.world_mut().run_schedule(Update);
        assert_eq!(
            app.world().resource::<FixedTickCounter>().count,
            5,
            "Update after FixedUpdate must leave the counter unchanged"
        );
    }

    #[test]
    fn fixed_tick_counter_tracks_manual_time_steps() {
        // Default fixed timestep is 1/64 s. Drive time explicitly so the number
        // of FixedUpdate runs per app.update() is deterministic.
        let mut app = headless_with_diagnostics();

        // Large step: many fixed ticks in one update.
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            250,
        )));
        app.update();
        let after_large = app.world().resource::<FixedTickCounter>().count;
        // 250ms / (1000/64 ms) ≈ 16 fixed steps; allow a small band for Bevy's
        // accumulator edge behaviour without using wall-clock sleeps.
        assert!(
            (15..=17).contains(&after_large),
            "expected ~16 fixed ticks for 250ms at 64Hz, got {after_large}"
        );

        // Tiny step: zero additional fixed ticks.
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_nanos(1)));
        app.update();
        assert_eq!(
            app.world().resource::<FixedTickCounter>().count,
            after_large,
            "sub-timestep ManualDuration must not advance FixedTickCounter"
        );
    }

    #[test]
    fn fixed_tick_counter_unaffected_by_update_only() {
        let mut app = headless_with_diagnostics();

        let initial = app.world().resource::<FixedTickCounter>().count;
        assert_eq!(initial, 0);

        app.world_mut().run_schedule(Update);
        assert_eq!(app.world().resource::<FixedTickCounter>().count, initial);

        app.world_mut().run_schedule(FixedUpdate);
        assert_eq!(
            app.world().resource::<FixedTickCounter>().count,
            initial + 1
        );

        app.world_mut().run_schedule(Update);
        assert_eq!(
            app.world().resource::<FixedTickCounter>().count,
            initial + 1
        );
    }

    #[test]
    fn fixed_tick_diagnostic_has_zero_history() {
        let mut app = headless_with_diagnostics();
        app.update();

        let store = app.world().resource::<DiagnosticsStore>();
        let diag = store
            .get(&FIXED_TICK_COUNT)
            .expect("fixed_tick_count must be registered");
        assert_eq!(
            diag.history_len(),
            0,
            "cumulative FIXED_TICK_COUNT must not keep a smoothing history"
        );
    }

    #[test]
    fn frame_time_diagnostic_paths_registered_when_enabled() {
        let mut app = headless_with_diagnostics();
        app.update();

        let store = app.world().resource::<DiagnosticsStore>();
        assert!(store.get(&FrameTimeDiagnosticsPlugin::FPS).is_some());
        assert!(store.get(&FrameTimeDiagnosticsPlugin::FRAME_TIME).is_some());
        assert!(
            store
                .get(&FrameTimeDiagnosticsPlugin::FRAME_COUNT)
                .is_some()
        );
        assert!(store.get(&FIXED_TICK_COUNT).is_some());
    }

    #[test]
    fn diagnostics_plugin_not_present_means_no_fixed_tick_resource() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.update();

        assert!(app.world().get_resource::<FixedTickCounter>().is_none());
    }
}
