//! Input path: desktop keyboard/mouse and mobile touch prototype.
//!
//! ## Desktop (M01-A–C)
//!
//! Maps Bevy raw input (`ButtonInput<KeyCode>`, `ButtonInput<MouseButton>`) to
//! logical [`DesktopAction`] values tracked in [`ActionState`].
//!
//! `DesktopAction::RequestExit` is mapped from Escape but has **no runtime
//! consumer** in M01 (nothing calls `AppExit`).
//!
//! ## Touch (M01-D)
//!
//! Project-owned [`TouchState`] tracks contacts by finger id using Bevy
//! [`TouchInput`] messages (`Started` / `Moved` / `Ended` / `Canceled`).
//!
//! Multi-touch behaviour: each contact is independent. Ending or canceling one
//! finger does **not** clear other active contacts. A canceled contact is
//! removed from the pressed set so it cannot stick.
//!
//! Touch is intentionally **not** folded into [`ActionState`]: combining
//! multi-touch with single-shot mouse edges would produce ambiguous
//! just_released semantics when one of several fingers lifts.
//!
//! This is a headless-testable prototype. It is **not** a verified Android/iOS
//! device build.

use std::collections::HashMap;

use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::prelude::*;

/// Logical actions produced by the desktop input layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DesktopAction {
    /// Request that the application exit (mapped from Escape by default).
    /// Mapped only; no system consumes this action in M01.
    RequestExit,
    /// Primary pointer action (left mouse button).
    PrimaryPointer,
    /// Secondary pointer action (right mouse button).
    SecondaryPointer,
}

/// Current state of each logical desktop action for a single frame.
#[derive(Resource, Debug, Clone, Default)]
pub struct ActionState {
    just_pressed: Vec<DesktopAction>,
    pressed: Vec<DesktopAction>,
    just_released: Vec<DesktopAction>,
}

impl ActionState {
    /// True if the action was pressed on this frame only.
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

/// One active or edge-reported touch contact.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchContact {
    pub id: u64,
    pub position: Vec2,
    pub window: Entity,
}

/// Project-owned multi-touch state derived from [`TouchInput`] messages.
///
/// - `active`: contacts currently down (held across frames, including moved).
/// - `just_started` / `just_ended` / `just_canceled`: per-frame edges.
///
/// Releasing one contact does not clear other active contacts.
#[derive(Resource, Debug, Clone, Default)]
pub struct TouchState {
    active: HashMap<u64, TouchContact>,
    just_started: Vec<TouchContact>,
    just_ended: Vec<TouchContact>,
    just_canceled: Vec<TouchContact>,
}

impl TouchState {
    /// Number of currently active contacts.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "intentional touch consumer API; exercised by unit tests"
        )
    )]
    pub fn active_count(&self) -> usize {
        self.active.len()
    }

    /// Whether a contact id is currently down.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "intentional touch consumer API; exercised by unit tests"
        )
    )]
    pub fn is_active(&self, id: u64) -> bool {
        self.active.contains_key(&id)
    }

    /// Latest position for an active contact, if any.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "intentional touch consumer API; exercised by unit tests"
        )
    )]
    pub fn position(&self, id: u64) -> Option<Vec2> {
        self.active.get(&id).map(|c| c.position)
    }

    /// Whether this contact id started on the current frame.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "intentional touch consumer API; exercised by unit tests"
        )
    )]
    pub fn just_started(&self, id: u64) -> bool {
        self.just_started.iter().any(|c| c.id == id)
    }

    /// Whether this contact id ended on the current frame.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "intentional touch consumer API; exercised by unit tests"
        )
    )]
    pub fn just_ended(&self, id: u64) -> bool {
        self.just_ended.iter().any(|c| c.id == id)
    }

    /// Whether this contact id was canceled on the current frame.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "intentional touch consumer API; exercised by unit tests"
        )
    )]
    pub fn just_canceled(&self, id: u64) -> bool {
        self.just_canceled.iter().any(|c| c.id == id)
    }

    /// True if any contact is currently active.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "intentional touch consumer API; exercised by unit tests"
        )
    )]
    pub fn any_active(&self) -> bool {
        !self.active.is_empty()
    }

    fn clear_edges(&mut self) {
        self.just_started.clear();
        self.just_ended.clear();
        self.just_canceled.clear();
    }
}

