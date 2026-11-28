//! Session state for the approved body editor; field entities remain independent.
use super::{AcwApp, fields::FieldRole, request::RowState};
use acw::domain::body::{
    BodyMode, BodySettings, FormField, MAX_FORM_FIELDS, MultipartField, PartKind, SelectedFile,
};
use acw::format::authoring::BodyCheck;
use gpui::{App, Context, UniformListScrollHandle, Window};

pub(super) struct BodyRow {
    pub row: RowState,
    pub kind: PartKind,
    pub file: Option<SelectedFile>,
    pub generation: u64,
    pub pending: bool,
}
pub(super) struct BodyEditor {
    pub settings: BodySettings,
    pub form: Vec<BodyRow>,
    pub multipart: Vec<BodyRow>,
    pub boundary: String,
    pub form_scroll: UniformListScrollHandle,
    pub multipart_scroll: UniformListScrollHandle,
    pub file_generation: u64,
    pub file_pending: bool,
    pub check_generation: u64,
    pub check: Option<BodyCheck>,
    #[cfg(debug_assertions)]
    pub last_range: std::cell::Cell<Option<(usize, usize)>>,
}
impl Default for BodyEditor {
    fn default() -> Self {
        Self {
            settings: BodySettings::default(),
            form: vec![],
            multipart: vec![],
            boundary: format!("acw-{}", uuid::Uuid::new_v4().simple()),
            form_scroll: Default::default(),
            multipart_scroll: Default::default(),
            file_generation: 0,
            file_pending: false,
            check_generation: 0,
            check: None,
            #[cfg(debug_assertions)]
            last_range: Default::default(),
        }
    }
}
impl BodyEditor {
    pub fn cancel_pending(&mut self) {
        self.file_generation += 1;
        self.file_pending = false;
        self.check_generation += 1;
        for row in &mut self.multipart {
            row.generation += 1;
            row.pending = false;
        }
    }

