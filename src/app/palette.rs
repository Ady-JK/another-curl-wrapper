//! The command palette: every action in the app, reachable by typing a few letters.

use acw::domain::{Method, Redirect, classify};
use acw::palette::rank;
use gpui::{App, Context, Window};

use super::AcwApp;
use super::request::{RequestTab, ResponseTab};

#[derive(Clone)]
pub(super) enum PaletteAction {
    Send,
    Cancel,
    NewRequest,
    Organize(super::organization::OrganizationMode),
    Duplicate,
    UndoOrganization,
    ImportCurl,
    ImportCollection,
    ExportCollection,
    Environments,
    CloseTab,
    ReopenTab,
    FormatJson,
    UndoFormat,
    Appearance,
    ResetLayout,
    CopyCurl,
    CopyBody,
    SaveOriginalBody,
    PrettyBody,
    RawBody,
    FocusUrl,
    FocusSearch,
    PreviousRun,
    NextRun,
    ToggleCompare,
    FollowRedirect,
    ToggleFollowRedirects,
    ToggleVerifyTls,
    RequestTab(RequestTab),
    ResponseTab(ResponseTab),
    SetMethod(Method),
    GoToRequest(u64),
    OpenCapture,
    OpenSettings,
    #[cfg(feature = "dev-lab")]
    RunTestLab,
    FindInBody,
    ToggleVim,
}

#[derive(Clone)]
pub(super) struct Command {
    pub title: String,
    /// A keyboard shortcut to show beside the title.
    pub hint: Option<&'static str>,
    /// A small label, for example `request` on the "Go to request" entries.
    pub tag: Option<&'static str>,
    pub action: PaletteAction,
}

fn command(title: impl Into<String>, hint: Option<&'static str>, action: PaletteAction) -> Command {
    Command {
        title: title.into(),
        hint,
        tag: None,
        action,
    }
}

