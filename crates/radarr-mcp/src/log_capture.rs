//! Startup log lines captured in memory, for tests of what the server logs.

use std::io::{self, Write};
use std::sync::{Arc, Mutex, PoisonError};

use tracing_subscriber::fmt::MakeWriter;

use crate::logging::{Logging, announce};

/// Log output kept in memory.
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl MakeWriter<'_> for Captured {
    type Writer = Self;

    fn make_writer(&self) -> Self {
        self.clone()
    }
}

/// What a server logging through `logging` writes when it starts.
pub(crate) fn startup_log(logging: Logging, read_only: bool) -> String {
    let captured = Captured::default();
    let (subscriber, invalid_level) = logging.subscriber(captured.clone());
    tracing::subscriber::with_default(subscriber, || {
        announce(invalid_level.as_deref(), read_only);
    });
    let bytes = captured.0.lock().unwrap_or_else(PoisonError::into_inner);
    String::from_utf8_lossy(&bytes).into_owned()
}
