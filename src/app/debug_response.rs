//! Native response controls exercised with local fixtures, without synthetic input.
use super::{AcwApp, request::BodyViewMode};
use acw::{
    domain::{RunError, RunOutcome},
    format::BodyKind,
};
use gpui::Context;

impl AcwApp {
    pub(super) fn debug_response_step(
        &mut self,
        name: &str,
        argument: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        match name {
            "bodyview" => self.set_body_view(
                if argument == "raw" {
                    BodyViewMode::Raw
                } else {
                    BodyViewMode::Pretty
                },
                cx,
            ),
            "responselimit" => self
                .active_draft()
                .response_limit
                .update(cx, |field, cx| field.set_text(argument, cx)),
            "assertdecoded" => {
                let draft = self.active_draft();
                assert!(draft.pending_run.is_none());
                assert_eq!(draft.shown_body_view, BodyViewMode::Pretty);
                assert_eq!(
                    draft.shown_body.as_ref().expect("presentation").kind,
                    BodyKind::Json
                );
                let run = self
                    .history
                    .get(draft.shown_run.expect("shown run"))
                    .unwrap();
                let RunOutcome::Completed(response) = &run.run.outcome else {
                    panic!("completed fixture")
                };
                assert_eq!(
                    response.decoded.as_ref().expect("decoded fixture").encoding,
                    argument
                );
                assert_ne!(response.body, response.display_body());
                eprintln!("ACW_DECODED_UI_CHECK_OK");
            }
            "assertraw" => {
                let draft = self.active_draft();
                assert!(draft.pending_run.is_none());
                assert_eq!(draft.shown_body_view, BodyViewMode::Raw);
                assert_eq!(
                    draft.shown_body.as_ref().expect("raw presentation").kind,
                    BodyKind::Hex
                );
                eprintln!("ACW_RAW_UI_CHECK_OK");
            }
            "assertdecodeerror" => {
                let run = self.history.newest_for(self.active).unwrap();
                assert!(
                    matches!(&run.run.outcome,RunOutcome::Completed(response) if response.decoding_error.is_some() && response.decoded.is_none())
                );
                eprintln!("ACW_DECODE_ERROR_CHECK_OK");
            }
            "assertlimiterror" => {
                let run = self.history.newest_for(self.active).unwrap();
                assert!(
                    matches!(&run.run.outcome,RunOutcome::Failed(RunError::BodyTooLarge{decoded,..}) if *decoded == (argument == "decoded"))
                );
                assert!(self.active_draft().pending_run.is_none());
                eprintln!("ACW_RESPONSE_LIMIT_CHECK_OK");
            }
            "savebodyfixture" => {
                let run = self
                    .history
                    .get(self.active_draft().shown_run.unwrap())
                    .unwrap();
                let RunOutcome::Completed(response) = &run.run.outcome else {
                    panic!("completed fixture")
                };
                let path = std::env::temp_dir().join(format!(
                    "acw-native-body-fixture-{}.bin",
                    std::process::id()
                ));
                acw::export::save_body(&path, &response.body).expect("save own fixture");
                assert!(std::fs::read(&path).unwrap() == response.body);
                std::fs::remove_file(path).unwrap();
                eprintln!("ACW_ORIGINAL_SAVE_CHECK_OK");
            }
            _ => return false,
        }
        true
    }
}
