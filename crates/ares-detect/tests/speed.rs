use std::time::{Duration, Instant};

const MEGABYTE: usize = 1024 * 1024;
const LIMIT: Duration = Duration::from_millis(50);

fn best_of_five(text: &str) -> Duration {
    let runs = (0..5).map(|_| {
        let start = Instant::now();
        assert!(ares_detect::locate(text).is_empty());
        start.elapsed()
    });
    runs.min().unwrap_or_default()
}

#[test]
#[ignore = "only meaningful in a release build"]
fn searches_a_megabyte_in_time() {
    let log = "2025-12-25 INFO request 550e8400-e29b-41d4-a716-446655440000 took 12.5ms\n";
    let code = "const token = await getToken(user, options); // see https://docs.rs/regex\n";
    for line in [log, code] {
        let elapsed = best_of_five(&line.repeat(MEGABYTE / line.len()));
        println!("{elapsed:?} for {line}");
        assert!(elapsed < LIMIT, "{elapsed:?}");
    }
}
