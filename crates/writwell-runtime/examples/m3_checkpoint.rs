// Separate test binary. The production CLI has no checkpoint controls.
use std::{path::PathBuf, sync::OnceLock};
use writwell_runtime::{Checkpoint, config::Config, serve_observed};

static BARRIER: OnceLock<(Checkpoint, PathBuf)> = OnceLock::new();

fn checkpoint(stage: Checkpoint) {
    let (expected, marker) = BARRIER.get().expect("test checkpoint initialized");
    if *expected == stage {
        std::fs::write(marker, b"ready").expect("announce test checkpoint");
        loop {
            std::thread::park();
        }
    }
}

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [config, stage, marker] = args.as_slice() else {
        panic!("expected config, stage and marker");
    };
    let expected = match stage.to_str() {
        Some("before-reservation") => Checkpoint::BeforeReservation,
        Some("reserved") => Checkpoint::ReservationCommitted,
        Some("attempted") => Checkpoint::AttemptCommitted,
        Some("recorded") => Checkpoint::OutcomeCommitted,
        Some("observed") => Checkpoint::OutcomeObserved,
        _ => panic!("unknown test checkpoint"),
    };
    BARRIER
        .set((expected, PathBuf::from(marker)))
        .expect("one test checkpoint");
    let config = Config::load(&PathBuf::from(config)).expect("load fixture configuration");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let result = runtime.block_on(serve_observed(
        config,
        tokio::io::BufReader::new(tokio::io::stdin()),
        tokio::io::stdout(),
        checkpoint,
    ));
    runtime.shutdown_background();
    result.expect("serve test fixture");
}
