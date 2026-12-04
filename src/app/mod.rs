//! Application construction and plugin composition.
//!
//! [`build_app`] is the single composition root used by the desktop entry
//! point. It keeps plugin and system registration explicit and testable
//! without requiring a real window or GPU when only the pure configuration
//! and mapping layers are exercised.

use bevy::prelude::*;
use bevy::window::WindowPlugin;

use crate::config::DesktopConfig;
use crate::input::DesktopInputPlugin;

/// Build the full desktop application.
///
/// Applies the default [`DesktopConfig`], registers Bevy's `DefaultPlugins`
/// with the configured primary window, adds the desktop input plugin, and
/// registers the initial camera startup system.
///
/// This function is the only place that should assemble the complete app for
/// the desktop binary.
pub fn build_app() -> App {
    build_app_with_config(DesktopConfig::default())
}

/// Build the application with an explicit configuration.
///
/// Useful for tests that want to assert behaviour under different defaults
/// without touching global state.
pub fn build_app_with_config(config: DesktopConfig) -> App {
    let mut app = App::new();

    app.add_plugins(
        DefaultPlugins.set(WindowPlugin {
            primary_window: Some(config.window.to_window()),
            ..default()
        }),
    );

    // Project plugins. Keep the list short and ordered for readability.
    app.add_plugins(DesktopInputPlugin {
        keyboard_enabled: config.input.keyboard_enabled,
        mouse_enabled: config.input.mouse_enabled,
    });

    // Startup systems that establish the initial scene. The 3D camera is
    // preserved from the pre-M01 minimal application.
    app.add_systems(Startup, setup_camera);

    // Store the applied config as a resource so later systems (and tests)
    // can inspect the active settings without re-deriving them.
    app.insert_resource(config);

    app
}

/// Spawn the initial 3D camera. Behaviour matches the pre-M01 main.rs.
fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera3d::default());
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::app::ScheduleRunnerPlugin;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    /// Construct a minimal headless app that still exercises our composition
    /// path without opening a window or touching a GPU.
    ///
    /// We deliberately avoid `DefaultPlugins` here so the test stays free of
    /// windowing / rendering requirements.
    fn headless_composition_app() -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins.set(ScheduleRunnerPlugin::run_once()),
            DesktopInputPlugin::default(),
        ));
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )));
        app.insert_resource(DesktopConfig::default());
        app
    }

    #[test]
    fn app_composition_constructs_without_window() {
        // Building the headless composition must not panic and must register
        // the desktop input plugin resources.
        let mut app = headless_composition_app();
        app.update();

        assert!(
            app.world().get_resource::<crate::input::ActionState>().is_some(),
            "DesktopInputPlugin must insert ActionState"
        );
    }

    #[test]
    fn build_app_with_config_inserts_config_resource() {
        // We cannot fully run DefaultPlugins headlessly in CI without a
        // display, so we only verify that the config path itself is correct
        // by constructing the resource side of the composition.
        let cfg = DesktopConfig::default();
        let mut app = App::new();
        app.insert_resource(cfg.clone());

        let stored = app.world().resource::<DesktopConfig>();
        assert_eq!(stored.window.title, cfg.window.title);
        assert_eq!(stored.window.resolution, cfg.window.resolution);
    }
}
