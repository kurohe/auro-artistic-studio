use super::*;
use crate::engine::Engine;
use crate::engine::tests::temp_host;

#[test]
fn every_subsystem_passes() {
    let (host, root) = temp_host("self-check");
    let runtime = Runtime::new(Engine::boot(&host).expect("engine boots")).unwrap();
    let mut subject = Subject { host, runtime };
    let report = run(&mut subject);
    assert!(report.passed(), "{report}");
    assert_eq!(report.checks.len(), 11);
    let _ = std::fs::remove_dir_all(&root);
}