impl AcwApp {
    fn all_commands(&self, cx: &App) -> Vec<Command> {
        let mut commands = vec![
            command("Send request", Some("⌘↵"), PaletteAction::Send),
            command("Cancel request", Some("Esc"), PaletteAction::Cancel),
            command(
                "Rename request",
                None,
                PaletteAction::Organize(super::organization::OrganizationMode::Rename(
                    super::organization::Target::Request(self.active),
                )),
            ),
            command(
                "Move request",
                None,
                PaletteAction::Organize(super::organization::OrganizationMode::Move(
                    super::organization::Target::Request(self.active),
                )),
            ),
            command("Duplicate request", None, PaletteAction::Duplicate),
            command(
                "New folder",
                None,
                PaletteAction::Organize(super::organization::OrganizationMode::NewFolder(None)),
            ),
            command(
                "Manage requests and collections",
                None,
                PaletteAction::Organize(super::organization::OrganizationMode::Menu(
                    super::organization::Target::Root,
                )),
            ),
            command(
                "Undo organization change",
                Some("⌘Z"),
                PaletteAction::UndoOrganization,
            ),
            command("New request", Some("⌘T"), PaletteAction::NewRequest),
            command(
                "Import local collection",
                None,
                PaletteAction::ImportCollection,
            ),
            command(
                "Export all requests as local collection",
                None,
                PaletteAction::ExportCollection,
            ),
            command("Import cURL", Some("⌘⇧I"), PaletteAction::ImportCurl),
            command("Manage environments", None, PaletteAction::Environments),
            command("Close tab", Some("⌘W"), PaletteAction::CloseTab),
            command(
                "Reopen closed request tab",
                Some("⌘⇧T"),
                PaletteAction::ReopenTab,
            ),
            command("Format request JSON", None, PaletteAction::FormatJson),
            command("Undo JSON formatting", None, PaletteAction::UndoFormat),
            command("Appearance and fonts", None, PaletteAction::Appearance),
            command("Reset workspace layout", None, PaletteAction::ResetLayout),
            command("Copy as cURL", Some("⌘⇧C"), PaletteAction::CopyCurl),
            command("Copy response body", None, PaletteAction::CopyBody),
            command(
                "Save original response body",
                None,
                PaletteAction::SaveOriginalBody,
            ),
            command("Show original response bytes", None, PaletteAction::RawBody),
            command(
                "Show formatted response body",
                None,
                PaletteAction::PrettyBody,
            ),
            command("Focus URL", Some("⌘L"), PaletteAction::FocusUrl),
            command("Search requests", Some("⌘F"), PaletteAction::FocusSearch),
            command("Previous run", Some("⌘["), PaletteAction::PreviousRun),
            command("Next run", Some("⌘]"), PaletteAction::NextRun),
            command(
                "Toggle comparison with the previous run",
                None,
                PaletteAction::ToggleCompare,
            ),
            command(
                "Toggle following redirects automatically",
                None,
                PaletteAction::ToggleFollowRedirects,
            ),
            command(
                "Toggle TLS certificate verification",
                None,
                PaletteAction::ToggleVerifyTls,
            ),
            command("Open Capture", None, PaletteAction::OpenCapture),
            command("App settings", Some("⌘,"), PaletteAction::OpenSettings),
            #[cfg(feature = "dev-lab")]
            command("Run Test lab checks", None, PaletteAction::RunTestLab),
            command(
                "Find in response body",
                Some("⌘⇧F"),
                PaletteAction::FindInBody,
            ),
            command("Toggle Vim navigation", None, PaletteAction::ToggleVim),
        ];

        // Only offered when the shown response really is a redirect that can be followed.
        let can_follow = self
            .active_draft()
            .shown_run
            .and_then(|number| self.history.get(number))
            .is_some_and(|entry| matches!(classify(&entry.run), Redirect::Follow(_)));
        if can_follow {
            commands.push(command(
                "Follow redirect",
                None,
                PaletteAction::FollowRedirect,
            ));
        }

        for tab in RequestTab::ALL {
            commands.push(command(
                format!("Show request tab: {}", tab.label()),
                None,
                PaletteAction::RequestTab(tab),
            ));
        }
        for tab in super::request::ResponseTab::ALL {
            commands.push(command(
                format!("Show response tab: {}", tab.label()),
                None,
                PaletteAction::ResponseTab(tab),
            ));
        }
        for method in Method::ALL {
            commands.push(command(
                format!("Set method: {method}"),
                None,
                PaletteAction::SetMethod(method),
            ));
        }
        for folder in &self.folders {
            commands.push(command(
                format!(
                    "Manage folder: {}",
                    acw::domain::organization::folder_path(&self.folders, Some(&folder.id))
                ),
                None,
                PaletteAction::Organize(super::organization::OrganizationMode::Menu(
                    super::organization::Target::Folder(folder.id.clone()),
                )),
            ));
        }
        for draft in &self.requests {
            let host = acw::domain::parse_request_url(draft.url.read(cx).text())
                .map(|url| format!("  ·  {}", super::views::host_label(&url)))
                .unwrap_or_default();
            let mut entry = command(
                format!("Go to request: {} {}{host}", draft.method, draft.label(cx)),
                None,
                PaletteAction::GoToRequest(draft.id),
            );
            entry.tag = Some("request");
            commands.push(entry);
        }
        commands
    }

    /// The commands matching what is typed, best first.
    pub(super) fn visible_commands(&self, cx: &App) -> Vec<Command> {
        let query = self.palette_query.read(cx).text().to_owned();
        let all = self.all_commands(cx);
        rank(&query, all.iter().map(|command| command.title.as_str()))
            .into_iter()
            .map(|index| all[index].clone())
            .collect()
    }

    pub(super) fn move_palette_selection(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.visible_commands(cx).len();
        if count == 0 {
            return;
        }
        self.palette_selected = if forward {
            (self.palette_selected + 1) % count
        } else {
            (self.palette_selected + count - 1) % count
        };
        cx.notify();
    }

