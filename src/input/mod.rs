//! Desktop mouse / keyboard input path.
//!
//! This module establishes a clear boundary between Bevy's raw input resources
//! (`ButtonInput<KeyCode>`, `ButtonInput<MouseButton>`) and a small set of
//! logical actions that future systems can consume.
//!
//! No camera navigation, world editing, road placement or simulation commands
//! are defined here — those belong to later milestones. The current action set
//! is intentionally minimal and shell-oriented so the mapping infrastructure
//! can be tested in isolation.
//!
//! `DesktopAction::RequestExit` is mapped from Escape by default but has **no
//! runtime consumer** in M01-A–C (nothing calls `AppExit`). A later milestone
//! may wire it once a shell-level quit path is approved.

use bevy::prelude::*;

/// Logical actions produced by the desktop input layer.
///
/// Keep this enum free of gameplay semantics until those controls are approved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesktopAction {
    /// Request that the application exit (mapped from Escape by default).
    ///
    /// Mapped only; no system consumes this action in M01-A–C.
    RequestExit,
    /// Primary pointer action (left mouse button).
    PrimaryPointer,
    /// Secondary pointer action (right mouse button).
    SecondaryPointer,
}

/// Current state of each logical action for a single frame.
///
/// Distinguishes just-pressed, held, and just-released so consumers can choose
/// the semantics they need without re-querying Bevy's raw input.
#[derive(Resource, Debug, Clone, Default)]
pub struct ActionState {
    just_pressed: Vec<DesktopAction>,
    pressed: Vec<DesktopAction>,
    just_released: Vec<DesktopAction>,
}

impl ActionState {
    /// True if the action was pressed on this frame only.
    ///
    /// Used by unit tests today; production systems will consume this in later
    /// milestones. Expectation is non-test only so `--all-targets` stays clean.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "intentional consumer API for future systems; exercised by unit tests"
        )
    )]
    pub fn just_pressed(&self, action: DesktopAction) -> bool {
        self.just_pressed.contains(&action)
    }

    /// True if the action is currently held.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "intentional consumer API for future systems; exercised by unit tests"
        )
    )]
    pub fn pressed(&self, action: DesktopAction) -> bool {
        self.pressed.contains(&action)
    }

    /// True if the action was released on this frame only.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "intentional consumer API for future systems; exercised by unit tests"
        )
    )]
    pub fn just_released(&self, action: DesktopAction) -> bool {
        self.just_released.contains(&action)
    }

    /// Clear transient edges; called at the start of each update before mapping.
    fn clear_edges(&mut self) {
        self.just_pressed.clear();
        self.just_released.clear();
    }
}

/// Default key / mouse bindings for the desktop shell.
#[derive(Resource, Debug, Clone)]
pub struct DesktopInputMap {
    pub exit: KeyCode,
    pub primary_pointer: MouseButton,
    pub secondary_pointer: MouseButton,
}

impl Default for DesktopInputMap {
    fn default() -> Self {
        Self {
            exit: KeyCode::Escape,
            primary_pointer: MouseButton::Left,
            secondary_pointer: MouseButton::Right,
        }
    }
}

/// Plugin that registers the desktop input mapping systems and resources.
///
/// `keyboard_enabled` / `mouse_enabled` are captured into [`InputPluginFlags`]
/// at plugin construction time. Mutating `DesktopConfig` at runtime does **not**
/// dynamically reconfigure these flags.
#[derive(Debug, Clone)]
pub struct DesktopInputPlugin {
    pub keyboard_enabled: bool,
    pub mouse_enabled: bool,
}

impl Default for DesktopInputPlugin {
    fn default() -> Self {
        Self {
            keyboard_enabled: true,
            mouse_enabled: true,
        }
    }
}

impl Plugin for DesktopInputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ActionState>()
            .init_resource::<DesktopInputMap>()
            .insert_resource(InputPluginFlags {
                keyboard_enabled: self.keyboard_enabled,
                mouse_enabled: self.mouse_enabled,
            })
            .add_systems(Update, map_desktop_input);
    }
}

/// Flags captured from [`DesktopInputPlugin`] at construction.
///
/// Runtime changes to `DesktopConfig.input` do not update these values.
#[derive(Resource, Debug, Clone, Copy)]
struct InputPluginFlags {
    keyboard_enabled: bool,
    mouse_enabled: bool,
}