/// Plugin that registers desktop and optional touch mapping systems.
///
/// Flags are captured at construction. Runtime mutation of `DesktopConfig`
/// does **not** reconfigure them.
#[derive(Debug, Clone)]
pub struct DesktopInputPlugin {
    pub keyboard_enabled: bool,
    pub mouse_enabled: bool,
    pub touch_enabled: bool,
}

impl Default for DesktopInputPlugin {
    fn default() -> Self {
        Self {
            keyboard_enabled: true,
            mouse_enabled: true,
            touch_enabled: true,
        }
    }
}

impl Plugin for DesktopInputPlugin {
    fn build(&self, app: &mut App) {
        // Ensure TouchInput messages exist under MinimalPlugins (DefaultPlugins
        // already registers them via the input stack).
        if !app.world().contains_resource::<Messages<TouchInput>>() {
            app.add_message::<TouchInput>();
        }

        app.init_resource::<ActionState>()
            .init_resource::<DesktopInputMap>()
            .init_resource::<TouchState>()
            .insert_resource(InputPluginFlags {
                keyboard_enabled: self.keyboard_enabled,
                mouse_enabled: self.mouse_enabled,
                touch_enabled: self.touch_enabled,
            })
            .add_systems(Update, (map_desktop_input, map_touch_input));
    }
}

#[derive(Resource, Debug, Clone, Copy)]
struct InputPluginFlags {
    keyboard_enabled: bool,
    mouse_enabled: bool,
    touch_enabled: bool,
}

