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
    mood: Mutex<Mood>,
}

#[derive(Default)]
struct Mood {
    /// None once it accepted something again.
    refused: Option<Instant>,
    /// When it was last asked for something while it refused.
    asked: Option<Instant>,
    /// When it last refused something else than a picture.
    account: Option<Instant>,
}

impl Server {
    fn mood(&self) -> std::sync::MutexGuard<'_, Mood> {
        self.mood.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Until `SPACING` after the last refusal and the last request. False when it accepts again.
    async fn spaced(&self) -> bool {
        loop {
            let at = {
                let mut mood = self.mood();
                let Some(refused) = mood.refused else { return false };
                let (at, now) = (mood.asked.map_or(refused, |asked| asked.max(refused)) + SPACING, Instant::now());
                if at <= now {
                    mood.asked = Some(now);
                    return true;
                }
                at
            };
            tokio::time::sleep_until(at).await;
        }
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
        server.mood().refused?;
        let turn = server.turn.clone().lock_owned().await;
        server.spaced().await.then_some(turn)
    }

    /// For a video, which waits for no answer to another request: only until none follows a refusal too closely.
    pub async fn spaced(&self, url: &Url) {
        if let Some(server) = self.find(url) {
            server.spaced().await;
        }
    }

    /// Until the server of `url` accepted something, or refused nothing but pictures for `pause`.
    pub async fn calm(&self, url: &Url, pause: Duration) {
        let Some(server) = self.find(url) else { return };
        loop {
            let left = match server.mood().account {
                Some(at) => pause.saturating_sub(at.elapsed()),
                None => return,
            };
            if left.is_zero() {
                return;
            }
            tokio::time::sleep(left.min(SPACING)).await;
        }
    }

    pub fn refused(&self, url: &Url) {
        self.refuses(url, |mood| mood.account = Some(Instant::now()));
    }

    pub fn refused_picture(&self, url: &Url) {
        self.refuses(url, |_| {});
    }

    fn refuses(&self, url: &Url, note: impl FnOnce(&mut Mood)) {
        let Some(host) = url.host_str() else { return };
        let server = self.0.lock().unwrap_or_else(|e| e.into_inner()).entry(host.into()).or_default().clone();
        let mut mood = server.mood();
        mood.refused = Some(Instant::now());
        note(&mut mood);
    }

    /// A request sent at `sent` was accepted, which says nothing about a refusal since.
    pub fn accepted(&self, url: &Url, sent: Instant) {
        if let Some(server) = self.find(url) {
            let mut mood = server.mood();
            if mood.refused.is_some_and(|refused| refused <= sent) {
                *mood = Mood::default();
            }
        }
    }

    /// A video opened. It counts only when it was asked for since the last refusal.
    pub fn opened(&self, url: &Url) {
        if let Some(server) = self.find(url) {
            let mut mood = server.mood();
            if mood.asked >= mood.refused {
                *mood = Mood::default();
            }
        }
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
        refusals.refused(&panel);
        assert!(refusals.turn(&other).await.is_none());

        let started = Instant::now();
        let ask = |refused| {
            let (refusals, port) = (&refusals, &port);
            async move {
                let turn = refusals.turn(port).await;
                if refused { refusals.refused(port) } else { refusals.accepted(port, Instant::now()) }
                (turn.is_some(), started.elapsed())
            }
        };
        let (first, second, third) = tokio::join!(ask(true), ask(false), ask(false));
        assert!(first.0 && first.1 >= SPACING - Duration::from_millis(5));
        assert!(second.0 && second.1 >= SPACING * 2 - Duration::from_millis(5), "{second:?}");
        assert!(!third.0 && third.1 < SPACING * 3, "the server accepts again: no more waiting");
    }

    #[tokio::test]
    async fn an_answer_to_an_earlier_request_does_not_undo_a_refusal() {
        let (refusals, panel) = (Refusals::default(), Url::parse("http://panel.test/a").unwrap());
        let sent = Instant::now();
        tokio::time::sleep(Duration::from_millis(5)).await;
        refusals.refused(&panel);
        refusals.accepted(&panel, sent);
        assert!(refusals.turn(&panel).await.is_some());
    }

    #[tokio::test]
    async fn videos_are_spaced_without_waiting_for_an_answer() {
        let (refusals, panel) = (Refusals::default(), Url::parse("http://panel.test/a").unwrap());
        refusals.refused(&panel);
        let _unanswered = refusals.turn(&panel).await;
        let started = Instant::now();
        let video = || {
            let (refusals, panel) = (&refusals, &panel);
            async move {
                refusals.spaced(panel).await;
                started.elapsed()
            }
        };
        let given_up = tokio::time::timeout(SPACING / 2, video());
        let mut times = tokio::time::timeout(SPACING * 5, async {
            let (first, second, given_up) = tokio::join!(video(), video(), given_up);
            assert!(given_up.is_err(), "one no longer wanted takes no turn");
            [first, second]
        }).await.unwrap();
        times.sort();
        assert!(times[0] >= SPACING - Duration::from_millis(5) && times[1] >= SPACING * 2 - Duration::from_millis(5), "{times:?}");
    }

    #[tokio::test]
    async fn a_video_that_opens_ends_the_spacing_unless_it_was_asked_for_before_the_refusal() {
        let (refusals, panel) = (Refusals::default(), Url::parse("http://panel.test/a").unwrap());
        refusals.refused(&panel);
        refusals.opened(&panel);
        let started = Instant::now();
        refusals.spaced(&panel).await;
        assert!(started.elapsed() >= SPACING - Duration::from_millis(5));
        refusals.opened(&panel);
        let started = Instant::now();
        refusals.spaced(&panel).await;
        assert!(started.elapsed() < SPACING / 2);
    }

    #[test]
    fn a_failing_server_is_not_a_refusing_one() {
        assert!([401, 403, 404, 429, 458, 509].into_iter().all(refuses));
        assert!([200, 302, 500, 503].into_iter().all(|status| !refuses(status)));
    }
}
