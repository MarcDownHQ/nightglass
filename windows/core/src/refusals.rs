//! Which servers refused, so that no two refusals follow each other closely. Panels block a viewer's address after a run
//! of refused requests less than about two seconds apart, whichever part of the app sent them.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::OwnedMutexGuard;
use tokio::time::Instant;
use url::Url;

/// Between a refusal and the next request to the same server.
pub(crate) const SPACING: Duration = Duration::from_millis(if cfg!(test) { 300 } else { 3_000 });

/// Whether a panel can count `status` as a refusal. Many answer a wrong account with a 404.
pub fn refuses(status: u16) -> bool {
    matches!(status, 401 | 403 | 404 | 407 | 410 | 429 | 458 | 509)
}

#[derive(Default)]
struct Server {
    turn: Arc<tokio::sync::Mutex<()>>,
    /// None once it accepted something again.
    refused: Mutex<Option<Instant>>,
}

impl Server {
    fn refused(&self) -> Option<Instant> {
        *self.refused.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// By host: a panel listens on several ports.
#[derive(Default)]
pub(crate) struct Refusals(Mutex<HashMap<String, Arc<Server>>>);

impl Refusals {
    fn find(&self, url: &Url) -> Option<Arc<Server>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).get(url.host_str()?).cloned()
    }

    /// Waits until the server of `url` can be asked again. One request at a time while it refuses: each holds what this
    /// returns until it is answered. None for a server that refuses nothing.
    pub async fn turn(&self, url: &Url) -> Option<OwnedMutexGuard<()>> {
        let server = self.find(url)?;
        server.refused()?;
        let turn = server.turn.clone().lock_owned().await;
        // A video can be refused meanwhile, without a turn.
        loop {
            let at = server.refused()? + SPACING;
            if at <= Instant::now() {
                return Some(turn);
            }
            tokio::time::sleep_until(at).await;
        }
    }

    pub fn note(&self, url: &Url, refused: bool) {
        let server = if refused {
            let Some(host) = url.host_str() else { return };
            self.0.lock().unwrap_or_else(|e| e.into_inner()).entry(host.into()).or_default().clone()
        } else {
            let Some(server) = self.find(url) else { return };
            server
        };
        *server.refused.lock().unwrap_or_else(|e| e.into_inner()) = refused.then(Instant::now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn requests_to_a_server_that_refuses_are_spaced_until_it_accepts() {
        let refusals = Refusals::default();
        let at = |url: &str| Url::parse(url).unwrap();
        let (panel, port, other) = (at("http://panel.test/a"), at("http://panel.test:8080/b"), at("http://other.test/"));
        assert!(refusals.turn(&panel).await.is_none());
        refusals.note(&panel, true);
        assert!(refusals.turn(&other).await.is_none());

        let started = Instant::now();
        let ask = |refused| {
            let (refusals, port) = (&refusals, &port);
            async move {
                let turn = refusals.turn(port).await;
                refusals.note(port, refused);
                (turn.is_some(), started.elapsed())
            }
        };
        let (first, second, third) = tokio::join!(ask(true), ask(false), ask(false));
        assert!(first.0 && first.1 >= SPACING - Duration::from_millis(5));
        assert!(second.0 && second.1 >= SPACING * 2 - Duration::from_millis(5), "{second:?}");
        assert!(!third.0 && third.1 < SPACING * 3, "the server accepts again: no more waiting");
    }

    #[test]
    fn a_failing_server_is_not_a_refusing_one() {
        assert!([401, 403, 404, 429, 458, 509].into_iter().all(refuses));
        assert!([200, 302, 500, 503].into_iter().all(|status| !refuses(status)));
    }
}
