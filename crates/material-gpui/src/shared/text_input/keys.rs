//! Platform-specific text editing actions and shortcuts

use gpui::{App, KeyBinding, actions};

actions!(
    material_text,
    [
        Backspace,
        Delete,
        DeleteWordLeft,
        DeleteWordRight,
        Left,
        Right,
        Up,
        Down,
        WordLeft,
        WordRight,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        SelectWordLeft,
        SelectWordRight,
        SelectAll,
        Home,
        End,
        SelectHome,
        SelectEnd,
        Enter,
        Paste,
        Cut,
        Copy,
        Undo,
        Redo,
    ]
);

pub(super) const CONTEXT: &str = "MaterialTextInput";

/// Key bindings for every text input, scoped to the input's key context
pub fn bind_keys(cx: &mut App) {
    let c = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, c),
        KeyBinding::new("shift-backspace", Backspace, c),
        KeyBinding::new("delete", Delete, c),
        KeyBinding::new("left", Left, c),
        KeyBinding::new("right", Right, c),
        KeyBinding::new("up", Up, c),
        KeyBinding::new("down", Down, c),
        KeyBinding::new("shift-left", SelectLeft, c),
        KeyBinding::new("shift-right", SelectRight, c),
        KeyBinding::new("shift-up", SelectUp, c),
        KeyBinding::new("shift-down", SelectDown, c),
        KeyBinding::new("home", Home, c),
        KeyBinding::new("end", End, c),
        KeyBinding::new("shift-home", SelectHome, c),
        KeyBinding::new("shift-end", SelectEnd, c),
        KeyBinding::new("enter", Enter, c),
    ]);
    // `KeyBinding::new` parses without an OS, so the `secondary-` modifier is rejected there;
    // spell out cmd on macOS and ctrl elsewhere
    #[cfg(target_os = "macos")]
    let edit = ["cmd-a", "cmd-c", "cmd-x", "cmd-v", "cmd-z", "cmd-shift-z"];
    #[cfg(not(target_os = "macos"))]
    let edit = ["ctrl-a", "ctrl-c", "ctrl-x", "ctrl-v", "ctrl-z", "ctrl-shift-z"];
    cx.bind_keys([
        KeyBinding::new(edit[0], SelectAll, c),
        KeyBinding::new(edit[1], Copy, c),
        KeyBinding::new(edit[2], Cut, c),
        KeyBinding::new(edit[3], Paste, c),
        KeyBinding::new(edit[4], Undo, c),
        KeyBinding::new(edit[5], Redo, c),
    ]);
    #[cfg(not(target_os = "macos"))]
    cx.bind_keys([KeyBinding::new("ctrl-y", Redo, c)]);
    // Word movement uses alt on macOS and ctrl elsewhere
    #[cfg(target_os = "macos")]
    let word = ["alt-left", "alt-right", "alt-shift-left", "alt-shift-right", "alt-backspace", "alt-delete"];
    #[cfg(not(target_os = "macos"))]
    let word = ["ctrl-left", "ctrl-right", "ctrl-shift-left", "ctrl-shift-right", "ctrl-backspace", "ctrl-delete"];
    cx.bind_keys([
        KeyBinding::new(word[0], WordLeft, c),
        KeyBinding::new(word[1], WordRight, c),
        KeyBinding::new(word[2], SelectWordLeft, c),
        KeyBinding::new(word[3], SelectWordRight, c),
        KeyBinding::new(word[4], DeleteWordLeft, c),
        KeyBinding::new(word[5], DeleteWordRight, c),
    ]);
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("cmd-left", Home, c),
            KeyBinding::new("cmd-right", End, c),
            KeyBinding::new("cmd-shift-left", SelectHome, c),
            KeyBinding::new("cmd-shift-right", SelectEnd, c),
        ]);
    }
}
