//! The application window: state, wiring, and the root view.
//!
//! `AcwApp` owns what the user sees (requests, history, selections). Network work
//! goes through `acw::backend`; everything pure lives in the `acw` library.

use crate::ui::theme::rgb;
mod actions;
mod app_settings;
mod appearance;
mod body_assist;
mod body_editor;
mod body_files;
mod body_format;
mod body_navigation;
mod body_rows;
mod capture;
mod capture_preview;
mod collections;
mod curl_import;
mod curl_preview;
#[cfg(debug_assertions)]
mod debug_chrome;
#[cfg(debug_assertions)]
mod debug_collections;
#[cfg(debug_assertions)]
mod debug_comfort;
#[cfg(debug_assertions)]
mod debug_environments;
#[cfg(debug_assertions)]
mod debug_flow_ui;
#[cfg(debug_assertions)]
mod debug_font_query;
#[cfg(debug_assertions)]
mod debug_large_json;
#[cfg(debug_assertions)]
mod debug_navigation;
#[cfg(debug_assertions)]
mod debug_organization;
#[cfg(debug_assertions)]
mod debug_projects;
#[cfg(debug_assertions)]
mod debug_redirects;
#[cfg(debug_assertions)]
mod debug_removal;
#[cfg(debug_assertions)]
mod debug_response;
#[cfg(debug_assertions)]
mod debug_scoped_auth;
#[cfg(debug_assertions)]
mod debug_script;
#[cfg(debug_assertions)]
mod debug_scroll_audit;
#[cfg(debug_assertions)]
mod debug_scroll_extras;
#[cfg(debug_assertions)]
mod debug_scroll_fixture;
#[cfg(debug_assertions)]
mod debug_scroll_trace;
#[cfg(debug_assertions)]
mod debug_text_perf;
#[cfg(debug_assertions)]
mod debug_ui;
#[cfg(debug_assertions)]
mod debug_usability;
#[cfg(feature = "dev-lab")]
mod development;
mod drawer;
mod duplicate;
mod environments;
mod fields;
mod find;
mod flow_view;
#[cfg(target_os = "macos")]
mod font_previews;
#[cfg(feature = "dev-lab")]
mod lab;
mod layout;
mod organization;
mod organization_undo;
mod overlay;
mod palette;
mod persistence;
mod project_drag;
mod project_state;
mod projects;
mod proxy;
mod redirects;
mod removal;
mod request;
mod resize;
mod response_export;
mod restore_request;
mod run_presentation;
mod save;
mod scoped_auth;
mod scroll_regions;
mod send;
mod settings;
mod tab_strip;
mod tab_tools;
mod toast;
mod views;
mod virtual_lists;
mod worker;
mod workspace;

use std::sync::Arc;

use acw::backend::{HyperBackend, ProxyConfig, ProxyEndpoint};
use acw::domain::RunHistory;
use acw::persist::Store;
use gpui::{
    AnyWindowHandle, Context, Entity, FocusHandle, Focusable, MouseButton, Pixels, Render,
    UniformListScrollHandle, Window, div, prelude::*, px,
};

pub use self::actions::{Quit, bind_keys};
use self::capture::CaptureState;
use self::fields::FieldRole;
#[cfg(feature = "dev-lab")]
use self::lab::TestLab;
use self::overlay::Overlay;
use self::request::RequestDraft;
use self::toast::Toast;
use crate::ui::components::text_field::{TextField, TextFieldStyle};
use crate::ui::theme;

/// What fills the area right of the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MainView {
    Requests,
    Capture,
    Settings,
}