    pub fn rows(&self, multipart: bool) -> &Vec<BodyRow> {
        if multipart {
            &self.multipart
        } else {
            &self.form
        }
    }
    pub fn rows_mut(&mut self, multipart: bool) -> &mut Vec<BodyRow> {
        if multipart {
            &mut self.multipart
        } else {
            &mut self.form
        }
    }
    pub fn snapshot(&self, cx: &App, inactive: bool) -> BodySettings {
        let mut settings = self.settings.clone();
        if inactive || settings.mode == BodyMode::UrlEncoded {
            settings.form = self
                .form
                .iter()
                .map(|r| FormField {
                    enabled: r.row.enabled,
                    key: r.row.key.read(cx).text().into(),
                    value: r.row.value.read(cx).text().into(),
                })
                .collect();
        }
        if inactive || settings.mode == BodyMode::Multipart {
            settings.multipart = self
                .multipart
                .iter()
                .map(|r| MultipartField {
                    field: FormField {
                        enabled: r.row.enabled,
                        key: r.row.key.read(cx).text().into(),
                        value: r.row.value.read(cx).text().into(),
                    },
                    kind: r.kind,
                    file: r.file.clone(),
                })
                .collect();
        }
        settings
    }
}
impl AcwApp {
    pub(super) fn restore_body_editor(
        &mut self,
        id: u64,
        mut settings: BodySettings,
        cx: &mut Context<Self>,
    ) {
        let form = std::mem::take(&mut settings.form)
            .into_iter()
            .map(|f| self.new_body_row(id, false, f, PartKind::Text, None, cx))
            .collect();
        let multipart = std::mem::take(&mut settings.multipart)
            .into_iter()
            .map(|p| self.new_body_row(id, true, p.field, p.kind, p.file, cx))
            .collect();
        if let Some(d) = self.draft_mut(id) {
            d.body_editor = BodyEditor {
                settings,
                form,
                multipart,
                ..Default::default()
            };
        }
        self.body_changed(id, cx);
    }
    fn new_body_row(
        &mut self,
        id: u64,
        multipart: bool,
        field: FormField,
        kind: PartKind,
        file: Option<SelectedFile>,
        cx: &mut Context<Self>,
    ) -> BodyRow {
        use crate::ui::components::text_field::TextFieldStyle;
        let row_id = self.next_id();
        let role = FieldRole::BodyForm(id, row_id, multipart);
        let key = Self::new_field(role, false, "Name", TextFieldStyle::mono(), &field.key, cx);
        let secret = acw::persist::is_secret_name(&field.key)
            && acw::domain::variable_reference(&field.value).is_none();
        let value = Self::new_field(
            role,
            false,
            "Value",
            if secret {
                TextFieldStyle::secret()
            } else {
                TextFieldStyle::mono()
            },
            &field.value,
            cx,
        );
        BodyRow {
            row: RowState {
                focus: cx.focus_handle(),
                id: row_id,
                enabled: field.enabled,
                key,
                value,
            },
            kind,
            file,
            generation: 0,
            pending: false,
        }
    }
    pub(super) fn set_body_mode(&mut self, id: u64, mode: BodyMode, cx: &mut Context<Self>) {
        if let Some(d) = self.draft_mut(id) {
            d.body_editor.settings.set_mode(mode);
            d.error = None;
        } else {
            return;
        }
        self.body_format.cancel();
        self.body_changed(id, cx);
        self.mark_dirty(cx);
        cx.notify();
    }
    pub(super) fn add_body_row(&mut self, id: u64, multipart: bool, cx: &mut Context<Self>) {
        if self
            .draft(id)
            .is_none_or(|d| d.body_editor.rows(multipart).len() >= MAX_FORM_FIELDS)
        {
            self.show_toast("A form supports up to 1000 fields.", cx);
            return;
        }
        let row = self.new_body_row(
            id,
            multipart,
            FormField {
                enabled: true,
                key: String::new(),
                value: String::new(),
            },
            PartKind::Text,
            None,
            cx,
        );
        let d = self.draft_mut(id).unwrap();
        d.body_editor.rows_mut(multipart).push(row);
        let last = d.body_editor.rows(multipart).len() - 1;
        if multipart {
            d.body_editor
                .multipart_scroll
                .scroll_to_item(last, gpui::ScrollStrategy::Bottom);
        } else {
            d.body_editor
                .form_scroll
                .scroll_to_item(last, gpui::ScrollStrategy::Bottom);
        }
        self.mark_dirty(cx);
        cx.notify();
    }
    pub(super) fn remove_body_row(
        &mut self,
        id: u64,
        row_id: u64,
        multipart: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(d) = self.draft_mut(id) {
            d.body_editor
                .rows_mut(multipart)
                .retain(|r| r.row.id != row_id);
        }
        self.mark_dirty(cx);
        cx.notify();
    }
    pub(super) fn toggle_body_row(
        &mut self,
        id: u64,
        row_id: u64,
        multipart: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(r) = self.draft_mut(id).and_then(|d| {
            d.body_editor
                .rows_mut(multipart)
                .iter_mut()
                .find(|r| r.row.id == row_id)
        }) {
            r.row.enabled = !r.row.enabled;
        }
        self.mark_dirty(cx);
        cx.notify();
    }
    pub(super) fn set_body_part_kind(
        &mut self,
        id: u64,
        row_id: u64,
        kind: PartKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let choose = if let Some(row) = self.draft_mut(id).and_then(|d| {
            d.body_editor
                .multipart
                .iter_mut()
                .find(|r| r.row.id == row_id)
        }) {
            row.kind = kind;
            row.generation += 1;
            row.pending = false;
            if kind == PartKind::File && row.row.key.read(cx).text().is_empty() {
                row.row.key.update(cx, |f, cx| f.set_text("file", cx));
            }
            kind == PartKind::File && row.file.is_none()
        } else {
            false
        };
        self.mark_dirty(cx);
        self.close_overlay(window, cx);
        if choose {
            self.choose_body_file(id, Some(row_id), cx);
        }
        cx.notify();
    }
    pub(super) fn body_form_changed(
        &mut self,
        id: u64,
        row_id: u64,
        multipart: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(row) = self.draft(id).and_then(|d| {
            d.body_editor
                .rows(multipart)
                .iter()
                .find(|r| r.row.id == row_id)
        }) {
            let secret = acw::persist::is_secret_name(row.row.key.read(cx).text())
                && acw::domain::variable_reference(row.row.value.read(cx).text()).is_none();
            row.row.value.update(cx, |f, cx| f.set_masked(secret, cx));
        }
        self.mark_dirty(cx);
        cx.notify();
    }
}
