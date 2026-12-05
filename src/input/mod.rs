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
//! Contact identity is keyed by Bevy touch **id only** (same convention as Bevy
//! `Touches`). Equal ids from different windows are **not** distinguished —
//! a known prototype limitation, not a claim of globally unique contacts.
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
///
/// Identity is by Bevy touch id only (not `(window, id)`).
#[derive(Resource, Debug, Clone, Default)]
pub struct TouchState {
    active: HashMap<u64, TouchContact>,
    just_started: Vec<TouchContact>,
    just_ended: Vec<TouchContact>,
    just_canceled: Vec<TouchContact>,
}

impl TouchState {
    /// Iterate currently active contacts (id, position, window).
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "intentional touch consumer API; exercised by unit tests"
        )
    )]
    pub fn contacts(&self) -> impl Iterator<Item = &TouchContact> {
        self.active.values()
    }

    /// Full contact record for an active id, if present.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "intentional touch consumer API; exercised by unit tests"
        )
    )]
    pub fn contact(&self, id: u64) -> Option<&TouchContact> {
        self.active.get(&id)
    }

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
///
/// Unusual sequences (deliberate semantics):
/// - Unknown Ended/Canceled/Moved: ignored (no spurious edges or active entries).
/// - Duplicate Started: updates position/window; emits another just_started;
///   still a single active entry for that id.
/// - Started then Ended in the same frame: both edges recorded; inactive at end.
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
                    existing.window = contact.window;
                }
            }
            TouchPhase::Ended => {
                if state.active.remove(&contact.id).is_some() {
                    state.just_ended.push(contact);
                }
            }
            TouchPhase::Canceled => {
                if state.active.remove(&contact.id).is_some() {
                    state.just_canceled.push(contact);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// MinimalPlugins does not run Bevy's InputPlugin lifecycle, so raw
    /// `ButtonInput` edge sets are not cleared automatically between frames.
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
        send_touch_on_window(app, id, phase, position, Entity::PLACEHOLDER);
    }

    fn send_touch_on_window(
        app: &mut App,
        id: u64,
        phase: TouchPhase,
        position: Vec2,
        window: Entity,
    ) {
        app.world_mut().write_message(TouchInput {
            phase,
            position,
            force: None,
            id,
            window,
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
        assert!(state.just_pressed(DesktopAction::PrimaryPointer));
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
        assert!(state.just_pressed(DesktopAction::SecondaryPointer));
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
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.clear();
        }
        app.update();
        {
            let state = app.world().resource::<ActionState>();
            assert!(!state.just_pressed(DesktopAction::RequestExit));
            assert!(state.pressed(DesktopAction::RequestExit));
            assert!(!state.just_released(DesktopAction::RequestExit));
        }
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
    fn disabled_keyboard_flag_skips_key_mapping() {
        let mut app = app_with_input(DesktopInputPlugin {
            keyboard_enabled: false,
            mouse_enabled: true,
            touch_enabled: true,
        });
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.press(KeyCode::Escape);
            let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            mouse.press(MouseButton::Left);
        }
        app.update();
        let state = app.world().resource::<ActionState>();
        assert!(!state.pressed(DesktopAction::RequestExit));
        assert!(!state.just_pressed(DesktopAction::RequestExit));
        assert!(
            state.just_pressed(DesktopAction::PrimaryPointer),
            "mouse mapping must still run when only keyboard is disabled"
        );
        assert!(state.pressed(DesktopAction::PrimaryPointer));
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
    fn touch_consumer_can_iterate_and_lookup_full_contacts() {
        let mut app = app_with_default_input();
        let window_a = Entity::from_bits(42);
        let window_b = Entity::from_bits(99);
        send_touch_on_window(
            &mut app,
            1,
            TouchPhase::Started,
            Vec2::new(10.0, 20.0),
            window_a,
        );
        send_touch_on_window(
            &mut app,
            2,
            TouchPhase::Started,
            Vec2::new(30.0, 40.0),
            window_b,
        );
        app.update();
        let state = app.world().resource::<TouchState>();
        let c1 = state.contact(1).expect("contact 1 must be active");
        assert_eq!(c1.id, 1);
        assert_eq!(c1.position, Vec2::new(10.0, 20.0));
        assert_eq!(c1.window, window_a);
        let c2 = state.contact(2).expect("contact 2 must be active");
        assert_eq!(c2.id, 2);
        assert_eq!(c2.position, Vec2::new(30.0, 40.0));
        assert_eq!(c2.window, window_b);
        let mut ids: Vec<u64> = state.contacts().map(|c| c.id).collect();
        ids.sort_unstable();
        assert_eq!(ids, vec![1, 2]);
        assert!(state.just_started(1));
        assert!(state.just_started(2));
    }

    #[test]
    fn touch_consumer_multi_touch_end_preserves_other_contact() {
        let mut app = app_with_default_input();
        send_touch(&mut app, 1, TouchPhase::Started, Vec2::new(1.0, 1.0));
        send_touch(&mut app, 2, TouchPhase::Started, Vec2::new(2.0, 2.0));
        app.update();
        send_touch(&mut app, 1, TouchPhase::Ended, Vec2::new(1.0, 1.0));
        app.update();
        let state = app.world().resource::<TouchState>();
        assert!(state.contact(1).is_none());
        assert!(state.just_ended(1));
        let remaining = state.contact(2).expect("contact 2 must remain");
        assert_eq!(remaining.id, 2);
        assert_eq!(remaining.position, Vec2::new(2.0, 2.0));
        assert_eq!(state.contacts().count(), 1);
    }

    #[test]
    fn touch_consumer_multi_touch_cancel_preserves_other_contact() {
        let mut app = app_with_default_input();
        send_touch(&mut app, 1, TouchPhase::Started, Vec2::new(1.0, 1.0));
        send_touch(&mut app, 2, TouchPhase::Started, Vec2::new(2.0, 2.0));
        app.update();
        send_touch(&mut app, 1, TouchPhase::Canceled, Vec2::new(1.0, 1.0));
        app.update();
        let state = app.world().resource::<TouchState>();
        assert!(!state.is_active(1));
        assert!(state.just_canceled(1));
        assert!(!state.just_ended(1));
        let remaining = state
            .contact(2)
            .expect("contact 2 must remain after cancel of 1");
        assert_eq!(remaining.id, 2);
        assert_eq!(remaining.position, Vec2::new(2.0, 2.0));
        assert_eq!(state.contacts().count(), 1);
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
        assert!(state.any_active());
    }

    #[test]
    fn touch_lifecycle_edges_clear_after_idle_frame() {
        let mut app = app_with_default_input();
        send_touch(&mut app, 1, TouchPhase::Started, Vec2::new(1.0, 1.0));
        app.update();
        assert!(app.world().resource::<TouchState>().just_started(1));
        assert!(app.world().resource::<TouchState>().is_active(1));
        send_touch(&mut app, 1, TouchPhase::Ended, Vec2::new(1.0, 1.0));
        app.update();
        assert!(app.world().resource::<TouchState>().just_ended(1));
        assert!(!app.world().resource::<TouchState>().is_active(1));
        send_touch(&mut app, 2, TouchPhase::Started, Vec2::new(2.0, 2.0));
        send_touch(&mut app, 2, TouchPhase::Canceled, Vec2::new(2.0, 2.0));
        app.update();
        assert!(app.world().resource::<TouchState>().just_canceled(2));
        assert!(!app.world().resource::<TouchState>().is_active(2));
        app.update();
        let state = app.world().resource::<TouchState>();
        assert!(!state.just_started(1));
        assert!(!state.just_ended(1));
        assert!(!state.just_canceled(2));
        assert!(!state.any_active());
    }

    #[test]
    fn touch_unknown_ended_canceled_moved_are_ignored() {
        let mut app = app_with_default_input();
        send_touch(&mut app, 99, TouchPhase::Ended, Vec2::ZERO);
        send_touch(&mut app, 98, TouchPhase::Canceled, Vec2::ZERO);
        send_touch(&mut app, 97, TouchPhase::Moved, Vec2::new(5.0, 5.0));
        app.update();
        let state = app.world().resource::<TouchState>();
        assert!(!state.just_ended(99));
        assert!(!state.just_canceled(98));
        assert!(!state.is_active(97));
        assert_eq!(state.active_count(), 0);
    }

    #[test]
    fn touch_duplicate_started_updates_single_active_entry() {
        let mut app = app_with_default_input();
        send_touch(&mut app, 1, TouchPhase::Started, Vec2::new(1.0, 1.0));
        app.update();
        send_touch(&mut app, 1, TouchPhase::Started, Vec2::new(9.0, 9.0));
        app.update();
        let state = app.world().resource::<TouchState>();
        assert_eq!(state.active_count(), 1);
        assert_eq!(state.position(1), Some(Vec2::new(9.0, 9.0)));
        assert!(state.just_started(1));
        assert!(state.is_active(1));
    }

    #[test]
    fn touch_started_and_ended_same_frame() {
        let mut app = app_with_default_input();
        send_touch(&mut app, 1, TouchPhase::Started, Vec2::new(3.0, 4.0));
        send_touch(&mut app, 1, TouchPhase::Ended, Vec2::new(3.0, 4.0));
        app.update();
        let state = app.world().resource::<TouchState>();
        assert!(state.just_started(1));
        assert!(state.just_ended(1));
        assert!(!state.is_active(1));
        assert_eq!(state.active_count(), 0);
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