pub struct AcwApp {
    scroll_regions: Option<scroll_regions::ScrollRegions>,
    lists: virtual_lists::VirtualLists,
    palette_scroll_focus: std::cell::Cell<Option<(u64, usize)>>,
    curl_preview: curl_preview::CurlPreview,
    tab_strip: tab_strip::TabStrip,
    #[cfg(debug_assertions)]
    large_probe: debug_large_json::LargeProbe,
    appearance: acw::domain::appearance::AppearancePreferences,
    appearance_editor: appearance::AppearanceEditor,
    projects: projects::Projects,
    backend: HyperBackend,
    window: AnyWindowHandle,
    focus_handle: FocusHandle,
    id_counter: u64,
    requests: Vec<RequestDraft>,
    folders: Vec<acw::domain::organization::Folder>,
    shared_auth: acw::domain::ScopedAuth,
    scope_editor: Option<scoped_auth::ScopeEditor>,
    pending_project_settings: Option<String>,
    collapsed_folders: std::collections::HashSet<String>,
    organization: organization::OrganizationEditor,
    collection_dialog: collections::CollectionDialog,
    organization_undo: Vec<organization_undo::OrganizationUndo>,
    /// Requests shown as tabs, in order.
    open_tabs: Vec<u64>,
    closed_tabs: Vec<u64>,
    tab_menu_target: Option<u64>,
    body_format: body_format::BodyFormatState,
    flow_view: flow_view::FlowView,
    active: u64,
    history: RunHistory,
    /// Which earlier run each redirected run followed.
    redirected_from: std::collections::HashMap<u64, u64>,
    search: Entity<TextField>,
    project_search: Entity<TextField>,
    #[cfg(feature = "dev-lab")]
    lab: TestLab,
    toast: Option<Toast>,
    show_compare: bool,
    method_menu_open: bool,
    request_height: Pixels,
    drag: Option<resize::ResizeDrag>,
    sidebar_motion: Option<f32>,
    sidebar_transition: Option<drawer::DrawerTransition>,
    sidebar_motion_generation: u64,
    viewport_width: f32,
    /// Where the workspace is saved; `None` when saving is off.
    store: Option<Arc<Store>>,
    save_pending: bool,
    save_revision: u64,
    saved_revision: u64,
    save_error: bool,
    quit_pending: bool,
    view: MainView,
    view_preferences: acw::domain::layout::ViewPreferences,
    settings_tab_open: bool,
    settings_return: MainView,
    tab_entry: Option<(u64, u64)>,
    tab_entry_generation: u64,
    settings_section: app_settings::SettingsSection,
    overlay: Option<Overlay>,
    overlay_generation: usize,
    menu_anchor: (f32, f32),
    palette_query: Entity<TextField>,
    palette_selected: usize,
    curl_import: curl_import::CurlImportState,
    environments: Vec<acw::domain::Environment>,
    active_environment: Option<usize>,
    environment_editor: environments::EnvironmentEditor,
    proxy_field: Entity<TextField>,
    /// The proxy text last applied, kept in memory only.
    proxy_text: String,
    proxy_error: Option<String>,
    /// The proxy settings found in the environment at startup.
    env_proxy: ProxyConfig,
    proxy_override: Option<ProxyEndpoint>,
    capture: CaptureState,
    /// The highlighted line of the response body, which j and k move.
    body_cursor: usize,
    body_scroll: UniformListScrollHandle,
    body_navigation: body_navigation::BodyNavigation,
    body_search: find::BodySearch,
    find_open: bool,
    find_field: Entity<TextField>,
    /// Index of the current match among the matches of the find box.
    find_current: usize,
    /// Vim-style keys move around the response when no text field has focus.
    vim: bool,
}

impl AcwApp {
    pub fn new(backend: HyperBackend, window: AnyWindowHandle, cx: &mut Context<Self>) -> Self {
        let search = Self::new_field(
            FieldRole::Search,
            false,
            "Search requests",
            TextFieldStyle::body(),
            "",
            cx,
        );
        let project_search = Self::new_field(
            FieldRole::Search,
            false,
            "Search projects",
            TextFieldStyle::body(),
            "",
            cx,
        );
        let palette_query = Self::new_field(
            FieldRole::Palette,
            false,
            "Type a command or a request name",
            TextFieldStyle::body(),
            "",
            cx,
        );
        let proxy_field = Self::new_field(
            FieldRole::Proxy,
            false,
            "http://proxy.example:8080   (blank for direct)",
            TextFieldStyle::mono(),
            "",
            cx,
        );
        let find_field = Self::new_field(
            FieldRole::Find,
            false,
            "Find in response",
            TextFieldStyle::body(),
            "",
            cx,
        );
        let curl_import = curl_import::CurlImportState::new(cx);
        let environment_editor = environments::EnvironmentEditor::new(cx);

        let organization = organization::OrganizationEditor::new(cx);
        let appearance_editor = appearance::AppearanceEditor::new(cx);
        let store = persistence::open_store();
        let (projects, project_error) = projects::Projects::new(store.as_deref());
        let loaded = if projects.catalog.is_pristine() && project_error.is_none() {
            store.as_ref().map(|store| persistence::load_initial(store))
        } else {
            None
        };
        let env_proxy = backend.proxy();

        let mut app = Self {
            scroll_regions: None,
            lists: Default::default(),
            palette_scroll_focus: Default::default(),
            curl_preview: Default::default(),
            tab_strip: Default::default(),
            #[cfg(debug_assertions)]
            large_probe: Default::default(),
            backend,
            appearance: Default::default(),
            appearance_editor,
            projects,
            window,
            focus_handle: cx.focus_handle(),
            id_counter: 0,
            requests: Vec::new(),
            folders: Vec::new(),
            shared_auth: Default::default(),
            scope_editor: None,
            pending_project_settings: None,
            collapsed_folders: Default::default(),
            organization,
            collection_dialog: Default::default(),
            organization_undo: Vec::new(),
            open_tabs: Vec::new(),
            closed_tabs: Vec::new(),
            tab_menu_target: None,
            body_format: Default::default(),
            flow_view: Default::default(),
            active: 0,
            history: RunHistory::new(),
            redirected_from: std::collections::HashMap::new(),
            search,
            project_search,
            #[cfg(feature = "dev-lab")]
            lab: TestLab::new(),
            toast: None,
            show_compare: true,
            method_menu_open: false,
            request_height: px(300.0),
            drag: None,
            sidebar_motion: None,
            sidebar_transition: None,
            sidebar_motion_generation: 0,
            viewport_width: 1200.,
            store,
            save_pending: false,
            save_revision: 0,
            saved_revision: 0,
            save_error: false,
            quit_pending: false,
            view: MainView::Requests,
            view_preferences: Default::default(),
            settings_tab_open: false,
            settings_return: MainView::Requests,
            tab_entry: None,
            tab_entry_generation: 0,
            settings_section: app_settings::SettingsSection::General,
            overlay: None,
            overlay_generation: 0,
            menu_anchor: (0., 0.),
            palette_query,
            palette_selected: 0,
            curl_import,
            environments: Vec::new(),
            active_environment: None,
            environment_editor,
            proxy_field,
            proxy_text: String::new(),
            proxy_error: None,
            env_proxy,
            proxy_override: None,
            capture: CaptureState::default(),
            body_cursor: 0,
            body_scroll: UniformListScrollHandle::new(),
            body_navigation: Default::default(),
            body_search: Default::default(),
            find_open: false,
            find_field,
            find_current: 0,
            vim: false,
        };

        app.scroll_regions = Some(scroll_regions::ScrollRegions::new(cx));
        app.initialize_projects(loaded, cx);
        app.apply_app_preferences(app.projects.catalog.preferences.clone());
        app.sync_font_size_fields(cx);
        if let Some(error) = project_error {
            app.show_toast(error, cx);
        }

        cx.on_app_quit(|this, cx| this.save_on_app_quit(cx))
            .detach();
        #[cfg(debug_assertions)]
        if let Ok(script) = std::env::var("ACW_DEBUG_SCRIPT") {
            app.run_debug_script(&script, cx);
        }
        app
    }
}

