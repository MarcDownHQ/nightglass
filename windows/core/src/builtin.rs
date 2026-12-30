//! The providers shipped with the app: M3U, Xtream Codes and Stalker.

use std::sync::Arc;

use crate::provider::{BoxFuture, Config, ConfigExt, Field, FieldKind, Preset, Provider, ProviderInfo, Providers, LIVE_ONLY, REDUCED};
use crate::{Account, Catalog, CatalogProgress, Channel, Connections, Episode, Http, Info, M3uSource, Movie, Playback, Result, Series, StalkerClient, XtreamClient};

impl Providers {
    pub fn builtin(http: &Http) -> Self {
        let mut providers = Providers::default();
        for p in [M3u::provider(http), Xtream::provider(http), Stalker::provider(http)] {
            providers.add(p).expect("built-in ids are unique");
        }
        providers
    }
}

fn field(key: &str, label: &str, kind: FieldKind, required: bool, placeholder: Option<&str>) -> Field {
    Field { key: key.into(), label: label.into(), kind, required, placeholder: placeholder.map(Into::into), default: None }
}

struct M3u {
    info: ProviderInfo,
    http: Http,
}

impl M3u {
    fn provider(http: &Http) -> Arc<dyn Provider> {
        let info = ProviderInfo {
            id: "m3u".into(),
            name: "M3U".into(),
            fields: vec![
                field("url", "Playlist URL or file", FieldKind::Location, true, Some("https://… .m3u")),
                field("epg", "Guide URL (XMLTV, optional)", FieldKind::Location, false, Some("https://… .xml")),
            ],
            resolves_streams: false,
            presets: vec![Preset {
                label: "Use iptv-org France".into(),
                name: "iptv-org · France".into(),
                config: [
                    ("url".to_string(), "https://iptv-org.github.io/iptv/countries/fr.m3u".to_string()),
                    ("epg".to_string(), "https://xmltvfr.fr/xmltv/xmltv.xml".to_string()),
                ]
                .into(),
            }],
        };
        Arc::new(M3u { info, http: http.clone() })
    }
}

impl Provider for M3u {
    fn info(&self) -> &ProviderInfo {
        &self.info
    }

    fn catalog<'a>(&'a self, config: &'a Config) -> BoxFuture<'a, Result<Catalog>> {
        Box::pin(async move { M3uSource::new(config.url("url")?, config.optional_url("epg")?, self.http.named(config)).catalog().await })
    }

    fn recall(&self, config: &Config, _account: Option<&Account>) {
        if let Ok(url) = config.url("url") {
            self.http.named(config).home(&url);
        }
    }
}

struct Xtream {
    info: ProviderInfo,
    http: Http,
}

impl Xtream {
    fn provider(http: &Http) -> Arc<dyn Provider> {
        let info = ProviderInfo {
            id: "xtream".into(),
            name: "Xtream".into(),
            fields: vec![
                field("server", "Server", FieldKind::Url, true, Some("http://provider:8080")),
                field("username", "Username", FieldKind::Text, true, None),
                field("password", "Password", FieldKind::Secret, true, None),
            ],
            resolves_streams: false,
            presets: Vec::new(),
        };
        Arc::new(Xtream { info, http: http.clone() })
    }

    fn client(&self, config: &Config) -> Result<XtreamClient> {
        let mut client = XtreamClient::new(config.url("server")?, config.text("username")?, config.text("password")?, self.http.named(config));
        if let Some(on) = config.get(REDUCED) {
            client.reduced = on == "true";
        }
        client.live_only = config.get(LIVE_ONLY).is_some_and(|on| on == "true");
        Ok(client)
    }
}

impl Provider for Xtream {
    fn info(&self) -> &ProviderInfo {
        &self.info
    }

    fn catalog<'a>(&'a self, config: &'a Config) -> BoxFuture<'a, Result<Catalog>> {
        Box::pin(async move { self.client(config)?.catalog().await })
    }

    fn catalog_with_progress<'a>(&'a self, config: &'a Config, report: &'a (dyn Fn(CatalogProgress) + Sync)) -> BoxFuture<'a, Result<Catalog>> {
        Box::pin(async move { self.client(config)?.catalog_with_progress(Some(report)).await })
    }

    fn catchup_url<'a>(&'a self, config: &'a Config, channel: &'a Channel, start: i64, end: i64) -> BoxFuture<'a, Result<Playback>> {
        Box::pin(async move { Ok(self.client(config)?.catchup_url(channel, start, end).await?.into()) })
    }

    fn episodes<'a>(&'a self, config: &'a Config, series: &'a Series) -> BoxFuture<'a, Result<Vec<Episode>>> {
        Box::pin(async move { self.client(config)?.episodes(series).await })
    }

    fn movie_info<'a>(&'a self, config: &'a Config, movie: &'a Movie) -> BoxFuture<'a, Result<Info>> {
        Box::pin(async move { self.client(config)?.movie_info(movie).await })
    }

    fn series_info<'a>(&'a self, config: &'a Config, series: &'a Series) -> BoxFuture<'a, Result<Info>> {
        Box::pin(async move { self.client(config)?.series_info(series).await })
    }

    fn recall(&self, config: &Config, account: Option<&Account>) {
        if let Ok(client) = self.client(config) {
            client.recall(account);
        }
    }

    fn connections<'a>(&'a self, config: &'a Config) -> BoxFuture<'a, Result<Option<Connections>>> {
        Box::pin(async move { self.client(config)?.connections().await })
    }
}

