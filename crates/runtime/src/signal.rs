//! Shutdown signals, kept listening for the whole run so a repeated signal is
//! still seen while the runtime drains.

use std::{fmt::Debug, future::Future, io};

#[cfg(unix)]
pub(crate) struct Signals(Vec<(SignalKind, tokio::signal::unix::Signal)>);

#[cfg(unix)]
use tokio::signal::unix::SignalKind;

#[cfg(unix)]
impl Signals {
    pub(crate) fn new() -> io::Result<Self> {
        [
            SignalKind::hangup(),
            SignalKind::interrupt(),
            SignalKind::quit(),
            SignalKind::terminate(),
        ]
        .into_iter()
        .map(|k| tokio::signal::unix::signal(k).map(|s| (k, s)))
        .collect::<io::Result<_>>()
        .map(Self)
    }

    /// The next signal, or `None` once the signal driver has shut down.
    pub(crate) async fn recv(&mut self) -> io::Result<Option<SignalKind>> {
        std::future::poll_fn(|cx| {
            for (kind, signal) in &mut self.0 {
                if let std::task::Poll::Ready(received) = signal.poll_recv(cx) {
                    return std::task::Poll::Ready(Ok(received.map(|()| *kind)));
                }
            }

            std::task::Poll::Pending
        })
        .await
    }
}

#[cfg(not(unix))]
pub(crate) struct Signals;

#[cfg(not(unix))]
pub(crate) struct CtrlC;

#[cfg(not(unix))]
impl Debug for CtrlC {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("^C") }
}

#[cfg(not(unix))]
impl Signals {
    #[allow(clippy::unnecessary_wraps)]
    pub(crate) fn new() -> io::Result<Self> { Ok(Self) }

    pub(crate) async fn recv(&mut self) -> io::Result<Option<CtrlC>> {
        tokio::signal::ctrl_c().await.map(|()| Some(CtrlC))
    }
}

/// Waits for `drain` unless `signal` reports a signal first. Returns whether
/// the drain finished.
pub(crate) async fn drain_unless_signalled<K: Debug>(
    drain: impl Future<Output = ()>,
    signal: impl Future<Output = io::Result<Option<K>>>,
) -> bool {
    tokio::select! {
        () = drain => true,
        Ok(Some(kind)) = signal => {
            tracing::warn!("{kind:?} received during shutdown; abandoning in-flight handlers");
            false
        },
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_signal_cuts_a_slow_drain_short() {
        let started = tokio::time::Instant::now();

        let finished = drain_unless_signalled(tokio::time::sleep(Duration::from_secs(30)), async {
            tokio::time::sleep(Duration::from_millis(10)).await;
            Ok(Some("SIGINT"))
        })
        .await;

        assert!(!finished);
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[tokio::test(start_paused = true)]
    async fn a_drain_without_a_signal_runs_to_the_end() {
        let finished = drain_unless_signalled(
            tokio::time::sleep(Duration::from_secs(30)),
            std::future::pending::<io::Result<Option<&str>>>(),
        )
        .await;

        assert!(finished);
    }

    /// A broken signal listener must not be read as a request to stop.
    #[tokio::test(start_paused = true)]
    async fn a_closed_signal_listener_does_not_cut_the_drain() {
        let finished = drain_unless_signalled(
            tokio::time::sleep(Duration::from_secs(30)),
            std::future::ready(Ok::<_, io::Error>(None::<&str>)),
        )
        .await;

        assert!(finished);
    }
}
