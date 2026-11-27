//! A transactional editor: closing discards changes; Save applies definitions and selection.
use acw::domain::{Environment, Variable, validate_environment};
use acw::persist::is_secret_name;
use gpui::{Context, Entity, Window};

use super::{AcwApp, fields::FieldRole, overlay::Overlay};
use crate::ui::components::text_field::{TextField, TextFieldStyle};

pub(super) struct VariableRow {
    pub focus: gpui::FocusHandle,
    pub id: u64,
    pub name: Entity<TextField>,
    pub value: Entity<TextField>,
    pub secret: bool,
}

pub(super) struct EnvironmentEditor {
    pub draft: Vec<Environment>,
    pub selected: Option<usize>,
    pub name: Entity<TextField>,
    pub rows: Vec<VariableRow>,
    pub error: Option<String>,
}

impl EnvironmentEditor {
    pub fn new(cx: &mut Context<AcwApp>) -> Self {
        Self {
            draft: Vec::new(),
            selected: None,
            name: AcwApp::new_field(
                FieldRole::Environment,
                false,
                "Environment name",
                TextFieldStyle::body(),
                "",
                cx,
            ),
            rows: Vec::new(),
            error: None,
        }
    }
}

impl AcwApp {
    pub(super) fn selected_environment(&self) -> Option<&Environment> {
        self.active_environment
            .and_then(|i| self.environments.get(i))
    }

    pub(super) fn activate_environment(
        &mut self,
        selected: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if selected.is_some_and(|i| i >= self.environments.len()) {
            return;
        }
        self.active_environment = selected;
        self.close_overlay(window, cx);
        self.mark_dirty(cx);
        cx.notify();
    }
    pub(super) fn remove_environment(&mut self, cx: &mut Context<Self>) {
        let Some(i) = self.environment_editor.selected else {
            return;
        };
        self.sync_environment_editor(cx);
        self.environment_editor.draft.remove(i);
        self.environment_editor.selected = None;
        self.select_environment(
            if self.environment_editor.draft.is_empty() {
                None
            } else {
                Some(i.min(self.environment_editor.draft.len() - 1))
            },
            cx,
        );
    }
    pub(super) fn open_environments(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay(window, cx);
        self.environment_editor.draft = self.environments.clone();
        self.environment_editor.selected = None;
        self.environment_editor.error = None;
        self.overlay = Some(Overlay::Environments);
        self.select_environment(self.active_environment, cx);
        self.environment_editor.name.read(cx).focus(window);
        cx.notify();
    }

    pub(super) fn clear_environment_editor(&mut self, cx: &mut Context<Self>) {
        self.environment_editor.draft.clear();
        self.environment_editor.rows.clear();
        self.environment_editor.selected = None;
        self.environment_editor.error = None;
        self.environment_editor
            .name
            .update(cx, |field, cx| field.set_text("", cx));
    }

    fn sync_environment_editor(&mut self, cx: &Context<Self>) {
        let Some(index) = self.environment_editor.selected else {
            return;
        };
        if let Some(environment) = self.environment_editor.draft.get_mut(index) {
            environment.name = self.environment_editor.name.read(cx).text().trim().into();
            environment.variables = self
                .environment_editor
                .rows
                .iter()
                .filter_map(|row| {
                    let name = row.name.read(cx).text().trim();
                    let value = row.value.read(cx).text();
                    if name.is_empty() && value.is_empty() {
                        return None;
                    }
                    Some(Variable {
                        name: name.into(),
                        value: value.into(),
                        secret: row.secret || is_secret_name(name),
                    })
                })
                .collect();
        }
    }

    pub(super) fn select_environment(&mut self, selected: Option<usize>, cx: &mut Context<Self>) {
        self.sync_environment_editor(cx);
        self.environment_editor.selected =
            selected.filter(|i| *i < self.environment_editor.draft.len());
        let environment = self
            .environment_editor
            .selected
            .and_then(|i| self.environment_editor.draft.get(i))
            .cloned()
            .unwrap_or_default();
        self.environment_editor
            .name
            .update(cx, |field, cx| field.set_text(&environment.name, cx));
        self.environment_editor.rows = environment
            .variables
            .iter()
            .map(|v| self.variable_row(v, cx))
            .collect();
        self.environment_editor.error = None;
        cx.notify();
    }