impl Focusable for AcwApp {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for AcwApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(debug_assertions)]
        debug_scroll_trace::root_render();
        let width = window.viewport_size().width.to_f64() as f32;
        if self.viewport_width != width {
            self.body_navigation.bounds.set(None);
        }
        if self.viewport_width != width || self.appearance.reduced_motion {
            self.sidebar_motion = None;
            self.sidebar_transition = None;
            self.sidebar_motion_generation = self.sidebar_motion_generation.wrapping_add(1);
        }
        self.viewport_width = width;
        self.apply_render_appearance(window, cx);
        self.advance_drawer(window);
        self.sync_flow_view();
        self.sync_body_navigation(window, cx);
        #[cfg(debug_assertions)]
        self.debug_large_frame(window, cx);
        // The Vim keys are bound to this context, and only when no text field has focus.
        let context = if self.vim {
            "AcwApp VimNormal"
        } else {
            "AcwApp"
        };
        let root = div()
            .map(|root| {
                let root = root.capture_any_mouse_down(|event, window, cx| {
                    if event.button == MouseButton::Left {
                        if let Some(edge) = views::window_frame::resize_edge(window, event.position)
                        {
                            window.start_window_resize(edge);
                            cx.stop_propagation();
                        }
                    }
                });
                root
            })
            .key_context(context)
            .track_focus(&self.focus_handle)
            .on_mouse_move(cx.listener(|this, e, w, cx| {
                this.drag_splitter(e, w, cx);
                this.drag_body_scroll(e, w, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, e, w, cx| {
                    this.end_drag(e, w, cx);
                    this.end_body_scroll(e, w, cx);
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, e, w, cx| {
                    this.end_drag(e, w, cx);
                    this.end_body_scroll(e, w, cx);
                }),
            )
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme::chrome_background())
            .font_family(theme::font_ui())
            .text_color(rgb(theme::TEXT));

        if self.view == MainView::Settings {
            return actions::register(root, cx)
                .child(self.render_settings_header(cx))
                .child(self.render_app_settings(window, cx))
                .children(self.render_toast())
                .children(self.render_overlay(window, cx))
                .children(views::window_frame::resize_handles(window))
                .into_any_element();
        }
        if self.projects.active.is_none() && self.view != MainView::Settings {
            return actions::register(root, cx)
                .child(self.render_project_picker(cx))
                .children(self.render_toast())
                .children(self.render_overlay(window, cx))
                .children(views::window_frame::resize_handles(window))
                .into_any_element();
        }
        let workbench = actions::register(root, cx)
            .child(self.render_title_bar(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .when(self.projects.active.is_some(), |s| {
                        s.child(self.scroll_region(scroll_regions::Kind::Sidebar, window))
                    })
                    .child(self.render_main(window, cx)),
            )
            .child(self.render_status_bar(cx))
            .children(self.render_toast())
            .children(self.render_overlay(window, cx));
        let workbench = workbench.children(views::window_frame::resize_handles(window));
        let animate = self.sidebar_motion.is_some();
        #[cfg(debug_assertions)]
        let animate = animate || self.large_probe.remaining > 0;
        if animate {
            use gpui::{Animation, AnimationExt};
            workbench
                .with_animation(
                    ("workbench-frame-driver", self.sidebar_motion_generation),
                    Animation::new(std::time::Duration::from_secs(1)).repeat(),
                    |s, _| s,
                )
                .into_any_element()
        } else {
            workbench.into_any_element()
        }
    }
}

#[cfg(debug_assertions)]
mod debug_bodies;
