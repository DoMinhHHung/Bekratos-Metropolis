//! Application construction and plugin composition.
//!
//! [`build_app`] is the single composition root used by the desktop entry
//! point. It keeps plugin and system registration explicit and testable
//! without requiring a real window or GPU when only the pure configuration
//! and mapping layers are exercised.

use bevy::prelude::*;
use bevy::window::WindowPlugin;

use crate::config::DesktopConfig;
use crate::diagnostics::RuntimeDiagnosticsPlugin;
use crate::input::DesktopInputPlugin;

/// Build the full desktop application.
pub fn build_app() -> App {
    build_app_with_config(DesktopConfig::default())
}

/// Build the application with an explicit configuration.
pub fn build_app_with_config(config: DesktopConfig) -> App {
    let mut app = App::new();

    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(config.window.to_window()),
        ..default()
    }));

    configure_project(&mut app, config);

    app
}

/// Register project plugins, startup systems and the config resource.
///
/// `DesktopInputPlugin` captures input enable flags at construction time.
/// `RuntimeDiagnosticsPlugin` is added only when `config.diagnostics.enabled`
/// is true — disabled builds pay no diagnostics system cost.
fn configure_project(app: &mut App, config: DesktopConfig) {
    app.add_plugins(DesktopInputPlugin {
        keyboard_enabled: config.input.keyboard_enabled,
        mouse_enabled: config.input.mouse_enabled,
        touch_enabled: config.input.touch_enabled,
    });

    if config.diagnostics.enabled {
        app.add_plugins(RuntimeDiagnosticsPlugin);
    }

    app.add_systems(Startup, setup_camera);
    app.insert_resource(config);
}

fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera3d::default());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DiagnosticsConfig, InputConfig, WindowConfig};
    use crate::diagnostics::FixedTickCounter;
    use crate::input::{ActionState, DesktopAction, TouchState};
    use bevy::input::ButtonInput;
    use bevy::input::touch::{TouchInput, TouchPhase};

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

        assert!(app.world().get_resource::<ActionState>().is_some());
        assert!(app.world().get_resource::<TouchState>().is_some());
        assert!(app.world().get_resource::<DesktopConfig>().is_some());
        let mut cameras = app.world_mut().query::<&Camera3d>();
        assert_eq!(cameras.iter(app.world()).count(), 1);
    }

    #[test]
    fn diagnostics_disabled_by_default_skips_fixed_tick_resource() {
        let mut app = headless_project_app(DesktopConfig::default());
        app.update();
        assert!(
            app.world().get_resource::<FixedTickCounter>().is_none(),
            "default diagnostics.enabled=false must not register FixedTickCounter"
        );
        assert!(!app.world().resource::<DesktopConfig>().diagnostics.enabled);
    }

    #[test]
    fn diagnostics_enabled_registers_fixed_tick_counter() {
        let cfg = DesktopConfig {
            diagnostics: DiagnosticsConfig { enabled: true },
            ..DesktopConfig::default()
        };
        let mut app = headless_project_app(cfg);
        app.update();
        assert!(
            app.world().get_resource::<FixedTickCounter>().is_some(),
            "diagnostics.enabled=true must register FixedTickCounter via configure_project"
        );
    }

    #[test]
    fn config_touch_disabled_via_configure_project() {
        let cfg = DesktopConfig {
            input: InputConfig {
                keyboard_enabled: true,
                mouse_enabled: true,
                touch_enabled: false,
            },
            ..DesktopConfig::default()
        };
        let mut app = headless_project_app(cfg);
        seed_raw_input(&mut app);

        app.world_mut().write_message(TouchInput {
            phase: TouchPhase::Started,
            position: Vec2::ZERO,
            force: None,
            id: 7,
            window: Entity::PLACEHOLDER,
        });
        app.update();

        assert!(
            !app.world().resource::<TouchState>().is_active(7),
            "touch_enabled=false via configure_project must ignore TouchInput"
        );
    }

    #[test]
    fn config_keyboard_disabled_is_honoured_via_configure_project() {
        let cfg = DesktopConfig {
            input: InputConfig {
                keyboard_enabled: false,
                mouse_enabled: true,
                touch_enabled: true,
            },
            ..DesktopConfig::default()
        };
        let mut app = headless_project_app(cfg);
        seed_raw_input(&mut app);

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.press(KeyCode::Escape);
            let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            mouse.press(MouseButton::Left);
        }
        app.update();

        let state = app.world().resource::<ActionState>();
        assert!(!state.just_pressed(DesktopAction::RequestExit));
        assert!(!state.pressed(DesktopAction::RequestExit));
        // Control: input systems ran; enabled mouse path still maps.
        assert!(
            state.just_pressed(DesktopAction::PrimaryPointer),
            "mouse mapping must still work when keyboard is disabled via configure_project"
        );
        assert!(state.pressed(DesktopAction::PrimaryPointer));
    }

    #[test]
    fn configure_project_inserts_supplied_config_resource() {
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
    }
}
