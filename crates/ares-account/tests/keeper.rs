mod common;

use std::sync::mpsc::channel;
use std::time::Duration;

use ares_account::{Failure, run};
use common::{Service, mac, session, user};
use tempfile::tempdir;

#[test]
fn runs_until_the_app_stops_and_tries_again_when_asked() {
    let (service, dir) = (Service::start(), tempdir().unwrap());
    let (session, _) = session(&service, dir.path());
    let (wake, woken) = channel();
    let (report, reports) = channel();
    let limit = Duration::from_secs(20);
    std::thread::scope(|scope| {
        let session = &session;
        scope.spawn(move || {
            let report = |failure: Option<&Failure>| {
                let _ = report.send(failure.map(ToString::to_string));
            };
            run(session, &woken, &|| {}, &report);
        });
        session.register(&user(), &mac()).unwrap();
        wake.send(()).unwrap();
        assert_eq!(reports.recv_timeout(limit).unwrap(), None);
        service.change(|answers| answers.is_down = true);
        wake.send(()).unwrap();
        let failure = loop {
            if let Some(failure) = reports.recv_timeout(limit).unwrap() {
                break failure;
            }
        };
        assert!(failure.contains("503"), "{failure}");
        service.change(|answers| answers.is_down = false);
        wake.send(()).unwrap();
        while reports.recv_timeout(limit).unwrap().is_some() {}
        drop(wake);
    });
}
