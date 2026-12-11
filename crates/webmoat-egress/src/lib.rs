//! The egress listener is part of the webmoat process and the
//! container's only route out. Phase 1 binds the listener and holds
//! it; the Phase 2 protocol (source check, batch tag, host allowlist,
//! address vetting, CONNECT and absolute-form tunnels, operator
//! blocklist) lands with the egress work per spec 02 section 8.
//! Until then every accepted connection is closed without a response,
//! which is the deny outcome for a request with no active batch.

use std::io;
use tokio::net::TcpListener;
use tokio::sync::watch;

pub async fn bind(bind: &str) -> io::Result<TcpListener> {
    TcpListener::bind(bind).await
}

/// Accept and immediately close connections until shutdown flips.
pub async fn run_deny_loop(listener: TcpListener, mut shutdown: watch::Receiver<bool>) {
    loop {
        tokio::select! {
            _ = shutdown.changed() => {
                if *shutdown.borrow() {
                    break;
                }
            }
            accepted = listener.accept() => {
                match accepted {
                    Ok((stream, _peer)) => {
                        drop(stream);
                    }
                    Err(_) => {
                        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                    }
                }
            }
        }
    }
}
