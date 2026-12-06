//! Runtime diagnostics (M01-E): FPS/frame-time plugins and FixedTickCounter on FixedUpdate.
//! Enabled only when DiagnosticsConfig.enabled is true at composition time.
//! Fixed ticks are separate from rendered frames; default fixed timestep is unchanged.

use bevy::diagnostic::{
    Diagnostic, DiagnosticPath, Diagnostics, FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin,
    RegisterDiagnostic,
};
use bevy::prelude::*;

/// Cumulative FixedUpdate executions since start (`u64`, wraps on overflow).
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct FixedTickCounter {
    pub count: u64,
}

/// Diagnostic path for the cumulative fixed-tick count.
pub const FIXED_TICK_COUNT: DiagnosticPath = DiagnosticPath::const_new("bekratos/fixed_tick_count");

/// Registers frame diagnostics and FixedTickCounter when diagnostics are enabled.
#[derive(Debug, Default)]
pub struct RuntimeDiagnosticsPlugin;

impl Plugin for RuntimeDiagnosticsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            FrameTimeDiagnosticsPlugin::default(),
            LogDiagnosticsPlugin::default(),
        ))
        .init_resource::<FixedTickCounter>()
        // Cumulative counter: no history (do not average a monotonic count).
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
    counter.count = counter.count.wrapping_add(1);
    let value = counter.count as f64;
    diagnostics.add_measurement(&FIXED_TICK_COUNT, || value);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::diagnostic::DiagnosticsStore;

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
        assert_eq!(app.world().resource::<FixedTickCounter>().count, 0);

        app.world_mut().run_schedule(FixedUpdate);
        assert_eq!(app.world().resource::<FixedTickCounter>().count, 1);

        for _ in 0..4 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        assert_eq!(app.world().resource::<FixedTickCounter>().count, 5);

        app.world_mut().run_schedule(Update);
        assert_eq!(app.world().resource::<FixedTickCounter>().count, 5);
    }

    #[test]
    fn fixed_tick_counter_tracks_n_explicit_fixed_updates() {
        // Deterministic multi-tick path: N FixedUpdate runs => count == N.
        // (ManualDuration under MinimalPlugins did not drive FixedUpdate in CI.)
        let mut app = headless_with_diagnostics();
        assert_eq!(app.world().resource::<FixedTickCounter>().count, 0);

        const N: u64 = 16;
        for _ in 0..N {
            app.world_mut().run_schedule(FixedUpdate);
        }
        assert_eq!(app.world().resource::<FixedTickCounter>().count, N);

        app.world_mut().run_schedule(Update);
        assert_eq!(app.world().resource::<FixedTickCounter>().count, N);
    }

    #[test]
    fn fixed_tick_counter_unaffected_by_update_only() {
        let mut app = headless_with_diagnostics();
        assert_eq!(app.world().resource::<FixedTickCounter>().count, 0);

        app.world_mut().run_schedule(Update);
        assert_eq!(app.world().resource::<FixedTickCounter>().count, 0);

        app.world_mut().run_schedule(FixedUpdate);
        assert_eq!(app.world().resource::<FixedTickCounter>().count, 1);

        app.world_mut().run_schedule(Update);
        assert_eq!(app.world().resource::<FixedTickCounter>().count, 1);
    }

    #[test]
    fn fixed_tick_diagnostic_has_zero_history() {
        let mut app = headless_with_diagnostics();
        app.update();

        let store = app.world().resource::<DiagnosticsStore>();
        let diag = store
            .get(&FIXED_TICK_COUNT)
            .expect("fixed_tick_count must be registered");
        assert_eq!(diag.history_len(), 0);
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