fn map_desktop_input(
    keyboard: Option<Res<ButtonInput<KeyCode>>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    map: Res<DesktopInputMap>,
    flags: Res<InputPluginFlags>,
    mut state: ResMut<ActionState>,
) {
    state.clear_edges();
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

/// Map Bevy [`TouchInput`] messages into [`TouchState`].
fn map_touch_input(
    mut events: MessageReader<TouchInput>,
    flags: Res<InputPluginFlags>,
    mut state: ResMut<TouchState>,
) {
    state.clear_edges();

    if !flags.touch_enabled {
        state.active.clear();
        for _ in events.read() {}
        return;
    }

    for event in events.read() {
        let contact = TouchContact {
            id: event.id,
            position: event.position,
            window: event.window,
        };
        match event.phase {
            TouchPhase::Started => {
                state.active.insert(contact.id, contact);
                state.just_started.push(contact);
            }
            TouchPhase::Moved => {
                if let Some(existing) = state.active.get_mut(&contact.id) {
                    existing.position = contact.position;
                }
            }
            TouchPhase::Ended => {
                state.active.remove(&contact.id);
                state.just_ended.push(contact);
            }
            TouchPhase::Canceled => {
                state.active.remove(&contact.id);
                state.just_canceled.push(contact);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed_raw_input(app: &mut App) {
        app.init_resource::<ButtonInput<KeyCode>>();
        app.init_resource::<ButtonInput<MouseButton>>();
    }

    fn app_with_input(plugin: DesktopInputPlugin) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_plugins(plugin);
        seed_raw_input(&mut app);
        app
    }

    fn app_with_default_input() -> App {
        app_with_input(DesktopInputPlugin::default())
    }

    fn send_touch(app: &mut App, id: u64, phase: TouchPhase, position: Vec2) {
        app.world_mut().write_message(TouchInput {
            phase,
            position,
            force: None,
            id,
            window: Entity::PLACEHOLDER,
        });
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
        assert!(state.just_pressed(DesktopAction::RequestExit));
        assert!(state.pressed(DesktopAction::RequestExit));
        assert!(!state.just_pressed(DesktopAction::PrimaryPointer));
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
        assert!(state.just_pressed(DesktopAction::PrimaryPointer));
        assert!(!state.just_pressed(DesktopAction::SecondaryPointer));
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
        assert!(state.just_pressed(DesktopAction::SecondaryPointer));
        assert!(!state.just_pressed(DesktopAction::PrimaryPointer));
    }

    #[test]
    fn production_mapping_records_just_released_on_key_release() {
        let mut app = app_with_default_input();

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.press(KeyCode::Escape);
        }
        app.update();

        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.clear();
            keyboard.release(KeyCode::Escape);
        }
        app.update();

        let state = app.world().resource::<ActionState>();
        assert!(state.just_released(DesktopAction::RequestExit));
        assert!(!state.pressed(DesktopAction::RequestExit));
        assert!(!state.just_pressed(DesktopAction::RequestExit));
    }

    #[test]
    fn touch_start_records_just_started_and_active() {
        let mut app = app_with_default_input();
        send_touch(&mut app, 1, TouchPhase::Started, Vec2::new(10.0, 20.0));
        app.update();

        let state = app.world().resource::<TouchState>();
        assert!(state.just_started(1));
        assert!(state.is_active(1));
        assert_eq!(state.position(1), Some(Vec2::new(10.0, 20.0)));
        assert_eq!(state.active_count(), 1);
    }

    #[test]
    fn touch_move_updates_position_while_held() {
        let mut app = app_with_default_input();
        send_touch(&mut app, 1, TouchPhase::Started, Vec2::new(10.0, 20.0));
        app.update();

        send_touch(&mut app, 1, TouchPhase::Moved, Vec2::new(30.0, 40.0));
        app.update();

        let state = app.world().resource::<TouchState>();
        assert!(state.is_active(1));
        assert!(!state.just_started(1));
        assert_eq!(state.position(1), Some(Vec2::new(30.0, 40.0)));
    }

    #[test]
    fn touch_end_clears_active_and_records_just_ended() {
        let mut app = app_with_default_input();
        send_touch(&mut app, 1, TouchPhase::Started, Vec2::ZERO);
        app.update();
        send_touch(&mut app, 1, TouchPhase::Ended, Vec2::ZERO);
        app.update();

        let state = app.world().resource::<TouchState>();
        assert!(!state.is_active(1));
        assert!(state.just_ended(1));
        assert!(!state.just_canceled(1));
        assert_eq!(state.active_count(), 0);
    }

    #[test]
    fn touch_canceled_clears_active_without_stuck_press() {
        let mut app = app_with_default_input();
        send_touch(&mut app, 1, TouchPhase::Started, Vec2::ZERO);
        app.update();
        send_touch(&mut app, 1, TouchPhase::Canceled, Vec2::ZERO);
        app.update();

        let state = app.world().resource::<TouchState>();
        assert!(!state.is_active(1));
        assert!(state.just_canceled(1));
        assert!(!state.just_ended(1));
        assert_eq!(state.active_count(), 0);
    }

    #[test]
    fn multi_touch_one_end_leaves_other_active() {
        let mut app = app_with_default_input();
        send_touch(&mut app, 1, TouchPhase::Started, Vec2::new(1.0, 1.0));
        send_touch(&mut app, 2, TouchPhase::Started, Vec2::new(2.0, 2.0));
        app.update();
        assert_eq!(app.world().resource::<TouchState>().active_count(), 2);

        send_touch(&mut app, 1, TouchPhase::Ended, Vec2::new(1.0, 1.0));
        app.update();

        let state = app.world().resource::<TouchState>();
        assert!(!state.is_active(1));
        assert!(state.just_ended(1));
        assert!(state.is_active(2));
        assert_eq!(state.active_count(), 1);
        assert!(
            state.any_active(),
            "ending one finger must not imply all touch input ended"
        );
    }

    #[test]
    fn touch_disabled_ignores_events() {
        let mut app = app_with_input(DesktopInputPlugin {
            keyboard_enabled: true,
            mouse_enabled: true,
            touch_enabled: false,
        });
        send_touch(&mut app, 1, TouchPhase::Started, Vec2::ZERO);
        app.update();

        let state = app.world().resource::<TouchState>();
        assert!(!state.is_active(1));
        assert!(!state.just_started(1));
        assert_eq!(state.active_count(), 0);
    }

    #[test]
    fn desktop_mappings_unaffected_when_touch_present() {
        let mut app = app_with_default_input();
        send_touch(&mut app, 1, TouchPhase::Started, Vec2::ZERO);
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.press(KeyCode::Escape);
        }
        app.update();

        assert!(
            app.world()
                .resource::<ActionState>()
                .just_pressed(DesktopAction::RequestExit)
        );
        assert!(app.world().resource::<TouchState>().is_active(1));
    }
}
