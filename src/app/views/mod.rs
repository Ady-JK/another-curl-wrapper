//! Rendering. Each file adds the methods for one region of the window.

mod app_settings;
mod body;
mod body_tools;
mod capture_view;
mod collections;
mod connection;
mod curl_import;
mod environments;
mod kv_table;
mod main_column;
mod menus;
mod organization;
mod overlay;
mod redirect;
mod request_pane;
mod request_tree;
mod response_pane;
mod settings_tab;
mod sidebar;
mod status_bar;
mod tab_bar;
mod timeline;
mod title_bar;
mod tls;
mod toast;
mod welcome;

/// `host:port` of a URL, for labels.
pub(in crate::app) use response_pane::host_label;

mod project_picker;

mod collection_overview;

mod appearance;
mod resize;

mod removal;

mod project_row;

mod menu_tools;

mod failed_response;
mod redirect_flow;
mod redirect_steps;
mod response_tabs;

mod flow_details;

mod auth_form;
mod scoped_auth;

mod sidebar_history;
mod sidebar_lab;

mod body_line;

mod capture_detail;
mod capture_list;
mod request_curl;
mod response_headers;

mod body_editor;
mod body_form;

mod body_upload;
pub(in crate::app) mod window_frame;
