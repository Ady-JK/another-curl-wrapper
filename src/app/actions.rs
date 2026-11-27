//! Keyboard actions for the whole window.

use gpui::{App, InteractiveElement, KeyBinding, actions};

use super::AcwApp;

actions!(
    acw,
    [
        SendRequest,
        CancelRequest,
        FocusUrl,
        FocusSearch,
        CopyCurl,
        ImportCurl,
        PreviousRun,
        NextRun,
        NewRequest,
        UndoOrganization,
        CloseTab,
        ReopenTab,
        OpenPalette,
        OpenSettings,
        FindInBody,
        VimDown,
        VimUp,
        VimHalfPageDown,
        VimHalfPageUp,
        VimTop,
        VimBottom,
        VimFind,
        VimNextMatch,
        VimPreviousMatch,
        VimNextTab,
        VimPreviousTab,
        VimInsert,
        Quit,
    ]
);

const CONTEXT: Option<&str> = Some("AcwApp");
/// The Vim keys apply only in normal mode and only when no text field has focus,
/// so typing a `j` into a field still types a `j`.
const VIM_NORMAL: Option<&str> = Some("VimNormal && !TextField");

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(&acw::platform::shortcut("cmd-enter"), SendRequest, CONTEXT),
        KeyBinding::new("escape", CancelRequest, CONTEXT),
        KeyBinding::new(&acw::platform::shortcut("cmd-l"), FocusUrl, CONTEXT),
        KeyBinding::new(&acw::platform::shortcut("cmd-f"), FocusSearch, CONTEXT),
        KeyBinding::new(&acw::platform::shortcut("cmd-shift-f"), FindInBody, CONTEXT),
        KeyBinding::new(&acw::platform::shortcut("cmd-shift-c"), CopyCurl, CONTEXT),
        KeyBinding::new(&acw::platform::shortcut("cmd-shift-i"), ImportCurl, CONTEXT),
        KeyBinding::new(&acw::platform::shortcut("cmd-["), PreviousRun, CONTEXT),
        KeyBinding::new(&acw::platform::shortcut("cmd-]"), NextRun, CONTEXT),
        KeyBinding::new(
            &acw::platform::shortcut("cmd-z"),
            UndoOrganization,
            Some("AcwApp && !TextField"),
        ),
        KeyBinding::new(&acw::platform::shortcut("cmd-t"), NewRequest, CONTEXT),
        KeyBinding::new(&acw::platform::shortcut("cmd-w"), CloseTab, CONTEXT),
        KeyBinding::new(&acw::platform::shortcut("cmd-shift-t"), ReopenTab, CONTEXT),
        KeyBinding::new(&acw::platform::shortcut("cmd-k"), OpenPalette, CONTEXT),
        KeyBinding::new(&acw::platform::shortcut("cmd-,"), OpenSettings, CONTEXT),
        KeyBinding::new(&acw::platform::shortcut("cmd-q"), Quit, None),
        KeyBinding::new("j", VimDown, VIM_NORMAL),
        KeyBinding::new("k", VimUp, VIM_NORMAL),
        KeyBinding::new("ctrl-d", VimHalfPageDown, VIM_NORMAL),
        KeyBinding::new("ctrl-u", VimHalfPageUp, VIM_NORMAL),
        KeyBinding::new("g g", VimTop, VIM_NORMAL),
        KeyBinding::new("shift-g", VimBottom, VIM_NORMAL),
        KeyBinding::new("/", VimFind, VIM_NORMAL),
        KeyBinding::new("n", VimNextMatch, VIM_NORMAL),
        KeyBinding::new("shift-n", VimPreviousMatch, VIM_NORMAL),
        KeyBinding::new("l", VimNextTab, VIM_NORMAL),
        KeyBinding::new("h", VimPreviousTab, VIM_NORMAL),
        KeyBinding::new("i", VimInsert, VIM_NORMAL),
    ]);
}

/// Connects every action to the window, so the keyboard and the mouse run the
/// same methods.
pub(super) fn register<E: InteractiveElement>(element: E, cx: &mut gpui::Context<AcwApp>) -> E {
    element
        .on_action(cx.listener(|this, _: &ReopenTab, _, cx| this.reopen_tab(cx)))
        .on_action(cx.listener(|this, _: &UndoOrganization, _, cx| this.undo_organization(cx)))
        .on_action(cx.listener(|this, _: &SendRequest, window, cx| {
            if this.overlay == Some(super::overlay::Overlay::CurlImport) {
                this.apply_curl_import(window, cx);
            } else if this.overlay == Some(super::overlay::Overlay::Environments) {
                this.save_environments(window, cx);
            } else if this.overlay == Some(super::overlay::Overlay::Collection) {
                this.apply_collection_import(window, cx);
            } else if this.overlay == Some(super::overlay::Overlay::Organization) {
                this.apply_organization_name(window, cx);
            } else if this.overlay.is_none() {
                this.send_active(cx);
            }
        }))
        .on_action(
            cx.listener(|this, _: &ImportCurl, window, cx| this.open_curl_import(window, cx)),
        )
        .on_action(cx.listener(|this, _: &CancelRequest, window, cx| this.escape(window, cx)))
        .on_action(cx.listener(|this, _: &FocusUrl, window, cx| this.focus_url(window, cx)))
        .on_action(cx.listener(|this, _: &FocusSearch, window, cx| this.focus_search(window, cx)))
        .on_action(cx.listener(|this, _: &CopyCurl, _, cx| this.copy_curl(cx)))
        .on_action(cx.listener(|this, _: &PreviousRun, _, cx| this.step_run(true, cx)))
        .on_action(cx.listener(|this, _: &NextRun, _, cx| this.step_run(false, cx)))
        .on_action(cx.listener(|this, _: &NewRequest, window, cx| this.new_request(window, cx)))
        .on_action(cx.listener(|this, _: &OpenPalette, window, cx| this.open_palette(window, cx)))
        .on_action(cx.listener(|this, _: &OpenSettings, window, cx| this.open_settings(window, cx)))
        .on_action(cx.listener(|this, _: &FindInBody, window, cx| this.open_find(window, cx)))
        .on_action(cx.listener(|this, _: &CloseTab, _, cx| this.close_active_tab(cx)))
        .on_action(cx.listener(|this, _: &VimDown, _, cx| this.move_cursor(1, cx)))
        .on_action(cx.listener(|this, _: &VimUp, _, cx| this.move_cursor(-1, cx)))
        .on_action(cx.listener(|this, _: &VimHalfPageDown, _, cx| this.move_half_page(true, cx)))
        .on_action(cx.listener(|this, _: &VimHalfPageUp, _, cx| this.move_half_page(false, cx)))
        .on_action(cx.listener(|this, _: &VimTop, _, cx| this.cursor_to(0, cx)))
        .on_action(cx.listener(|this, _: &VimBottom, _, cx| this.cursor_to_end(cx)))
        .on_action(cx.listener(|this, _: &VimFind, window, cx| this.open_find(window, cx)))
        .on_action(cx.listener(|this, _: &VimNextMatch, _, cx| this.step_find(true, cx)))
        .on_action(cx.listener(|this, _: &VimPreviousMatch, _, cx| this.step_find(false, cx)))
        .on_action(cx.listener(|this, _: &VimNextTab, _, cx| this.cycle_response_tab(true, cx)))
        .on_action(
            cx.listener(|this, _: &VimPreviousTab, _, cx| this.cycle_response_tab(false, cx)),
        )
        .on_action(cx.listener(|this, _: &VimInsert, window, cx| this.focus_url(window, cx)))
}