    fn variable_row(&mut self, variable: &Variable, cx: &mut Context<Self>) -> VariableRow {
        let secret = variable.secret || is_secret_name(&variable.name);
        VariableRow {
            focus: cx.focus_handle(),
            id: self.next_id(),
            name: Self::new_field(
                FieldRole::Environment,
                false,
                "name",
                TextFieldStyle::mono(),
                &variable.name,
                cx,
            ),
            value: Self::new_field(
                FieldRole::Environment,
                false,
                "value",
                if secret {
                    TextFieldStyle::secret()
                } else {
                    TextFieldStyle::mono()
                },
                &variable.value,
                cx,
            ),
            secret,
        }
    }

    pub(super) fn new_environment(&mut self, cx: &mut Context<Self>) {
        if self.environment_editor.draft.len() >= 32 {
            self.environment_editor.error =
                Some("A workspace can contain at most 32 environments.".into());
            cx.notify();
            return;
        }
        self.sync_environment_editor(cx);
        let mut number = 1;
        while self
            .environment_editor
            .draft
            .iter()
            .any(|e| e.name == format!("Environment {number}"))
        {
            number += 1;
        }
        self.environment_editor.draft.push(Environment {
            name: format!("Environment {number}"),
            variables: Vec::new(),
        });
        // The current draft was already synchronized; select_environment will repeat that harmlessly.
        self.select_environment(Some(self.environment_editor.draft.len() - 1), cx);
    }

    pub(super) fn add_variable(&mut self, cx: &mut Context<Self>) {
        if self.environment_editor.selected.is_none() {
            return;
        }
        if self.environment_editor.rows.len() >= 256 {
            self.environment_editor.error =
                Some("An environment can contain at most 256 variables.".into());
            cx.notify();
            return;
        }
        let row = self.variable_row(&Variable::default(), cx);
        self.environment_editor.rows.push(row);
        self.lists
            .reveal("environment-rows", self.environment_editor.rows.len());
        self.environment_changed(cx);
    }

    pub(super) fn remove_variable(&mut self, id: u64, cx: &mut Context<Self>) {
        self.environment_editor.rows.retain(|row| row.id != id);
        self.environment_changed(cx);
    }

    pub(super) fn toggle_variable_secret(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(row) = self.environment_editor.rows.iter_mut().find(|r| r.id == id) {
            row.secret = !row.secret;
        }
        self.environment_changed(cx);
    }

    pub(super) fn environment_changed(&mut self, cx: &mut Context<Self>) {
        self.environment_editor.error = None;
        for row in &self.environment_editor.rows {
            let secret = row.secret || is_secret_name(row.name.read(cx).text());
            row.value
                .update(cx, |field, cx| field.set_masked(secret, cx));
        }
        cx.notify();
    }

    pub(super) fn save_environments(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay != Some(Overlay::Environments) {
            return;
        }
        self.sync_environment_editor(cx);
        let mut names = std::collections::BTreeSet::new();
        for environment in &self.environment_editor.draft {
            let result = validate_environment(environment).and_then(|_| {
                if names.insert(environment.name.clone()) {
                    Ok(())
                } else {
                    Err("Environment names must be unique.".into())
                }
            });
            if let Err(error) = result {
                self.environment_editor.error = Some(error);
                cx.notify();
                return;
            }
        }
        self.environments = std::mem::take(&mut self.environment_editor.draft);
        self.active_environment = self.environment_editor.selected;
        // Clear errors built under the previous environment.
        for request in &mut self.requests {
            request.error = None;
        }
        self.close_overlay(window, cx);
        self.mark_dirty(cx);
        self.show_toast(
            "Environment changes saved. Secret values stay in this session.",
            cx,
        );
    }
}