struct Stalker {
    info: ProviderInfo,
    http: Http,
}

impl Stalker {
    fn provider(http: &Http) -> Arc<dyn Provider> {
        let mut mac = field("mac", "MAC address", FieldKind::Mac, true, Some("00:1A:79:XX:XX:XX"));
        mac.default = Some("00:1A:79:".into());
        let info = ProviderInfo {
            id: "stalker".into(),
            name: "Stalker".into(),
            fields: vec![field("portal", "Portal URL", FieldKind::Url, true, Some("http://portal/c/")), mac],
            resolves_streams: true,
            presets: Vec::new(),
        };
        Arc::new(Stalker { info, http: http.clone() })
    }

    fn client(&self, config: &Config) -> Result<StalkerClient> {
        Ok(StalkerClient::new(config.url("portal")?, config.text("mac")?, self.http.named(config)))
    }
}

impl Provider for Stalker {
    fn info(&self) -> &ProviderInfo {
        &self.info
    }

    fn catalog<'a>(&'a self, config: &'a Config) -> BoxFuture<'a, Result<Catalog>> {
        Box::pin(async move { self.client(config)?.catalog().await })
    }

    fn recall(&self, config: &Config, _account: Option<&Account>) {
        if let Ok(portal) = config.url("portal") {
            self.http.named(config).home(&portal);
        }
    }

    fn stream_url<'a>(&'a self, config: &'a Config, channel: &'a Channel) -> BoxFuture<'a, Result<Playback>> {
        Box::pin(async move { Ok(self.client(config)?.stream_url(channel).await?.into()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_the_three_protocols() {
        let ids: Vec<String> = Providers::builtin(&Http::new()).infos().into_iter().map(|i| i.id).collect();
        assert_eq!(ids, ["m3u", "xtream", "stalker"]);
    }

    #[tokio::test]
    async fn m3u_reads_its_config() {
        let path = std::env::temp_dir().join(format!("nightglass-builtin-{}.m3u", std::process::id()));
        std::fs::write(&path, "#EXTM3U\n#EXTINF:-1,One\nhttp://s.test/1\n").unwrap();
        let providers = Providers::builtin(&Http::new());
        let config: Config = [("url".to_string(), url::Url::from_file_path(&path).unwrap().to_string())].into();
        let catalog = providers.get("m3u").unwrap().catalog(&config).await.unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(catalog.channels.len(), 1);
    }

    #[tokio::test]
    async fn a_source_gives_the_name_it_was_told_to_and_can_leave_films_out() {
        use wiremock::{Mock, MockServer, ResponseTemplate, matchers::any};
        let s = MockServer::start().await;
        Mock::given(any()).respond_with(|r: &wiremock::Request| {
            let body = if r.url.query().is_some_and(|q| q.contains("action=")) { "[]" } else { r#"{"user_info":{"auth":1}}"# };
            ResponseTemplate::new(200).set_body_string(body)
        }).mount(&s).await;
        let http = Http::new();
        let providers = Providers::builtin(&http);
        let config = |fields: &[(&str, &str)]| -> Config {
            fields.iter().chain(&[(crate::AGENT, "Set-top/1.0")]).map(|(k, v)| (k.to_string(), v.to_string())).collect()
        };
        let asked = async || {
            let requests = s.received_requests().await.unwrap();
            s.reset().await;
            Mock::given(any()).respond_with(ResponseTemplate::new(200).set_body_string("[]")).mount(&s).await;
            requests.iter().map(|r| (r.url.to_string(), r.headers.get_all("user-agent").iter().map(|v| v.to_str().unwrap().to_string()).collect::<Vec<_>>())).collect::<Vec<_>>()
        };

        let xtream = config(&[("server", &s.uri()), ("username", "u"), ("password", "p"), (LIVE_ONLY, "true")]);
        assert!(providers.get("xtream").unwrap().catalog(&xtream).await.is_ok());
        let requests = asked().await;
        assert!(requests.len() == 3 && requests.iter().all(|(url, agents)| !url.contains("vod") && !url.contains("series") && agents == &["Set-top/1.0"]), "{requests:?}");

        let logo = url::Url::parse(&format!("{}/logo.png", s.uri())).unwrap();
        providers.get("xtream").unwrap().recall(&xtream, None);
        http.picture(&logo, 10).await.unwrap();
        providers.get("m3u").unwrap().catalog(&config(&[("url", &s.uri())])).await.unwrap();
        http.named(&xtream).to_disk(&logo).await.unwrap();
        assert!(asked().await.iter().all(|(_, agents)| agents == &["Set-top/1.0"]));

        let _ = providers.get("stalker").unwrap().catalog(&config(&[("portal", &s.uri()), ("mac", "00:1A:79:00:00:01")])).await;
        let requests = asked().await;
        assert!(!requests.is_empty() && requests.iter().all(|(_, agents)| agents.len() == 1 && agents[0].starts_with("MAG200")), "{requests:?}");

        let broken: Config = [(crate::AGENT.to_string(), "two\nlines".to_string())].into();
        http.named(&broken).to_disk(&logo).await.unwrap();
        assert_eq!(asked().await[0].1, [crate::USER_AGENT]);
    }

    #[tokio::test]
    async fn missing_setting_is_named() {
        let providers = Providers::builtin(&Http::new());
        let config: Config = [("server".to_string(), "http://x.test".to_string())].into();
        let err = providers.get("xtream").unwrap().catalog(&config).await.unwrap_err();
        assert_eq!(err, crate::IptvError::Setting("username".into()));
    }
}
