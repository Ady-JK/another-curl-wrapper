use gpui::{App, KeyBinding, actions};

actions!(
    text_field,
    [
        Backspace,
        Delete,
        Enter,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        WordLeft,
        WordRight,
        SelectWordLeft,
        SelectWordRight,
        Up,
        Down,
        SelectUp,
        SelectDown,
        Home,
        End,
        SelectHome,
        SelectEnd,
        SelectAll,
        Copy,
        Cut,
        Paste,
    ]
);

const CONTEXT: Option<&str> = Some("TextField");

/// Registers the editing keys for every text field.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, CONTEXT),
        KeyBinding::new("delete", Delete, CONTEXT),
        KeyBinding::new("enter", Enter, CONTEXT),
        KeyBinding::new("left", Left, CONTEXT),
        KeyBinding::new("right", Right, CONTEXT),
        KeyBinding::new("shift-left", SelectLeft, CONTEXT),
        KeyBinding::new("shift-right", SelectRight, CONTEXT),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "alt-left"
            } else {
                "ctrl-left"
            },
            WordLeft,
            CONTEXT,
        ),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "alt-right"
            } else {
                "ctrl-right"
            },
            WordRight,
            CONTEXT,
        ),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "alt-shift-left"
            } else {
                "ctrl-shift-left"
            },
            SelectWordLeft,
            CONTEXT,
        ),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "alt-shift-right"
            } else {
                "ctrl-shift-right"
            },
            SelectWordRight,
            CONTEXT,
        ),
        KeyBinding::new("up", Up, CONTEXT),
        KeyBinding::new("down", Down, CONTEXT),
        KeyBinding::new("shift-up", SelectUp, CONTEXT),
        KeyBinding::new("shift-down", SelectDown, CONTEXT),
        KeyBinding::new("home", Home, CONTEXT),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-left"
            } else {
                "home"
            },
            Home,
            CONTEXT,
        ),
        KeyBinding::new("end", End, CONTEXT),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-right"
            } else {
                "end"
            },
            End,
            CONTEXT,
        ),
        KeyBinding::new("shift-home", SelectHome, CONTEXT),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-shift-left"
            } else {
                "shift-home"
            },
            SelectHome,
            CONTEXT,
        ),
        KeyBinding::new("shift-end", SelectEnd, CONTEXT),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-shift-right"
            } else {
                "shift-end"
            },
            SelectEnd,
            CONTEXT,
        ),
        KeyBinding::new(&acw::platform::shortcut("cmd-a"), SelectAll, CONTEXT),
        KeyBinding::new(&acw::platform::shortcut("cmd-c"), Copy, CONTEXT),
        KeyBinding::new(&acw::platform::shortcut("cmd-x"), Cut, CONTEXT),
        KeyBinding::new(&acw::platform::shortcut("cmd-v"), Paste, CONTEXT),
    ]);
}
