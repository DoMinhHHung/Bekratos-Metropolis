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

use bevy::prelude::*;

/// Logical actions produced by the desktop input layer.
///
/// Keep this enum free of gameplay semantics until those controls are approved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesktopAction {
    /// Request that the application exit (mapped from Escape by default).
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

/// Pure mapping helpers used by unit tests.
///
/// Restricted to test builds: there is no production caller yet. Future systems
/// that need pure key/button → action translation can promote this module.
#[cfg(test)]
mod mapping {
    use super::*;

    /// Return the logical action for a key according to the supplied map, if any.
    pub fn action_for_key(map: &DesktopInputMap, key: KeyCode) -> Option<DesktopAction> {
        if key == map.exit {
            Some(DesktopAction::RequestExit)
        } else {
            None
        }
    }

    /// Return the logical action for a mouse button according to the supplied map.
    pub fn action_for_mouse(map: &DesktopInputMap, button: MouseButton) -> Option<DesktopAction> {
        if button == map.primary_pointer {
            Some(DesktopAction::PrimaryPointer)
        } else if button == map.secondary_pointer {
            Some(DesktopAction::SecondaryPointer)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::mapping::{action_for_key, action_for_mouse};
    use super::*;

    /// MinimalPlugins does not run Bevy's InputPlugin lifecycle, so raw
    /// `ButtonInput` edge sets are not cleared automatically between frames.
    /// Tests that simulate multi-frame press/release must call `clear()` on
    /// the resource (or clear edges explicitly) before the next simulated
    /// frame, matching what the real input systems would do.
    fn seed_raw_input(app: &mut App) {
        app.init_resource::<ButtonInput<KeyCode>>();
        app.init_resource::<ButtonInput<MouseButton>>();
    }

    #[test]
    fn default_map_binds_escape_to_exit() {
        let map = DesktopInputMap::default();
        assert_eq!(
            action_for_key(&map, KeyCode::Escape),
            Some(DesktopAction::RequestExit)
        );
        assert_eq!(action_for_key(&map, KeyCode::Space), None);
    }

    #[test]
    fn default_map_binds_mouse_buttons() {
        let map = DesktopInputMap::default();
        assert_eq!(
            action_for_mouse(&map, MouseButton::Left),
            Some(DesktopAction::PrimaryPointer)
        );
        assert_eq!(
            action_for_mouse(&map, MouseButton::Right),
            Some(DesktopAction::SecondaryPointer)
        );
        assert_eq!(action_for_mouse(&map, MouseButton::Middle), None);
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
        // clear_edges only clears the edge vectors; pressed is managed by the
        // mapping system. Here we only verify the edge clear behaviour.
        assert!(!state.just_pressed(DesktopAction::RequestExit));
        assert!(state.pressed(DesktopAction::RequestExit));
    }

    #[test]
    fn mapping_system_records_just_pressed_and_held() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(DesktopInputPlugin::default());
        seed_raw_input(&mut app);

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.press(KeyCode::Escape);
        }

        app.update();

        let state = app.world().resource::<ActionState>();
        assert!(state.just_pressed(DesktopAction::RequestExit));
        assert!(state.pressed(DesktopAction::RequestExit));
        assert!(!state.just_released(DesktopAction::RequestExit));
    }

    #[test]
    fn mapping_system_records_just_released() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(DesktopInputPlugin::default());
        seed_raw_input(&mut app);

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
        }

        // Between frames: clear raw edge state the way InputPlugin would,
        // then release. Without this, just_pressed would still be true and
        // pollute the release-frame mapping.
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.clear();
            keyboard.release(KeyCode::Escape);
        }
        app.update();

        let state = app.world().resource::<ActionState>();
        assert!(
            !state.just_pressed(DesktopAction::RequestExit),
            "just_pressed must not survive into the release frame"
        );
        assert!(!state.pressed(DesktopAction::RequestExit));
        assert!(state.just_released(DesktopAction::RequestExit));

        // Frame 3: edges must not stick after another clear + update.
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.clear();
        }
        app.update();

        let state = app.world().resource::<ActionState>();
        assert!(!state.just_pressed(DesktopAction::RequestExit));
        assert!(!state.pressed(DesktopAction::RequestExit));
        assert!(
            !state.just_released(DesktopAction::RequestExit),
            "just_released must not survive into a subsequent idle frame"
        );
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
