use acw::backend::{HttpBackend, HyperBackend};
use acw::checks::{CheckResult, TEST_LAB_CHECKS, evaluate};

#[tokio::test]
async fn every_test_lab_check_passes_against_the_test_server() {
    let addr = acw_test_server::spawn_ephemeral().expect("test server starts");
    let base_url = format!("http://{addr}");
    let backend = HyperBackend::new(tokio::runtime::Handle::current());

    for check in &TEST_LAB_CHECKS {
        let run = backend.execute(check.request(&base_url)).await;
        assert_eq!(
            evaluate(check, &run),
            CheckResult::Pass,
            "test lab check `{}` failed",
            check.label
        );
    }
}
