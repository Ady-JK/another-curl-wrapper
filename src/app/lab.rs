//! The Test lab: checks that run against the local test server from inside the app.

use acw::backend::HttpBackend;
use acw::checks::{CheckResult, TEST_LAB_BASE_URL, TEST_LAB_CHECKS, evaluate};
use gpui::Context;

use super::AcwApp;

pub struct TestLab {
    /// One slot per check; `None` until it has run.
    pub results: Vec<Option<CheckResult>>,
    pub running: bool,
    pub expanded: bool,
    /// Bumped on every run, so result animations restart.
    pub generation: u64,
}

impl TestLab {
    pub fn new() -> Self {
        Self {
            results: vec![None; TEST_LAB_CHECKS.len()],
            running: false,
            expanded: false,
            generation: 0,
        }
    }

    pub fn passed(&self) -> usize {
        self.results
            .iter()
            .filter(|result| matches!(result, Some(CheckResult::Pass)))
            .count()
    }

    pub fn failed(&self) -> usize {
        self.results
            .iter()
            .filter(|result| matches!(result, Some(CheckResult::Fail(_))))
            .count()
    }

    pub fn has_run(&self) -> bool {
        self.results.iter().any(Option::is_some)
    }
}

impl AcwApp {
    pub(super) fn run_lab(&mut self, cx: &mut Context<Self>) {
        if self.lab.running {
            return;
        }
        self.lab.running = true;
        self.lab.expanded = true;
        self.lab.generation += 1;
        self.lab.results = vec![None; TEST_LAB_CHECKS.len()];
        cx.notify();

        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            for (index, check) in TEST_LAB_CHECKS.iter().enumerate() {
                let run = backend.execute(check.request(TEST_LAB_BASE_URL)).await;
                let result = evaluate(check, &run);
                this.update(cx, |this, cx| {
                    this.lab.results[index] = Some(result);
                    cx.notify();
                })
                .ok();
            }
            this.update(cx, |this, cx| {
                this.lab.running = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}
