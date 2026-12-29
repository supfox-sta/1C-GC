//! Frame-based input. A button can have both edges within one frame.
use glam::Vec2;
use std::{collections::HashSet, hash::Hash};
use winit::{
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    keyboard::{KeyCode, PhysicalKey},
};

struct Buttons<T> {
    down: HashSet<T>,
    pressed: HashSet<T>,
    released: HashSet<T>,
}

impl<T> Default for Buttons<T> {
    fn default() -> Self {
        Self {
            down: HashSet::new(),
            pressed: HashSet::new(),
            released: HashSet::new(),
        }
    }
}

impl<T: Eq + Hash + Copy> Buttons<T> {
    fn update(&mut self, button: T, state: ElementState) {
        match state {
            ElementState::Pressed if self.down.insert(button) => {
                self.pressed.insert(button);
            }
            ElementState::Released if self.down.remove(&button) => {
                self.released.insert(button);
            }
            _ => {}
        }
    }

    fn end_frame(&mut self) {
        self.pressed.clear();
        self.released.clear();
    }
}

/// Input snapshot for one window, updated in OS event order.
#[derive(Default)]
pub struct Input {
    keys: Buttons<KeyCode>,
    mouse: Buttons<MouseButton>,
    position: Option<Vec2>,
    movement: Vec2,
    wheel_lines: Vec2,
    wheel_pixels: Vec2,
    unfocused: bool,
}