/// Translate Bevy raw input into [`ActionState`] for the current frame.
fn map_desktop_input(
    keyboard: Option<Res<ButtonInput<KeyCode>>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    map: Res<DesktopInputMap>,
    flags: Res<InputPluginFlags>,
    mut state: ResMut<ActionState>,
) {
    state.clear_edges();
    // Keep `pressed` accurate by rebuilding it each frame from current sources.
    state.pressed.clear();

    if flags.keyboard_enabled
        && let Some(ref keyboard) = keyboard
    {
        apply_key(keyboard, map.exit, DesktopAction::RequestExit, &mut state);
    }

    if flags.mouse_enabled
        && let Some(ref mouse) = mouse
    {
        apply_mouse(
            mouse,
            map.primary_pointer,
            DesktopAction::PrimaryPointer,
            &mut state,
        );
        apply_mouse(
            mouse,
            map.secondary_pointer,
            DesktopAction::SecondaryPointer,
            &mut state,
        );
    }
}

fn apply_key(
    input: &ButtonInput<KeyCode>,
    key: KeyCode,
    action: DesktopAction,
    state: &mut ActionState,
) {
    if input.just_pressed(key) {
        state.just_pressed.push(action);
    }
    if input.pressed(key) {
        state.pressed.push(action);
    }
    if input.just_released(key) {
        state.just_released.push(action);
    }
}

