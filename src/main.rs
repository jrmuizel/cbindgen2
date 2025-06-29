// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::env;

use clap::Parser;
use log::debug;
use tracing::{info, span, Level};
use tracing_subscriber::{fmt::format::FmtSpan, prelude::*, EnvFilter};

use cargo_modules::options::App;

fn main() -> anyhow::Result<()> {
    // Set up tracing subscriber for JSON-based logging.
    // The EnvFilter reads the log level from the environment variable RUST_LOG.
    // Example: RUST_LOG=info ./your_binary
    // You can also use more complex filters, e.g.:
    //   RUST_LOG=debug,crate_name=trace ./your_binary
    // See https://docs.rs/tracing-subscriber/latest/tracing_subscriber/filter/struct.EnvFilter.html
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .with_span_events(FmtSpan::FULL  )
                .json()
        )
        .with(EnvFilter::from_default_env())
        .init();

    info!("Starting cargo-modules application");

    let my_span = span!(Level::INFO, "my_span", answer = 42);
    {
        info!("before entering my_span");

        let _enter = my_span.enter();
        my_span.in_scope(|| {
            info!("This is inside my_span");
        });
        info!("so is this");
    }
    info!("Not in the span");
    let args: Vec<_> = env::args().collect();

    debug!("Arguments: {:?}", args);

    if env::var("NO_COLOR").is_ok() {
        tracing::debug!("Disabling color output");
        yansi::disable();
    }

    let app = App::parse();
    let command = app.sanitized_command();
    command.run()
}