impl Input {
    /// Accumulate an event until the next call to [Self::end_frame].
    pub fn handle(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::Focused(focused) => {
                self.unfocused = !focused;
                if self.unfocused {
                    self.reset();
                }
            }
            _ if self.unfocused => {}
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if !event.repeat => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    self.keys.update(key, event.state);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => self.mouse.update(*button, *state),
            WindowEvent::CursorMoved { position, .. } => {
                let next = Vec2::new(position.x as f32, position.y as f32);
                if let Some(last) = self.position.replace(next) {
                    self.movement += next - last;
                }
            }
            WindowEvent::CursorLeft { .. } => self.position = None,
            WindowEvent::MouseWheel { delta, .. } => match delta {
                MouseScrollDelta::LineDelta(x, y) => self.wheel_lines += Vec2::new(*x, *y),
                MouseScrollDelta::PixelDelta(p) => {
                    self.wheel_pixels += Vec2::new(p.x as f32, p.y as f32);
                }
            },
            _ => {}
        }
    }

    /// Clear edges, scroll and movement while preserving held buttons and cursor position.
    pub fn end_frame(&mut self) {
        self.keys.end_frame();
        self.mouse.end_frame();
        self.movement = Vec2::ZERO;
        self.wheel_lines = Vec2::ZERO;
        self.wheel_pixels = Vec2::ZERO;
    }

    /// Discard pending and held inputs without synthesizing releases or changing focus.
    pub fn reset(&mut self) {
        self.end_frame();
        self.keys.down.clear();
        self.mouse.down.clear();
        self.position = None;
    }

    /// Whether this window accepts input.
    pub fn is_focused(&self) -> bool {
        !self.unfocused
    }

    /// Current physical key state, independent of the active keyboard layout.
    pub fn is_key_down(&self, key: KeyCode) -> bool {
        self.keys.down.contains(&key)
    }

    /// Whether the key transitioned to down during this frame.
    pub fn is_key_pressed(&self, key: KeyCode) -> bool {
        self.keys.pressed.contains(&key)
    }

    /// Whether the key transitioned to up during this frame.
    pub fn is_key_released(&self, key: KeyCode) -> bool {
        self.keys.released.contains(&key)
    }

    /// Last cursor position in physical client pixels, if inside and known.
    pub fn mouse_position(&self) -> Option<Vec2> {
        self.position
    }

    /// Cursor displacement accumulated during this frame, in physical pixels.
    pub fn mouse_delta(&self) -> Vec2 {
        self.movement
    }

    /// Accumulated scroll measured in lines.
    pub fn wheel_lines(&self) -> Vec2 {
        self.wheel_lines
    }

    /// Accumulated high-resolution scroll measured in physical pixels.
    pub fn wheel_pixels(&self) -> Vec2 {
        self.wheel_pixels
    }

    /// Current mouse button state.
    pub fn is_mouse_button_down(&self, button: MouseButton) -> bool {
        self.mouse.down.contains(&button)
    }

    /// Whether the mouse button was pressed this frame.
    pub fn is_mouse_button_pressed(&self, button: MouseButton) -> bool {
        self.mouse.pressed.contains(&button)
    }

    /// Whether the mouse button was released this frame.
    pub fn is_mouse_button_released(&self, button: MouseButton) -> bool {
        self.mouse.released.contains(&button)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::{
        dpi::PhysicalPosition,
        event::{DeviceId, ElementState::*, TouchPhase},
    };

    #[test]
    fn key_edges_survive_until_consumed() {
        let mut input = Input::default();
        let key = KeyCode::KeyW;
        input.keys.update(key, Pressed);
        assert!(input.is_key_pressed(key));
        input.end_frame();
        input.keys.update(key, Pressed);
        assert!(input.is_key_down(key));
        assert!(!input.is_key_pressed(key));
        input.keys.update(key, Released);
        assert!(input.is_key_released(key));
        assert!(!input.is_key_down(key));
        input.end_frame();
        assert!(!input.is_key_released(key));
    }

    #[test]
    fn quick_click_preserves_both_edges() {
        let mut input = Input::default();
        let button = MouseButton::Left;
        for state in [Pressed, Released] {
            input.handle(&WindowEvent::MouseInput {
                device_id: DeviceId::dummy(),
                state,
                button,
            });
        }
        assert!(input.is_mouse_button_pressed(button));
        assert!(input.is_mouse_button_released(button));
        assert!(!input.is_mouse_button_down(button));
        input.end_frame();
        assert!(!input.is_mouse_button_pressed(button));
        assert!(!input.is_mouse_button_released(button));
    }

    #[test]
    fn focus_loss_cancels_pending_actions() {
        let mut input = Input::default();
        input.keys.update(KeyCode::ShiftLeft, Pressed);
        let click = WindowEvent::MouseInput {
            device_id: DeviceId::dummy(),
            state: Pressed,
            button: MouseButton::Right,
        };
        input.handle(&click);
        input.handle(&WindowEvent::Focused(false));
        input.handle(&click);
        assert!(!input.is_focused());
        assert!(!input.is_key_pressed(KeyCode::ShiftLeft));
        assert!(!input.is_key_down(KeyCode::ShiftLeft));
        assert!(!input.is_mouse_button_down(MouseButton::Right));
        input.handle(&WindowEvent::Focused(true));
        input.handle(&click);
        assert!(input.is_mouse_button_pressed(MouseButton::Right));
    }

    #[test]
    fn motion_and_scroll_accumulate_and_reset() {
        let mut input = Input::default();
        let device_id = DeviceId::dummy();
        for x in [8., 2., 4.] {
            input.handle(&WindowEvent::CursorMoved {
                device_id,
                position: PhysicalPosition::new(x, 5.),
            });
            input.handle(&WindowEvent::MouseWheel {
                device_id,
                delta: MouseScrollDelta::LineDelta(0., 1.),
                phase: TouchPhase::Moved,
            });
        }
        assert_eq!(input.mouse_delta(), Vec2::new(-4., 0.));
        assert_eq!(input.wheel_lines(), Vec2::new(0., 3.));
        input.end_frame();
        assert_eq!(input.mouse_delta(), Vec2::ZERO);
        assert_eq!(input.wheel_lines(), Vec2::ZERO);
        assert_eq!(input.mouse_position(), Some(Vec2::new(4., 5.)));
        input.reset();
        assert_eq!(input.mouse_position(), None);
    }
}