fn apply_mouse(
    input: &ButtonInput<MouseButton>,
    button: MouseButton,
    action: DesktopAction,
    state: &mut ActionState,
) {
    if input.just_pressed(button) {
        state.just_pressed.push(action);
    }
    if input.pressed(button) {
        state.pressed.push(action);
    }
    if input.just_released(button) {
        state.just_released.push(action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// MinimalPlugins does not run Bevy's InputPlugin lifecycle, so raw
    /// `ButtonInput` edge sets are not cleared automatically between frames.
    /// Tests that simulate multi-frame press/release must call `clear()` on
    /// the resource before the next simulated frame, matching what the real
    /// input systems would do.
    fn seed_raw_input(app: &mut App) {
        app.init_resource::<ButtonInput<KeyCode>>();
        app.init_resource::<ButtonInput<MouseButton>>();
    }

    fn app_with_default_input() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(DesktopInputPlugin::default());
        seed_raw_input(&mut app);
        app
    }

    #[test]
    fn production_mapping_escape_to_request_exit() {
        let mut app = app_with_default_input();

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.press(KeyCode::Escape);
        }
        app.update();

        let state = app.world().resource::<ActionState>();
        assert!(
            state.just_pressed(DesktopAction::RequestExit),
            "Escape must map to RequestExit via map_desktop_input"
        );
        assert!(state.pressed(DesktopAction::RequestExit));
        // Must not accidentally map Escape to a pointer action.
        assert!(!state.just_pressed(DesktopAction::PrimaryPointer));
        assert!(!state.just_pressed(DesktopAction::SecondaryPointer));
    }

    #[test]
    fn production_mapping_left_mouse_to_primary_pointer() {
        let mut app = app_with_default_input();

        {
            let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            mouse.press(MouseButton::Left);
        }
        app.update();

        let state = app.world().resource::<ActionState>();
        assert!(
            state.just_pressed(DesktopAction::PrimaryPointer),
            "Left mouse must map to PrimaryPointer via map_desktop_input"
        );
        assert!(state.pressed(DesktopAction::PrimaryPointer));
        assert!(!state.just_pressed(DesktopAction::SecondaryPointer));
        assert!(!state.just_pressed(DesktopAction::RequestExit));
    }

    #[test]
    fn production_mapping_right_mouse_to_secondary_pointer() {
        let mut app = app_with_default_input();

        {
            let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            mouse.press(MouseButton::Right);
        }
        app.update();

        let state = app.world().resource::<ActionState>();
        assert!(
            state.just_pressed(DesktopAction::SecondaryPointer),
            "Right mouse must map to SecondaryPointer via map_desktop_input"
        );
        assert!(state.pressed(DesktopAction::SecondaryPointer));
        assert!(!state.just_pressed(DesktopAction::PrimaryPointer));
        assert!(!state.just_pressed(DesktopAction::RequestExit));
    }

    #[test]
    fn production_mapping_unbound_inputs_produce_no_action() {
        let mut app = app_with_default_input();

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.press(KeyCode::Space);
            let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            mouse.press(MouseButton::Middle);
        }
        app.update();

        let state = app.world().resource::<ActionState>();
        assert!(!state.pressed(DesktopAction::RequestExit));
        assert!(!state.pressed(DesktopAction::PrimaryPointer));
        assert!(!state.pressed(DesktopAction::SecondaryPointer));
    }

    #[test]
    fn action_state_distinguishes_edges() {
        let mut state = ActionState::default();

        state.just_pressed.push(DesktopAction::RequestExit);
        state.pressed.push(DesktopAction::RequestExit);

        assert!(state.just_pressed(DesktopAction::RequestExit));
        assert!(state.pressed(DesktopAction::RequestExit));
        assert!(!state.just_released(DesktopAction::RequestExit));

        state.clear_edges();
        assert!(!state.just_pressed(DesktopAction::RequestExit));
        assert!(state.pressed(DesktopAction::RequestExit));
    }

    #[test]
    fn key_held_across_frames_then_released() {
        let mut app = app_with_default_input();

        // Frame 1: press
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.press(KeyCode::Escape);
        }
        app.update();
        {
            let state = app.world().resource::<ActionState>();
            assert!(state.just_pressed(DesktopAction::RequestExit));
            assert!(state.pressed(DesktopAction::RequestExit));
            assert!(!state.just_released(DesktopAction::RequestExit));
        }

        // Frame 2: still held — clear edges only (do not release)
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.clear();
            // Key remains in the pressed set after clear(); just_pressed is gone.
        }
        app.update();
        {
            let state = app.world().resource::<ActionState>();
            assert!(
                !state.just_pressed(DesktopAction::RequestExit),
                "just_pressed must be false while held on subsequent frames"
            );
            assert!(
                state.pressed(DesktopAction::RequestExit),
                "pressed must remain true while the key is held"
            );
            assert!(!state.just_released(DesktopAction::RequestExit));
        }

        // Frame 3: release
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.clear();
            keyboard.release(KeyCode::Escape);
        }
        app.update();
        {
            let state = app.world().resource::<ActionState>();
            assert!(!state.just_pressed(DesktopAction::RequestExit));
            assert!(!state.pressed(DesktopAction::RequestExit));
            assert!(state.just_released(DesktopAction::RequestExit));
        }

        // Frame 4: idle — all edges cleared
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.clear();
        }
        app.update();
        {
            let state = app.world().resource::<ActionState>();
            assert!(!state.just_pressed(DesktopAction::RequestExit));
            assert!(!state.pressed(DesktopAction::RequestExit));
            assert!(!state.just_released(DesktopAction::RequestExit));
        }
    }

    #[test]
    fn mouse_primary_held_and_released_via_production_mapping() {
        let mut app = app_with_default_input();

        {
            let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            mouse.press(MouseButton::Left);
        }
        app.update();
        assert!(
            app.world()
                .resource::<ActionState>()
                .just_pressed(DesktopAction::PrimaryPointer)
        );

        {
            let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            mouse.clear();
        }
        app.update();
        {
            let state = app.world().resource::<ActionState>();
            assert!(!state.just_pressed(DesktopAction::PrimaryPointer));
            assert!(state.pressed(DesktopAction::PrimaryPointer));
        }

        {
            let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            mouse.clear();
            mouse.release(MouseButton::Left);
        }
        app.update();
        {
            let state = app.world().resource::<ActionState>();
            assert!(!state.pressed(DesktopAction::PrimaryPointer));
            assert!(state.just_released(DesktopAction::PrimaryPointer));
        }
    }

    #[test]
    fn disabled_keyboard_flag_skips_key_mapping() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(DesktopInputPlugin {
                keyboard_enabled: false,
                mouse_enabled: true,
            });
        seed_raw_input(&mut app);

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.press(KeyCode::Escape);
        }
        app.update();

        let state = app.world().resource::<ActionState>();
        assert!(!state.pressed(DesktopAction::RequestExit));
        assert!(!state.just_pressed(DesktopAction::RequestExit));
    }
}
