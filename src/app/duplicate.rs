//! Duplicate editable fields into independent entities; results are never copied.
use super::{AcwApp, request::RowKind};
use gpui::{Context, Window};
impl AcwApp {
    pub(super) fn duplicate_request(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.draft(id).is_none() {
            return;
        }
        self.remember_organization();
        let id = self.duplicate_draft(id, true, cx);
        self.close_overlay(window, cx);
        self.open_request(id, cx);
        self.organization_changed("Duplicated · Undo available", cx);
    }
    fn duplicate_draft(&mut self, id: u64, suffix: bool, cx: &mut Context<Self>) -> u64 {
        let source = self.draft(id).expect("existing source");
        let method = source.method;
        let url = source.url.read(cx).text().to_owned();
        let body = source.body.read(cx).text().to_owned();
        let body_settings = source.body_editor.snapshot(cx, true);
        let headers = source.key_values(RowKind::Header, cx);
        let params = source.key_values(RowKind::Param, cx);
        let name = if suffix {
            format!("{} copy", source.label(cx))
        } else {
            source.name.clone()
        };
        let folder = source.folder.clone();
        let settings = (
            source.verify_tls,
            source.follow_redirects,
            source.auth.kind,
            source.auth.placement,
            source.auth.inherit,
        );
        let values: Vec<String> = [
            &source.timeout,
            &source.response_limit,
            &source.auth.username,
            &source.auth.password,
            &source.auth.token,
            &source.auth.key_name,
            &source.auth.key_value,
        ]
        .into_iter()
        .map(|f| f.read(cx).text().to_owned())
        .collect();
        let id = self.add_request(method, &url, &[], &body, cx);
        self.restore_body_editor(id, body_settings, cx);
        let headers = headers
            .iter()
            .map(|r| self.new_row(id, RowKind::Header, r, cx))
            .collect();
        let params = params
            .iter()
            .map(|r| self.new_row(id, RowKind::Param, r, cx))
            .collect();
        let draft = self.draft_mut(id).unwrap();
        draft.name = name.chars().take(160).collect();
        draft.folder = folder;
        draft.headers = headers;
        draft.params = params;
        draft.verify_tls = settings.0;
        draft.follow_redirects = settings.1;
        draft.auth.kind = settings.2;
        draft.auth.placement = settings.3;
        draft.auth.inherit = settings.4;
        for (field, value) in [
            &draft.timeout,
            &draft.response_limit,
            &draft.auth.username,
            &draft.auth.password,
            &draft.auth.token,
            &draft.auth.key_name,
            &draft.auth.key_value,
        ]
        .into_iter()
        .zip(values)
        {
            field.update(cx, |field, cx| field.set_text(&value, cx));
        }
        self.organization_undo.last_mut().unwrap().added.push(id);
        id
    }
    pub(super) fn duplicate_folder(
        &mut self,
        source_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self.folders.iter().find(|f| f.id == source_id).cloned() else {
            return;
        };
        let mut sources = vec![root.clone()];
        let mut seen = std::collections::HashSet::from([root.id.clone()]);
        loop {
            let children: Vec<_> = self
                .folders
                .iter()
                .filter(|f| {
                    !seen.contains(&f.id) && f.parent.as_ref().is_some_and(|p| seen.contains(p))
                })
                .cloned()
                .collect();
            if children.is_empty() {
                break;
            }
            for child in children {
                seen.insert(child.id.clone());
                sources.push(child);
            }
        }
        let mapping: std::collections::HashMap<_, _> = sources
            .iter()
            .map(|f| (f.id.clone(), acw::domain::organization::new_id()))
            .collect();
        let request_ids: Vec<_> = self
            .requests
            .iter()
            .filter(|d| d.folder.as_ref().is_some_and(|id| seen.contains(id)))
            .map(|d| d.id)
            .collect();
        self.remember_organization();
        for mut folder in sources {
            let is_root = folder.id == source_id;
            folder.id = mapping[&folder.id].clone();
            if is_root {
                folder.name = format!("{} copy", folder.name).chars().take(160).collect();
            }
            if let Some(parent) = folder.parent.as_ref().and_then(|id| mapping.get(id)) {
                folder.parent = Some(parent.clone());
            }
            self.folders.push(folder);
        }
        if root.parent.is_none() {
            if let Some(auth) = self.shared_auth.collections.get(&source_id).cloned() {
                self.shared_auth
                    .collections
                    .insert(mapping[&source_id].clone(), auth);
            }
        }
        for source in request_ids {
            let parent = self
                .draft(source)
                .unwrap()
                .folder
                .as_ref()
                .map(|id| mapping[id].clone());
            let id = self.duplicate_draft(source, false, cx);
            self.draft_mut(id).unwrap().folder = parent;
        }
        self.close_overlay(window, cx);
        self.organization_changed("Folder duplicated · Undo available", cx);
    }
}
