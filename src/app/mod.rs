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

    // Desktop-only: windowing / rendering. Not exercised by headless unit tests.
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(config.window.to_window()),
        ..default()
    }));

    // Project-owned composition that is safe to unit-test without a display.
    configure_project(&mut app, config);

    app
}

/// Register project plugins, startup systems and the config resource.
///
/// Extracted so headless tests can exercise the same insertion path that
/// production uses, without constructing `DefaultPlugins` (which requires a
/// display / GPU in normal CI environments).
///
/// `DesktopInputPlugin` captures `config.input.keyboard_enabled` /
/// `mouse_enabled` into internal flags at construction time. Mutating the
/// inserted `DesktopConfig` resource later does **not** reconfigure those flags.
fn configure_project(app: &mut App, config: DesktopConfig) {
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
}

/// Spawn the initial 3D camera. Behaviour matches the pre-M01 main.rs.
fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera3d::default());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{InputConfig, WindowConfig};
    use crate::input::{ActionState, DesktopAction};
    use bevy::input::ButtonInput;

    /// Headless composition using the same project-owned path as production.
    ///
    /// Does **not** construct `DefaultPlugins` / a real window. Coverage is
    /// limited to `configure_project` (input plugin + config resource + camera
    /// startup registration).
    fn headless_project_app(config: DesktopConfig) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        configure_project(&mut app, config);
        app
    }

    fn seed_raw_input(app: &mut App) {
        app.init_resource::<ButtonInput<KeyCode>>();
        app.init_resource::<ButtonInput<MouseButton>>();
    }

    #[test]
    fn app_composition_registers_input_config_and_camera() {
        let mut app = headless_project_app(DesktopConfig::default());
        app.update();

        assert!(
            app.world()
                .get_resource::<ActionState>()
                .is_some(),
            "DesktopInputPlugin must insert ActionState"
        );
        assert!(
            app.world().get_resource::<DesktopConfig>().is_some(),
            "configure_project must insert DesktopConfig"
        );
        // Startup system must have spawned the initial 3D camera.
        let mut cameras = app.world_mut().query::<&Camera3d>();
        assert_eq!(
            cameras.iter(app.world()).count(),
            1,
            "setup_camera must spawn exactly one Camera3d"
        );
    }

    #[test]
    fn configure_project_inserts_supplied_config_resource() {
        // Exercises the actual insertion path used by build_app_with_config
        // (via configure_project). Does not claim to cover DefaultPlugins.
        let cfg = DesktopConfig {
            window: WindowConfig {
                title: "test-title".to_string(),
                resolution: (800, 600),
                ..WindowConfig::default()
            },
            ..DesktopConfig::default()
        };

        let mut app = headless_project_app(cfg.clone());
        app.update();

        let stored = app.world().resource::<DesktopConfig>();
        assert_eq!(stored.window.title, "test-title");
        assert_eq!(stored.window.resolution, (800, 600));
        assert!(stored.input.keyboard_enabled);
        assert!(!stored.diagnostics.enabled);
    }

    #[test]
    fn config_keyboard_disabled_is_honoured_via_configure_project() {
        // Exercises the real composition path: config → configure_project →
        // DesktopInputPlugin flags → map_desktop_input. Does not construct
        // DesktopInputPlugin directly.
        let cfg = DesktopConfig {
            input: InputConfig {
                keyboard_enabled: false,
                mouse_enabled: true,
            },
            ..DesktopConfig::default()
        };

        let mut app = headless_project_app(cfg);
        seed_raw_input(&mut app);

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.press(KeyCode::Escape);
        }
        app.update();

        let state = app.world().resource::<ActionState>();
        assert!(
            !state.just_pressed(DesktopAction::RequestExit),
            "keyboard_enabled=false via configure_project must suppress RequestExit"
        );
        assert!(!state.pressed(DesktopAction::RequestExit));
    }
}