    /// Runs the highlighted command. Field events carry no window, so this hops
    /// through the window handle to get one.
    pub(super) fn run_selected_command(&mut self, cx: &mut Context<Self>) {
        let commands = self.visible_commands(cx);
        let Some(command) = commands.get(self.palette_selected) else {
            return;
        };
        let action = command.action.clone();
        self.with_window(cx, move |this, window, cx| {
            this.run_command(action, window, cx)
        });
    }

    pub(super) fn run_command(
        &mut self,
        action: PaletteAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_overlay(window, cx);
        let active = self.active;

        // Everything except Capture and Settings acts on a request.
        if !matches!(
            action,
            PaletteAction::OpenCapture | PaletteAction::OpenSettings | PaletteAction::CloseTab
        ) {
            self.view = super::MainView::Requests;
        }

        match action {
            PaletteAction::Organize(mode) => self.organize(mode, window, cx),
            PaletteAction::Duplicate => self.duplicate_request(active, window, cx),
            PaletteAction::UndoOrganization => self.undo_organization(cx),
            PaletteAction::Send => self.send_active(cx),
            PaletteAction::Cancel => self.cancel_active(cx),
            PaletteAction::NewRequest => self.new_request(window, cx),
            PaletteAction::ImportCollection => self.import_collection(window, cx),
            PaletteAction::ExportCollection => self.export_collection(None, window, cx),
            PaletteAction::ImportCurl => self.open_curl_import(window, cx),
            PaletteAction::Environments => self.open_environments(window, cx),
            PaletteAction::ReopenTab => self.reopen_tab(cx),
            PaletteAction::FormatJson => self.format_request_body(cx),
            PaletteAction::UndoFormat => self.undo_body_format(cx),
            PaletteAction::Appearance => {
                self.open_settings(window, cx);
                self.settings_section = super::app_settings::SettingsSection::Appearance;
            }
            PaletteAction::ResetLayout => self.reset_layout(cx),
            PaletteAction::CloseTab => self.close_active_tab(cx),
            PaletteAction::CopyCurl => self.copy_curl(cx),
            PaletteAction::CopyBody => self.copy_body(cx),
            PaletteAction::SaveOriginalBody => self.save_original_body(cx),
            PaletteAction::RawBody => self.set_body_view(super::request::BodyViewMode::Raw, cx),
            PaletteAction::PrettyBody => {
                self.set_body_view(super::request::BodyViewMode::Pretty, cx)
            }
            PaletteAction::FocusUrl => self.focus_url(window, cx),
            PaletteAction::FocusSearch => self.focus_search(window, cx),
            PaletteAction::PreviousRun => self.step_run(true, cx),
            PaletteAction::NextRun => self.step_run(false, cx),
            PaletteAction::ToggleCompare => self.toggle_comparison(cx),
            PaletteAction::FollowRedirect => self.follow_redirect(cx),
            PaletteAction::ToggleFollowRedirects => self.toggle_follow_redirects(active, cx),
            PaletteAction::ToggleVerifyTls => self.toggle_verify_tls(active, cx),
            PaletteAction::RequestTab(tab) => self.set_request_tab(active, tab, cx),
            PaletteAction::ResponseTab(tab) => self.set_response_tab(active, tab, cx),
            PaletteAction::SetMethod(method) => self.set_method(active, method, cx),
            PaletteAction::GoToRequest(id) => self.open_request(id, cx),
            PaletteAction::OpenCapture => self.open_capture(cx),
            PaletteAction::OpenSettings => self.open_settings(window, cx),
            #[cfg(feature = "dev-lab")]
            PaletteAction::RunTestLab => self.run_lab(cx),
            PaletteAction::FindInBody => self.open_find(window, cx),
            PaletteAction::ToggleVim => self.toggle_vim(cx),
        }
    }
}
