//! Synthetic in-memory content for the explicit native scrolling audit.
use super::AcwApp;
use super::request::RowKind;
use crate::ui::scroll_audit as audit;
use acw::domain::*;
use gpui::Context;
use std::time::Duration;
impl AcwApp {
    pub(super) fn seed_scroll_audit(&mut self, cx: &mut Context<Self>) {
        audit::enable();
        self.appearance.reduced_motion = true;
        self.with_window(cx, |this, w, cx| {
            this.new_request(w, cx);
            let active = this.active;
            let folder = this.active_draft().folder.clone();
            for i in 0..120 {
                let id = this.add_request(Method::Get, "http://127.0.0.1/fixture", &[], "", cx);
                let d = this.draft_mut(id).unwrap();
                d.name = format!("Fixture request {i:03}");
                d.folder = folder.clone();
                this.open_tabs.push(id);
            }
            this.active = active;
            this.projects.collection = folder;
            this.projects.overview = false;
            this.active_draft()
                .url
                .update(cx, |f, cx| f.set_text("http://127.0.0.1/fixture", cx));
            this.draft_mut(active).unwrap().method = Method::Post;
            for kind in [RowKind::Param, RowKind::Header] {
                let rows = (0..120)
                    .map(|i| {
                        this.new_row(
                            active,
                            kind,
                            &KeyValueRow {
                                key: format!("X-Fixture-{i:03}"),
                                value: format!("value-{i}"),
                                enabled: true,
                            },
                            cx,
                        )
                    })
                    .collect();
                match kind {
                    RowKind::Param => this.draft_mut(active).unwrap().params = rows,
                    RowKind::Header => this.draft_mut(active).unwrap().headers = rows,
                };
            }
            let text = (0..3000)
                .map(|i| format!("row-{i:05}: {}\n", "fixture ".repeat(12)))
                .collect::<String>();
            this.active_draft()
                .body
                .update(cx, |f, cx| f.set_text(&text, cx));
            audit::watch_field(this.active_draft().body.entity_id(), "request-body");
            let tls = TlsInfo {
                version: "fixture TLS 1.3".into(),
                cipher: "synthetic fixture".into(),
                alpn: Some("h2".into()),
                verified: false,
                chain: (0..16)
                    .map(|i| CertInfo {
                        subject: format!("Fixture certificate {i}"),
                        issuer: "Fixture issuer".into(),
                        not_before: 0,
                        not_after: 2_000_000_000,
                        dns_names: vec!["fixture.invalid".into()],
                    })
                    .collect(),
            };
            let headers = (0..180)
                .map(|i| Header {
                    name: format!("X-Fixture-{i:03}"),
                    value: format!("{} {i}", "safe-value ".repeat(12)),
                })
                .collect::<Vec<_>>();
            for _ in 0..50 {
                let run = RequestRun {
                    request: RequestSpec::get(url::Url::parse("http://127.0.0.1/fixture").unwrap()),
                    connection: ConnectionInfo {
                        tls: Some(tls.clone()),
                        ..Default::default()
                    },
                    timings: Timings {
                        tcp: Some(Duration::from_millis(1)),
                        time_to_headers: Duration::from_millis(3),
                        total: Duration::from_millis(4),
                        ..Default::default()
                    },
                    outcome: RunOutcome::Completed(ResponseSnapshot {
                        status: 200,
                        http_version: "HTTP/2".into(),
                        headers: headers.clone(),
                        body: b"{\"fixture\":true}".to_vec(),
                        ..Default::default()
                    }),
                };
                let n = this.history.push(active, run);
                this.draft_mut(active).unwrap().shown_run = Some(n);
            }
            let n = this.history.newest_for(active).unwrap().number;
            this.show_run(active, n, cx);
            for i in 0..80 {
                this.environments.push(Environment {
                    name: format!("Fixture environment {i}"),
                    variables: (0..40)
                        .map(|j| Variable {
                            name: format!("variable_{j}"),
                            value: "fixture".into(),
                            secret: false,
                        })
                        .collect(),
                });
            }
            let body = b"{\"fixture\":true}".repeat(100);
            this.capture.entries = (0..300)
                .map(|i| {
                    acw::capture::CaptureEntry::Exchange(acw::capture::CapturedExchange {
                        id: i,
                        method: "GET".into(),
                        url: format!("http://127.0.0.1/capture/{i}"),
                        request_headers: headers.clone(),
                        request_body: body.clone(),
                        request_body_truncated: false,
                        status: Some(200),
                        response_headers: headers.clone(),
                        response_body: body.clone(),
                        response_body_truncated: false,
                        duration: Duration::from_millis(1),
                        error: None,
                    })
                })
                .collect();
            this.capture.selected = Some(0);
            for i in 0..80 {
                this.projects
                    .catalog
                    .create(&format!("Fixture project {i}"), i)
                    .unwrap();
            }
            cx.notify();
        });
    }
}
