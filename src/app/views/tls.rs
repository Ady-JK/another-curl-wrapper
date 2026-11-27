use crate::ui::theme::rgb;
use std::time::{SystemTime, UNIX_EPOCH};

use acw::domain::{CertInfo, TlsInfo};
use acw::format::utc_date;
use gpui::{Context, FontWeight, div, prelude::*, px};

use super::connection::heading;
use crate::app::AcwApp;
use crate::ui::{
    components::{chip, empty_state},
    icons::Icon,
    theme,
};

/// Certificates expiring within this many days are flagged.
const EXPIRY_WARNING_DAYS: i64 = 30;
/// Longest list of alternative names shown before summarizing.
const MAX_NAMES_SHOWN: usize = 6;

impl AcwApp {
    /// The TLS session and the certificate chain the server sent.
    pub(in crate::app) fn render_tls(
        &self,
        entry: &acw::domain::HistoryEntry,
        window: &gpui::Window,
        _cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let run = &entry.run;
        let Some(tls) = &run.connection.tls else {
            let detail = if run.request.url.scheme() == "http" {
                "This request was sent over plain HTTP."
            } else {
                "No TLS session was established for this run."
            };
            return empty_state(Icon::Network, "No TLS session", Some(detail)).into_any_element();
        };

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs() as i64)
            .unwrap_or_default();

        let count = tls.chain.len() + 1;
        let number = entry.number;
        let entry = self.history.share(number).expect("shown history entry");
        let main = self.main_width(window);
        let width = if self.view_preferences.effective_layout(main)
            == acw::domain::layout::PaneLayout::SideBySide
            && !self.view_preferences.request_collapsed
        {
            main - self.request_width(window) - 8.
        } else {
            main
        };
        let state = self.lists.state(
            "tls-details",
            crate::app::virtual_lists::hash((&self.projects.active, number)),
            count,
            width,
            0,
            || vec![None; count],
        );
        let list=gpui::list(state, move |index, _, _| {
            let tls = entry.run.connection.tls.as_ref().unwrap();
            if index == 0 {
                div().w_full().flex().flex_col().gap_3().pb_3()
                    .child(heading("SESSION")).child(session_facts(tls))
                    .child(div().h(px(1.)).bg(rgb(theme::BORDER)))
                    .child(heading("CERTIFICATE CHAIN"))
                    .when(!tls.verified, |s| s.child(div().text_xs().text_color(rgb(theme::WARN)).child("Verification was skipped for this request, so this certificate was not checked.")))
                    .when(tls.chain.is_empty(), |s| s.child(div().text_xs().text_color(rgb(theme::TEXT_MUTED)).child("The server sent no certificates.")))
                    .into_any_element()
            } else {
                div().w_full().pb_3().child(certificate_card(index-1, &tls.chain[index-1], now)).into_any_element()
            }
        }).flex_1().min_h_0();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .p_4()
            .child(list)
            .into_any_element()
    }
}

fn session_facts(tls: &TlsInfo) -> impl IntoElement {
    let verification = if tls.verified {
        ("Verified by the system trust store", theme::GOOD)
    } else {
        ("Skipped for this request", theme::WARN)
    };
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(fact_line("Version", tls.version.clone(), theme::TEXT))
        .child(fact_line("Cipher suite", tls.cipher.clone(), theme::TEXT))
        .child(fact_line(
            "Application protocol",
            tls.alpn
                .clone()
                .unwrap_or_else(|| "none negotiated".to_owned()),
            theme::TEXT,
        ))
        .child(fact_line(
            "Verification",
            verification.0.to_owned(),
            verification.1,
        ))
}

fn certificate_card(index: usize, certificate: &CertInfo, now: i64) -> impl IntoElement {
    let days = certificate.days_until_expiry(now);
    let (expiry_text, expiry_color) = if days < 0 {
        (format!("expired {} days ago", -days), theme::BAD)
    } else if days <= EXPIRY_WARNING_DAYS {
        (format!("expires in {days} days"), theme::WARN)
    } else {
        (format!("expires in {days} days"), theme::TEXT_MUTED)
    };

    let mut names = certificate
        .dns_names
        .iter()
        .take(MAX_NAMES_SHOWN)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if certificate.dns_names.len() > MAX_NAMES_SHOWN {
        names.push_str(&format!(
            " and {} more",
            certificate.dns_names.len() - MAX_NAMES_SHOWN
        ));
    }

    let role = if index == 0 {
        "Server certificate"
    } else {
        "Issuer certificate"
    };

    let mut card = div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded_lg()
        .bg(rgb(theme::BG_INPUT))
        .border_1()
        .border_color(rgb(theme::BORDER))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().text_xs().text_color(rgb(theme::TEXT_DIM)).child(role))
                .when(certificate.is_self_signed(), |row| {
                    row.child(chip("Self-signed"))
                }),
        )
        .child(
            div()
                .font_family(theme::font_mono())
                .text_size(theme::editor_size())
                .font_weight(FontWeight::MEDIUM)
                .child(certificate.subject.clone()),
        )
        .child(fact_line(
            "Issued by",
            certificate.issuer.clone(),
            theme::TEXT,
        ))
        .child(fact_line(
            "Valid",
            format!(
                "{} to {}",
                utc_date(certificate.not_before),
                utc_date(certificate.not_after)
            ),
            theme::TEXT,
        ))
        .child(fact_line("Expiry", expiry_text, expiry_color));

    if !names.is_empty() {
        card = card.child(fact_line("Names", names, theme::TEXT));
    }
    card
}

fn fact_line(label: &'static str, value: String, color: u32) -> impl IntoElement {
    div()
        .flex()
        .items_baseline()
        .gap_4()
        .text_sm()
        .child(
            div()
                .flex_none()
                .w(px(150.0))
                .text_color(rgb(theme::TEXT_MUTED))
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(theme::font_mono())
                .text_size(theme::editor_size())
                .text_color(rgb(color))
                .child(value),
        )
}
