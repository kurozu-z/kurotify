//! Current connectivity and an in-memory view of completed audio files.
use super::*;
use kurotify_core::cache::OfflineAudio;

#[derive(Default)]
pub struct Connectivity {
    offline: Option<Arc<OfflineAudio>>,
    pending: Option<std::sync::mpsc::Receiver<Option<OfflineAudio>>>,
    next: f64,
    failures: u8,
    error_serial: u64,
}

impl Connectivity {
    /// Update the probe schedule; a lone failure does not change availability.
    fn record_probe(&mut self, now: f64, failed: bool) -> bool {
        self.failures = if failed {
            self.failures.saturating_add(1)
        } else {
            0
        };
        self.next = now + match self.failures {
            0 => 10.,
            1 => 0.5,
            _ => 3.,
        };
        self.failures != 1
    }

    fn probe_due(&self, now: f64, error_serial: u64) -> bool {
        self.pending.is_none() && (now >= self.next || self.error_serial != error_serial)
    }
}

/// Refresh the displayed metadata after reconnect, without resetting audio or the queue.
fn refresh_tracklist_on_reconnect(route: &Route) -> bool {
    let uri = route.uri();
    uri == LIKED
        || (matches!(route, Route::Item(_, 0))
            && (uri.starts_with("spotify:album:") || uri.starts_with("spotify:playlist:")))
}

impl Desk {
    pub fn offline(&self) -> bool {
        self.connectivity.offline.is_some()
    }

    pub fn missing_offline(&self, t: &Track) -> bool {
        t.narration.is_none()
            && self
                .connectivity
                .offline
                .as_ref()
                .is_some_and(|i| i.missing(&t.uri))
    }

    pub fn offline_indicator(&self, ctx: &mut Context) {
        if self.connectivity.offline.is_none() {
            return;
        }
        let label = tr("You are offline");
        let width = ctx.measure(label, 13., Weight::Semibold).x + 30.;
        let badge = rect(ctx.screen.center().x - width * 0.5, 5., width, 28.);
        region(ctx, "offline-banner", badge, |ui| {
            on_color(ui, |ui| {
                ui.painter()
                    .fill(badge, Corner::Capsule, Color::hex(0x343436));
                center(ui, badge, label, 13., Weight::Semibold, Color::WHITE);
            });
        });
    }

    pub(crate) fn set_connectivity(&mut self, ctx: &mut Context, snapshot: Option<OfflineAudio>) {
        if self.connectivity.offline.as_deref() == snapshot.as_ref() {
            return;
        }
        let online = snapshot.is_none();
        self.connectivity.offline = snapshot.map(Arc::new);
        self.player
            .send(PlayerCommand::SetOffline(self.connectivity.offline.clone()));
        if online {
            self.jobs.api.reconnect();
            let route = self.route.clone();
            let retry = self.errors.contains_key(&route);
            self.errors.clear();
            if retry || self.loading.contains_key(&route) || refresh_tracklist_on_reconnect(&route) {
                self.reload(route);
            }
            ctx.toast(Some(Icon::Check), tr("Back online"));
        }
        ctx.request_repaint();
    }

    pub fn connectivity_tick(&mut self, ctx: &mut Context) {
        #[cfg(feature = "lab")]
        if lab::fixture::active() {
            return;
        }
        if cfg!(test) {
            return;
        }
        if let Some(rx) = &self.connectivity.pending {
            let result = match rx.try_recv() {
                Ok(value) => value,
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(_) => {
                    self.connectivity.pending = None;
                    self.connectivity.next = ctx.time + 3.;
                    return;
                }
            };
            self.connectivity.pending = None;
            if self.connectivity.record_probe(ctx.time, result.is_some()) {
                self.set_connectivity(ctx, result);
            }
        }
        let error = self.local.error_serial;
        if !self.connectivity.probe_due(ctx.time, error) {
            return;
        }
        self.connectivity.error_serial = error;
        let (tx, rx) = std::sync::mpsc::channel();
        self.connectivity.pending = Some(rx);
        let cache = self.audio_cache.clone();
        tokio::spawn(async move {
            // A fresh connection through the configured proxy. Any HTTP response,
            // including an auth error, means the network is reachable.
            let Ok(client) = kurotify_core::proxy::client_builder()
                .timeout(Duration::from_secs(3))
                .build()
            else {
                return;
            };
            let offline = client
                .head("https://api.spotify.com/")
                .send()
                .await
                .is_err();
            let snapshot = if offline {
                let Ok(index) = tokio::task::spawn_blocking(move || cache.offline_audio()).await
                else {
                    return;
                };
                Some(index)
            } else {
                None
            };
            let _ = tx.send(snapshot);
        });
    }
}
#[cfg(test)]
mod tests {
    use super::{refresh_tracklist_on_reconnect, Connectivity, Route, LIKED};

    #[test]
    fn connectivity_refreshes_current_tracklist_metadata_on_reconnect() {
        assert!(refresh_tracklist_on_reconnect(&Route::item(LIKED)));
        assert!(refresh_tracklist_on_reconnect(&Route::item("spotify:album:fixture")));
        assert!(refresh_tracklist_on_reconnect(&Route::item("spotify:playlist:fixture")));
        assert!(!refresh_tracklist_on_reconnect(&Route::item("spotify:artist:fixture")));
        assert!(!refresh_tracklist_on_reconnect(&Route::Settings));
        assert!(!refresh_tracklist_on_reconnect(&Route::Files));
    }

    #[test]
    fn connectivity_probe_debounces_loss_and_recovers() {
        let mut state = Connectivity::default();
        assert!(state.probe_due(0., 0));
        assert!(state.record_probe(0., false));
        assert!(!state.probe_due(9.99, 0));
        assert!(state.probe_due(10., 0));

        // A single lost response schedules a quick retry but does not mark the app offline.
        assert!(!state.record_probe(12., true));
        assert!(!state.probe_due(12.49, 0));
        assert!(state.probe_due(12.5, 0));

        // A second failure applies the offline snapshot and backs off the retries.
        assert!(state.record_probe(15.5, true));
        assert!(!state.probe_due(18.49, 0));
        assert!(state.probe_due(18.5, 0));
        assert!(state.record_probe(20., true));
        assert!(state.probe_due(23., 0));

        // A successful response applies the online state immediately and restores normal polling.
        assert!(state.record_probe(24., false));
        assert!(!state.probe_due(33.99, 0));
        assert!(state.probe_due(34., 0));

        // A fresh outage must again wait for confirmation.
        assert!(!state.record_probe(36., true));
        assert!(state.record_probe(36.5, false));
        assert!(!state.probe_due(46.49, 0));
        assert!(state.probe_due(46.5, 0));
    }

    #[test]
    fn connectivity_playback_error_rechecks_without_overlapping_probes() {
        let mut state = Connectivity::default();
        state.record_probe(1., false);
        assert!(!state.probe_due(2., 0));
        assert!(state.probe_due(2., 1));

        let (_tx, rx) = std::sync::mpsc::channel();
        state.pending = Some(rx);
        state.error_serial = 1;
        assert!(!state.probe_due(40., 2));

        state.pending = None;
        state.record_probe(40., false);
        assert!(!state.probe_due(40.1, 1));
        assert!(state.probe_due(40.1, 2));
    }
}
