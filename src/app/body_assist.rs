//! Debounced checks and name-only completion. Parsing never runs on the UI thread.
use super::AcwApp;
use acw::format::authoring::{BodyCheck, CheckKind, Completion, check_body, completion_context};
use gpui::{App, AppContext, Context, Window};
impl AcwApp {
    pub(super) fn body_changed(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(d) = self.draft_mut(id) else {
            return;
        };
        let mode = d.body_editor.settings.text_mode;
        d.body.update(cx, |f, cx| f.set_syntax(mode, cx));
        d.body_editor.check_generation += 1;
        let generation = d.body_editor.check_generation;
        d.body_editor.check = None;
        if d.body.read(cx).text().len() > acw::format::MAX_PRETTY_BYTES {
            d.body_editor.check = Some(BodyCheck {
                kind: CheckKind::TooLarge,
                line: 0,
                column: 0,
                message: "Live checks paused above 2 MiB",
            });
            cx.notify();
            return;
        }
        let project = self.projects.active.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(180))
                .await;
            let source = this
                .update(cx, |this, cx| {
                    if this.projects.active != project {
                        None
                    } else {
                        this.draft(id)
                            .filter(|d| d.body_editor.check_generation == generation)
                            .map(|d| d.body.read(cx).text().to_owned())
                    }
                })
                .ok()
                .flatten();
            let Some(source) = source else {
                return;
            };
            let result = cx
                .background_spawn(async move { check_body(mode, &source) })
                .await;
            this.update(cx, |this, cx| {
                if this.projects.active != project {
                    return;
                }
                if let Some(d) = this.draft_mut(id)
                    && d.body_editor.check_generation == generation
                {
                    d.body_editor.check = Some(result);
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
    pub(super) fn body_completions(
        &self,
        id: u64,
        cx: &App,
    ) -> Option<(Completion, u64, Vec<(String, bool)>)> {
        let d = self.draft(id)?;
        let field = d.body.read(cx);
        let context = completion_context(field.text(), field.cursor())?;
        let env = self
            .active_environment
            .and_then(|i| self.environments.get(i))?;
        let names = env
            .variables
            .iter()
            .filter(|v| v.name.starts_with(&context.prefix))
            .take(8)
            .map(|v| {
                (
                    v.name.clone(),
                    v.secret || acw::persist::is_secret_name(&v.name),
                )
            })
            .collect::<Vec<_>>();
        (!names.is_empty()).then_some((context, field.revision(), names))
    }
    pub(super) fn complete_body_variable(
        &mut self,
        id: u64,
        context: Completion,
        revision: u64,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(d) = self.draft(id) else {
            return;
        };
        let field = d.body.clone();
        if field.read(cx).revision() != revision
            || completion_context(field.read(cx).text(), field.read(cx).cursor()).as_ref()
                != Some(&context)
        {
            return;
        }
        field.update(cx, |f, cx| {
            f.replace_range(context.replace, &format!("{{{{{name}}}}}"), cx)
        });
        field.read(cx).focus(window);
    }
}
