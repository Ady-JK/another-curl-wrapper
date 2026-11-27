//! Fixture-only native collection verification. All files are under the process temp directory.
use super::{AcwApp, overlay::Overlay};
use acw::{
    collections::{Collection, export_directory},
    domain::{Environment, Variable, organization::new_id},
    persist::SavedRequest,
};
use gpui::{AppContext, Context};
fn fixture_path() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("acw-native-collection-{}", std::process::id()))
}
fn fixture() -> Collection {
    let request:SavedRequest=serde_json::from_value(serde_json::json!({"stable_id":new_id(),"name":"Portable echo","method":"POST","url":"{{base_url}}/echo?source=collection","headers":[{"enabled":true,"key":"X-Source","value":"collection"}],"body":"{\"source\":\"collection\"}","auth":{"kind":"bearer","username":"","key_name":"","key_placement":"header","token_variable":"access_token"}})).unwrap();
    Collection {
        name: "Portable API".into(),
        requests: vec![request],
        folders: vec![],
        environments: vec![Environment {
            name: "Collection local".into(),
            variables: vec![
                Variable {
                    name: "base_url".into(),
                    value: "http://127.0.0.1:8080".into(),
                    secret: false,
                },
                Variable {
                    name: "access_token".into(),
                    value: "FIXTURE_DISK_SECRET".into(),
                    secret: true,
                },
            ],
        }],
        active_environment: Some(0),
    }
}
impl AcwApp {
    pub(super) fn debug_collection_step(&mut self, name: &str, cx: &mut Context<Self>) -> bool {
        match name {
            "collectionfixture" => self.with_window(cx, |this, window, cx| {
                let generation =
                    this.start_collection_dialog("Import collection", "Reading…", window, cx);
                let path = fixture_path();
                cx.spawn(async move |this, cx| {
                    let result = cx
                        .background_spawn(async move { export_directory(&path, &fixture()) })
                        .await;
                    assert!(result.is_ok(), "create own fixture");
                    this.update(cx, |this, cx| {
                        this.read_collection_path(fixture_path(), generation, cx)
                    })
                    .ok();
                })
                .detach();
            }),
            "collectionpreview" => {
                let c = self
                    .collection_dialog
                    .preview
                    .as_ref()
                    .expect("collection preview");
                assert_eq!(c.requests.len(), 1);
                assert_eq!(c.requests[0].name, "Portable echo");
                assert!(c.environments[0].variables[1].value.is_empty());
                assert!(self.requests.iter().all(|r| r.name != "Portable echo"));
                assert!(self.history.is_empty());
                std::fs::remove_dir_all(fixture_path()).unwrap();
                eprintln!("ACW_COLLECTION_PREVIEW_OK");
            }
            "collectioncancel" => self.with_window(cx, |this, window, cx| {
                let generation = this.collection_dialog.generation;
                this.close_overlay(window, cx);
                this.finish_collection_read(generation, Ok(fixture()), cx);
                assert!(this.collection_dialog.preview.is_none());
                assert_ne!(this.overlay, Some(Overlay::Collection));
                let next = this.start_collection_dialog("Import collection", "", window, cx);
                this.finish_collection_read(generation, Err("stale fixture error".into()), cx);
                assert!(this.collection_dialog.error.is_none());
                this.finish_collection_read(next, Err("invalid fixture".into()), cx);
                assert!(this.collection_dialog.preview.is_none());
                assert_eq!(
                    this.collection_dialog.error.as_deref(),
                    Some("invalid fixture")
                );
                this.close_overlay(window, cx);
                eprintln!("ACW_COLLECTION_CANCEL_OK");
            }),
            "collectionapply" => self.with_window(cx, |this, window, cx| {
                let count = this.requests.len();
                let environments = this.environments.len();
                let selected = this.active_environment;
                let active = this.active;
                this.apply_collection_import(window, cx);
                assert_eq!(this.requests.len(), count + 1);
                assert_eq!(this.environments.len(), environments + 1);
                assert_eq!(this.active_environment, selected);
                assert_eq!(this.active_draft().name, "Portable echo");
                assert!(this.history.is_empty());
                assert!(this.requests.iter().all(|r| r.in_flight.is_none()));
                assert!(this.build_request_spec(this.active, cx).is_err());
                let stable = this.active_draft().stable_id.clone();
                this.undo_organization(cx);
                assert_eq!(this.requests.len(), count);
                assert_eq!(this.environments.len(), environments);
                assert_eq!(this.active, active);
                assert!(this.folders.is_empty());
                // Re-import before exercising the real native send path.
                let generation = this.start_collection_dialog("Import collection", "", window, cx);
                this.finish_collection_read(generation, Ok(fixture().redacted()), cx);
                this.apply_collection_import(window, cx);
                assert_ne!(this.active_draft().stable_id, stable);
                this.active_environment = Some(this.environments.len() - 1);
                this.environments.last_mut().unwrap().variables[1].value =
                    "FIXTURE_RUNTIME_SECRET".into();
                let spec = this.build_request_spec(this.active, cx).unwrap();
                assert_eq!(spec.url.host_str(), Some("127.0.0.1"));
                eprintln!("ACW_COLLECTION_APPLY_UNDO_OK");
            }),
            "collectionresponse" => {
                use acw::domain::RunOutcome;
                let entry = self.history.newest_for(self.active).unwrap();
                let RunOutcome::Completed(response) = &entry.run.outcome else {
                    panic!("local response")
                };
                assert_eq!(response.status, 200);
                let echo: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
                assert_eq!(echo["headers"]["x-source"], "collection");
                assert_eq!(
                    echo["headers"]["authorization"],
                    "Bearer FIXTURE_RUNTIME_SECRET"
                );
                assert_eq!(echo["body"], "{\"source\":\"collection\"}");
                eprintln!("ACW_COLLECTION_NATIVE_SEND_OK");
            }
            _ => return false,
        }
        true
    }
}
