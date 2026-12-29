use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use futures_util::stream::{self, StreamExt};
use serde_json::{Map, Value};
use url::Url;

use crate::http::{Lane, double, int, objects, outcome, str, url};
use crate::xmltv::{civil_from_days, days_from_civil};
use crate::{Account, Catalog, CatalogProgress, Channel, Episode, Http, Info, IptvError, Movie, Result, Series};

/// Xtream Codes `player_api.php`.
pub struct XtreamClient {
    pub server: Url,
    pub username: String,
    pub password: String,
    /// Fewer live channels (see `KNOWN`): on by default on Android, off elsewhere; the app's setting overrides it.
    pub reduced: bool,
    http: Http,
}

/// Android keeps fewer live channels: French ones (`FR|`) whole, and of the US and Spain those of the platforms and sports
/// people know in France. A category is known when its name holds one of these (case ignored).
const KNOWN: [&str; 21] = [
    "NETFLIX", "AMAZON", "PRIME", "DISNEY", "APPLE", "CANAL", "HBO", "MAX", "PARAMOUNT", "CRUNCHYROLL", "DAZN", "UFC", "WWE", "MARVEL", "OCS",
    "SALTO", "TF1", "M6", "ARTE", "BEIN", "FRANCE",
];

fn is_known(name: &str) -> bool {
    let upper = name.to_uppercase();
    KNOWN.iter().any(|k| upper.contains(k))
}

/// Live categories are named "US| NEWS", "FR| CINÉMA", "AR| …": French, and the known ones of the US and Spain.
fn keep_live_category(name: &str) -> bool {
    !name.chars().any(is_arabic)
        && (name.starts_with("FR|") || ((name.starts_with("US|") || name.starts_with("ES|")) && is_known(name)))
}

fn is_arabic(c: char) -> bool {
    matches!(c, '\u{0600}'..='\u{06FF}' | '\u{0750}'..='\u{077F}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
}

fn imdb_id(row: &Map<String, Value>) -> Option<String> {
    ["imdb_id", "imdb"].iter().find_map(|key| {
        let value = row.get(*key)?.as_str()?.trim();
        let digits = value.strip_prefix("tt")?;
        ((7..=10).contains(&digits.len()) && digits.bytes().all(|c| c.is_ascii_digit())).then(|| value.to_owned())
    })
}

fn release_year(row: &Map<String, Value>) -> Option<i64> {
    ["year", "releaseDate", "releasedate", "release_date"].iter().find_map(|key| {
        let date = str(row.get(*key))?;
        let year = date.trim().split(['-', '/']).next()?;
        if year.len() != 4 { return None; }
        let year: i64 = year.parse().ok()?;
        (1800..=2100).contains(&year).then_some(year)
    })
}

fn rating(row: &Map<String, Value>) -> Option<f64> {
    double(row.get("rating")).filter(|r| *r > 0.0 && *r <= 10.0)
        .or_else(|| double(row.get("rating_5based")).filter(|r| *r > 0.0 && *r <= 5.0).map(|r| r * 2.0))
}

/// Panels spell the same fields differently (`plot` or `description`, `releasedate` or `releaseDate`…).
fn parse_info(info: Option<&Value>) -> Info {
    let field = |names: &[&str]| names.iter().find_map(|n| str(info.and_then(|i| i.get(*n))).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()));
    Info {
        plot: field(&["plot", "description"]),
        cast: field(&["cast", "actors"]),
        director: field(&["director"]),
        genre: field(&["genre"]),
        release: field(&["releasedate", "releaseDate", "release_date", "year"]),
        duration: field(&["duration", "episode_run_time"]),
        rating: info.and_then(Value::as_object).and_then(rating),
        trailer: field(&["youtube_trailer", "trailer"]),
        backdrop: url(info.and_then(|i| i.get("backdrop_path")).and_then(|b| b.as_array().and_then(|a| a.first()).or(Some(b)))),
    }
}

/// AVPlayer cannot open a raw transport stream, so iOS asks the panel for HLS.
const LIVE_FORMAT: &str = if cfg!(target_os = "ios") { "m3u8" } else { "ts" };

impl XtreamClient {
    pub fn new(server: Url, username: &str, password: &str, http: Http) -> Self {
        XtreamClient { server, username: username.to_string(), password: password.to_string(), reduced: cfg!(target_os = "android"), http }
    }

    /// `server` + path segments, each percent-encoded (usernames and passwords may hold anything).
    fn path(&self, segments: &[&str]) -> Url {
        let mut u = self.server.clone();
        if let Ok(mut path) = u.path_segments_mut() {
            path.pop_if_empty().extend(segments);
        }
        u
    }

    fn with_credentials(&self, file: &str) -> Url {
        let mut u = self.path(&[file]);
        u.query_pairs_mut().append_pair("username", &self.username).append_pair("password", &self.password);
        u
    }

    fn api(&self, action: Option<&str>, extra: &[(&str, &str)]) -> Url {
        let mut u = self.with_credentials("player_api.php");
        {
            let mut q = u.query_pairs_mut();
            if let Some(action) = action {
                q.append_pair("action", action);
            }
            for (k, v) in extra {
                q.append_pair(k, v);
            }
        }
        u
    }

    fn lane(&self) -> Arc<Lane> {
        self.http.lane(&self.with_credentials("player_api.php")).expect("the address has a username")
    }

    async fn get(&self, action: Option<&str>, extra: &[(&str, &str)]) -> Result<Value> {
        let lane = self.lane();
        let _turn = lane.enter().await;
        self.ask(action, extra).await
    }

    /// For the catalogue: what plays from the account goes first.
    async fn get_aside(&self, action: Option<&str>, extra: &[(&str, &str)]) -> Result<Value> {
        self.http.aside(&self.with_credentials("player_api.php"), || self.ask(action, extra)).await
    }

    async fn ask(&self, action: Option<&str>, extra: &[(&str, &str)]) -> Result<Value> {
        let answer = self.http.json(self.api(action, extra), &[]).await;
        outcome(action.unwrap_or("account"), &answer);
        answer
    }

    async fn series_page(&self, series: &Series) -> Result<Value> {
        let (action, id) = (Some("get_series_info"), [("series_id", series.id.as_str())]);
        self.lane().shared(self.api(action, &id), self.get(action, &id)).await
    }

    /// Empty sections come back as `[]`, `{}` or `null` depending on the panel.
    async fn list(&self, action: &str) -> Result<Vec<serde_json::Map<String, Value>>> {
        Ok(objects(self.get_aside(Some(action), &[]).await?))
    }

    /// In the order of the panel.
    async fn categories(&self, action: &str) -> Result<Vec<(String, String)>> {
        Ok(self
            .list(action)
            .await?
            .iter()
            .filter_map(|c| Some((str(c.get("category_id"))?, str(c.get("category_name"))?)))
            .collect())
    }

    fn media(&self, kind: &str, id: &str, ext: &str) -> Url {
        self.path(&[kind, &self.username, &self.password, &format!("{id}.{ext}")])
    }

    pub async fn authenticate(&self) -> Result<()> {
        self.account().await.map(|_| ())
    }

    /// Checks the credentials and reads the subscription: status, expiry, connections.
    pub async fn account(&self) -> Result<Account> {
        let root = self.get_aside(None, &[]).await?;
        let info = root.get("user_info");
        if int(info.and_then(|u| u.get("auth"))) != Some(1) {
            return Err(IptvError::AuthFailed);
        }
        let field = |name: &str| info.and_then(|u| u.get(name));
        self.lane().set_parallel(int(field("max_connections")) != Some(1));
        Ok(Account {
            status: str(field("status")),
            // "0", "" or null: never expires.
            expires: int(field("exp_date")).filter(|&t| t > 0),
            max_connections: int(field("max_connections")),
            active_connections: int(field("active_cons")),
            trial: int(field("is_trial")) == Some(1),
            message: str(field("message")).map(|m| m.trim().to_string()).filter(|m| !m.is_empty()),
        })
    }

    fn movie(&self, s: &serde_json::Map<String, Value>, group: Option<String>) -> Option<Movie> {
        let id = str(s.get("stream_id"))?;
        let ext = str(s.get("container_extension")).unwrap_or_else(|| "mp4".into());
        Some(Movie {
            added: int(s.get("added")),
            imdb_id: imdb_id(s),
            year: release_year(s),
            name: str(s.get("name"))?,
            group,
            poster: url(s.get("stream_icon")),
            stream: self.media("movie", &id, &ext).into(),
            rating: rating(s),
            plot: str(s.get("plot")),
            duration: None,
            available_until: None,
            protected: false,
            id: format!("xt-vod-{id}"),
        })
    }

    fn show(&self, s: &serde_json::Map<String, Value>, group: Option<String>) -> Option<Series> {
        Some(Series {
            added: int(s.get("added")),
            imdb_id: imdb_id(s),
            year: release_year(s),
            id: str(s.get("series_id"))?,
            name: str(s.get("name"))?,
            group,
            poster: url(s.get("cover")),
            rating: rating(s),
            plot: str(s.get("plot")),
        })
    }

    pub async fn catalog(&self) -> Result<Catalog> {
        self.catalog_with_progress(None).await
    }

    pub(crate) async fn catalog_with_progress(&self, report: Option<&(dyn Fn(CatalogProgress) + Sync)>) -> Result<Catalog> {
        self.load_catalog(cfg!(target_os = "android"), report).await
    }

    async fn live_catalog(&self) -> Result<Catalog> {
        let account = self.account().await?;
        let (lc, mut live) = tokio::try_join!(self.categories("get_live_categories"), self.list("get_live_streams"))?;
        let mut lc: HashMap<_, _> = lc.into_iter().collect();
        if self.reduced {
            lc.retain(|_, name| keep_live_category(name));
            live.retain(|s| {
                str(s.get("category_id")).is_some_and(|id| lc.contains_key(&id)) && !str(s.get("name")).is_some_and(|n| n.chars().any(is_arabic))
            });
        }
        let channels = live
            .into_iter()
            .filter_map(|s| {
                let id = str(s.get("stream_id"))?;
                Some(Channel {
                    name: str(s.get("name"))?,
                    number: int(s.get("num")),
                    group: str(s.get("category_id")).and_then(|id| lc.get(&id).cloned()),
                    logo: url(s.get("stream_icon")),
                    epg_id: str(s.get("epg_channel_id")),
                    stream: self.media("live", &id, LIVE_FORMAT),
                    headers: HashMap::new(),
                    // `tv_archive_duration` is in days; some panels leave it empty with replay on.
                    catchup_window: (int(s.get("tv_archive")) == Some(1)).then(|| int(s.get("tv_archive_duration")).unwrap_or(1).max(1).saturating_mul(86_400)),
                    protected: false,
                    id: format!("xt-live-{id}"),
                })
            })
            .collect();
        Ok(Catalog { channels, epg_url: Some(self.with_credentials("xmltv.php")), account: Some(account), ..Default::default() })
    }

    async fn load_catalog(&self, by_category: bool, report: Option<&(dyn Fn(CatalogProgress) + Sync)>) -> Result<Catalog> {
        let mut catalog = self.live_catalog().await?;
        if let Some(report) = report {
            report(CatalogProgress { live: Some(catalog.clone()), service: "Xtream".into(), completed: 0, total: 0, movies: 0, series: 0 });
        }

        let (vc, sc) = tokio::try_join!(self.categories("get_vod_categories"), self.categories("get_series_categories"))?;
        let names = |list: &[(String, String)]| list.iter().cloned().collect::<HashMap<_, _>>();
        let (vod_names, series_names) = (names(&vc), names(&sc));

        #[derive(Clone, Copy)]
        enum Section { Movies, Series }

        let mut jobs = Vec::new();
        for (section, categories) in [(Section::Movies, &vc), (Section::Series, &sc)] {
            if by_category {
                let mut seen = HashSet::new();
                jobs.extend(categories.iter().filter(|(id, _)| seen.insert(id)).map(|(id, _)| (section, Some(id.clone()))));
            } else {
                jobs.push((section, None));
            }
        }
        let total = jobs.len();
        let progress = |catalog: &Catalog, completed| {
            if let Some(report) = report {
                report(CatalogProgress {
                    live: None, service: "Xtream".into(), completed, total,
                    movies: catalog.movies.len(), series: catalog.series.len(),
                });
            }
        };
        progress(&catalog, 0);
        let mut batches = stream::iter(jobs).map(|(section, id)| async move {
            let action = match section {
                Section::Movies => "get_vod_streams",
                Section::Series => "get_series",
            };
            let rows = match &id {
                Some(id) => {
                    let extra = [("category_id", id.as_str())];
                    match self.get_aside(Some(action), &extra).await {
                        Err(IptvError::Network(_)) => self.get_aside(Some(action), &extra).await,
                        answer => answer,
                    }
                    .map(objects)
                }
                None => self.list(action).await,
            };
            (section, id, rows)
        }).buffered(if self.lane().parallel() { 6 } else { 1 }).enumerate();

        let mut last_error = None;
        let mut succeeded = false;
        let mut unreachable = 0;
        while let Some((index, (section, id, rows))) = batches.next().await {
            let categories = match section {
                Section::Movies => &vod_names,
                Section::Series => &series_names,
            };
            let category = id.as_ref().and_then(|id| categories.get(id));
            match rows {
                Ok(rows) => {
                    succeeded = true;
                    for row in rows {
                        let name = category.cloned().or_else(|| str(row.get("category_id")).and_then(|id| categories.get(&id).cloned()));
                        match section {
                            Section::Movies => catalog.movies.extend(self.movie(&row, name)),
                            Section::Series => catalog.series.extend(self.show(&row, name)),
                        }
                    }
                }
                Err(error) if by_category => {
                    // One category out of reach is its own problem. Two mean the connection is lost, and a partial
                    // catalogue would replace the complete one kept from last time. With one connection, neither is
                    // a provider that refuses asked for all the others.
                    let refused = !self.lane().parallel() && matches!(error, IptvError::Http(401 | 403 | 429 | 458 | 509));
                    unreachable += usize::from(refused || matches!(error, IptvError::Network(_)));
                    if unreachable > 1 {
                        return Err(error);
                    }
                    last_error = Some(error);
                }
                Err(error) => return Err(error),
            }
            progress(&catalog, index + 1);
        }
        if let Some(error) = last_error && !succeeded {
            return Err(error);
        }
        Ok(catalog)
    }

    /// `timeshift/<user>/<pass>/<minutes>/<YYYY-MM-DD:HH-MM>/<id>.ts`, with the start in the server's
    /// own clock: its offset from UTC is read from `server_info.time_now`.
    pub async fn catchup_url(&self, channel: &Channel, start: i64, end: i64) -> Result<Url> {
        let id = channel.id.strip_prefix("xt-live-").ok_or_else(|| IptvError::BadResponse("not an Xtream channel".into()))?;
        let root = self.get(None, &[]).await?;
        let server_now = str(root.get("server_info").and_then(|i| i.get("time_now"))).and_then(|t| parse_clock(&t));
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        Ok(self.timeshift(id, start, end, server_now.map_or(0, |s| offset(s, now))))
    }

    fn timeshift(&self, id: &str, start: i64, end: i64, offset: i64) -> Url {
        let minutes = ((end - start) as f64 / 60.0).ceil().max(1.0) as i64;
        let at = start + offset;
        let (y, m, d) = civil_from_days(at.div_euclid(86_400));
        let secs = at.rem_euclid(86_400);
        let stamp = format!("{y:04}-{m:02}-{d:02}:{:02}-{:02}", secs / 3600, secs / 60 % 60);
        self.path(&["timeshift", &self.username, &self.password, &minutes.to_string(), &stamp, &format!("{id}.{LIVE_FORMAT}")])
    }

    /// `get_vod_info`: plot, cast, director, genre, duration and trailer of a film.
    pub async fn movie_info(&self, movie: &Movie) -> Result<Info> {
        let id = movie.id.strip_prefix("xt-vod-").ok_or_else(|| IptvError::BadResponse("not an Xtream film".into()))?;
        let root = self.get(Some("get_vod_info"), &[("vod_id", id)]).await?;
        Ok(parse_info(root.get("info")))
    }

    /// The `info` block of `get_series_info`.
    pub async fn series_info(&self, series: &Series) -> Result<Info> {
        let root = self.series_page(series).await?;
        Ok(parse_info(root.get("info")))
    }

    pub async fn episodes(&self, series: &Series) -> Result<Vec<Episode>> {
        let info = self.series_page(series).await?;
        // `episodes` is a map keyed by season number on most panels, a list of lists on a few.
        let seasons: Vec<Value> = match info.get("episodes") {
            Some(Value::Object(by_season)) => {
                let mut s: Vec<_> = by_season.iter().collect();
                s.sort_by_key(|(k, _)| k.parse::<i64>().unwrap_or(0));
                s.into_iter().map(|(_, v)| v.clone()).collect()
            }
            Some(Value::Array(list)) => list.clone(),
            _ => Vec::new(),
        };
        Ok(seasons
            .into_iter()
            .flat_map(objects)
            .filter_map(|e| {
                let id = str(e.get("id"))?;
                let number = int(e.get("episode_num")).unwrap_or(0);
                let ext = str(e.get("container_extension")).unwrap_or_else(|| "mp4".into());
                Some(Episode {
                    title: str(e.get("title")).unwrap_or_else(|| format!("Episode {number}")),
                    season: Some(int(e.get("season")).unwrap_or(1)),
                    number: Some(number),
                    stream: self.media("series", &id, &ext).into(),
                    plot: str(e.get("info").and_then(|i| i.get("plot"))),
                    aired: None,
                    duration: None,
                    thumbnail: None,
                    available_until: None,
                    protected: false,
                    id,
                })
            })
            .collect())
    }
}

/// `2026-11-07 16:20:00` read as if it were UTC.
fn parse_clock(s: &str) -> Option<i64> {
    let n: Vec<i64> = s.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let [y, mo, d, h, mi, se] = n.get(..6)?.try_into().ok()?;
    Some(days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + se)
}

/// The server's clock minus UTC, to the quarter hour (time zones are whole quarters).
fn offset(server_clock: i64, now: i64) -> i64 {
    ((server_clock - now) as f64 / 900.0).round() as i64 * 900
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use wiremock::matchers::{path, query_param, query_param_is_missing};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    async fn server(auth: i32) -> MockServer {
        let s = MockServer::start().await;
        let routes = [
            (None, format!(r#"{{"user_info":{{"auth":{auth},"status":"Active","message":"Welcome to World 8K","exp_date":"1798761600","max_connections":"2","active_cons":"1","is_trial":"0"}},"server_info":{{}}}}"#)),
            (Some("get_live_categories"), r#"[{"category_id":"1","category_name":"News"}]"#.into()),
            (
                Some("get_live_streams"),
                r#"[{"num":1,"name":"Wire 24","stream_id":42,"stream_icon":"http://logo.test/w.png","epg_channel_id":"wire.fr","category_id":"1","tv_archive":1,"tv_archive_duration":"3"},{"name":"broken"}]"#.into(),
            ),
            (Some("get_vod_categories"), "[]".into()),
            (
                Some("get_vod_streams"),
                r#"[{"stream_id":"7","name":"Blade","category_id":null,"rating":"7.5","container_extension":"mkv","stream_icon":""}]"#.into(),
            ),
            (Some("get_series_categories"), "{}".into()),
            (Some("get_series"), "null".into()),
            (
                Some("get_series_info"),
                r#"{"episodes":{"2":[{"id":"902","episode_num":1,"title":"S2E1","season":2,"container_extension":"mp4"}],"1":[{"id":"901","episode_num":"1","title":"S1E1","season":1,"container_extension":"mkv","info":{"plot":"Pilot"}}]}}"#.into(),
            ),
        ];
        for (action, body) in routes {
            let mock = Mock::given(path("/player_api.php"));
            let mock = match action {
                Some(a) => mock.and(query_param("action", a)),
                None => mock.and(query_param_is_missing("action")),
            };
            mock.respond_with(ResponseTemplate::new(200).set_body_string(body)).mount(&s).await;
        }
        s
    }

    fn client(s: &MockServer, password: &str) -> XtreamClient {
        XtreamClient::new(Url::parse(&s.uri()).unwrap(), "u", password, Http::new())
    }

    #[test]
    fn a_small_list_keeps_french_and_known_channels() {
        for kept in ["FR| NEWS", "US| HBO MAX", "ES| DAZN"] {
            assert!(keep_live_category(kept), "{kept}");
        }
        for dropped in ["DK| DENMARK", "US| NEWS", "AR| BEIN", "FR| قنوات"] {
            assert!(!keep_live_category(dropped), "{dropped}");
        }
    }

    #[test]
    fn info_reads_the_fields_panels_spell_differently() {
        let info = serde_json::json!({
            "plot": " A heist. ", "cast": "A, B", "director": "", "genre": "Action", "releasedate": "2024-05-01",
            "duration": "01:52:10", "rating": "7.5", "youtube_trailer": "abc123", "backdrop_path": ["http://img.test/b.jpg"]
        });
        let i = parse_info(Some(&info));
        assert_eq!(i.plot.as_deref(), Some("A heist."));
        assert_eq!((i.director, i.genre.as_deref(), i.release.as_deref(), i.trailer.as_deref()), (None, Some("Action"), Some("2024-05-01"), Some("abc123")));
        assert_eq!(i.rating, Some(7.5));
        assert_eq!(i.backdrop.unwrap().as_str(), "http://img.test/b.jpg");
        assert_eq!(parse_info(None), Info::default());
    }

    #[test]
    fn titles_carry_valid_imdb_ids_years_and_ten_point_ratings() {
        let c = XtreamClient::new(Url::parse("https://panel.test/").unwrap(), "u", "p", Http::new());
        let film = serde_json::json!({
            "stream_id": 1, "name": "Film", "imdb_id": " tt1234567 ", "year": 2024,
            "rating": "0", "rating_5based": "3.75"
        });
        let movie = c.movie(film.as_object().unwrap(), None).unwrap();
        assert_eq!((movie.imdb_id.as_deref(), movie.year, movie.rating), (Some("tt1234567"), Some(2024), Some(7.5)));
        let show = serde_json::json!({
            "series_id": 2, "name": "Show", "imdb_id": "tt123", "imdb": "tt7654321",
            "releaseDate": "2018-06-07", "rating": "8.3", "rating_5based": 1
        });
        let series = c.show(show.as_object().unwrap(), None).unwrap();
        assert_eq!((series.imdb_id.as_deref(), series.year, series.rating), (Some("tt7654321"), Some(2018), Some(8.3)));
        assert_eq!(serde_json::to_value(series).unwrap()["imdbId"], "tt7654321");
        assert_eq!(serde_json::to_value(movie).unwrap()["imdbId"], "tt1234567");
    }

    #[test]
    fn rejects_provider_links_and_unknown_or_invalid_scores() {
        let invalid = serde_json::json!({
            "imdb_id": "https://example.test/title/tt1234567", "imdb": "tt1234567/", "tmdb": "tt7654321",
            "year": 0, "releasedate": "2021-10-12", "rating": "NaN", "rating_5based": 6
        });
        let row = invalid.as_object().unwrap();
        assert_eq!(imdb_id(row), None);
        assert_eq!(release_year(row), Some(2021));
        assert_eq!(rating(row), None);
        assert_eq!(release_year(&Map::new()), None);
        let old: Series = serde_json::from_str(r#"{"id":"s","name":"Show"}"#).unwrap();
        assert_eq!((old.imdb_id.as_deref(), old.year), (None, None));
        let stored = serde_json::to_value(old).unwrap();
        assert!(stored.get("imdbId").is_none() && stored.get("year").is_none());
    }

    #[tokio::test]
    async fn catalog() {
        let s = server(1).await;
        let cat = client(&s, "p").catalog().await.unwrap();
        assert_eq!(cat.channels.len(), 1);
        let ch = &cat.channels[0];
        assert_eq!((ch.name.as_str(), ch.group.as_deref(), ch.epg_id.as_deref(), ch.number), ("Wire 24", Some("News"), Some("wire.fr"), Some(1)));
        assert_eq!(ch.stream.as_str(), format!("{}/live/u/p/42.ts", s.uri()));
        assert_eq!(ch.catchup_window, Some(3 * 86_400), "Xtream counts replay in days");
        let movie = &cat.movies[0];
        assert_eq!(movie.stream, format!("{}/movie/u/p/7.mkv", s.uri()));
        assert_eq!(movie.rating, Some(7.5));
        assert_eq!(movie.poster, None);
        assert!(cat.series.is_empty());
        assert_eq!(cat.epg_url.unwrap().as_str(), format!("{}/xmltv.php?username=u&password=p", s.uri()));
        let account = cat.account.unwrap();
        assert_eq!(account.message.as_deref(), Some("Welcome to World 8K"));
        assert_eq!((account.status.as_deref(), account.expires, account.max_connections, account.active_connections), (Some("Active"), Some(1_798_761_600), Some(2), Some(1)));
    }

    #[tokio::test]
    async fn provider_publishes_live_before_requesting_vod() {
        use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
        let s = server(1).await;
        let started = Arc::new(AtomicBool::new(false));
        let flag = started.clone();
        Mock::given(query_param("action", "get_vod_categories"))
            .respond_with(move |_: &wiremock::Request| {
                flag.store(true, Ordering::SeqCst);
                ResponseTemplate::new(200).set_body_string("[]")
            })
            .with_priority(1)
            .mount(&s).await;
        let providers = crate::Providers::builtin(&Http::new());
        let provider = providers.get("xtream").unwrap();
        let config = [("server".into(), s.uri()), ("username".into(), "u".into()), ("password".into(), "p".into())].into();
        let updates = Mutex::new(Vec::new());
        let catalog = provider.catalog_with_progress(&config, &|update| {
            if let Some(live) = &update.live {
                assert!(!started.load(Ordering::SeqCst));
                assert_eq!(live.channels.len(), 1);
                assert!(live.account.is_some() && live.epg_url.is_some());
                assert!(live.movies.is_empty() && live.series.is_empty());
            }
            updates.lock().unwrap().push(update);
        }).await.unwrap();
        assert!(started.load(Ordering::SeqCst));
        let updates = updates.into_inner().unwrap();
        assert!(updates.first().is_some_and(|update| update.live.is_some()));
        assert_eq!(catalog.movies.len(), 1);
        assert_eq!(catalog.channels, updates[0].live.as_ref().unwrap().channels);
        let last = updates.last().unwrap();
        assert_eq!((last.completed, last.movies, last.series), (last.total, 1, 0));
    }

    #[tokio::test]
    async fn a_small_list_of_channels_keeps_every_title_and_tolerates_one_failed_category() {
        let s = server(1).await;
        for (action, body) in [
            ("get_live_categories", r#"[{"category_id":"7","category_name":"DK| NEWS"}]"#),
            ("get_vod_categories", r#"[{"category_id":"2","category_name":"NETFLIX"},{"category_id":"3","category_name":"FR - CANAL+"},{"category_id":"4","category_name":"DE - DISNEY"}]"#),
            ("get_series_categories", r#"[{"category_id":"5","category_name":"HBO"}]"#),
        ] {
            Mock::given(query_param("action", action)).respond_with(ResponseTemplate::new(200).set_body_string(body))
                .with_priority(1).mount(&s).await;
        }
        for (action, id, response) in [
            ("get_vod_streams", "2", ResponseTemplate::new(200).set_body_string(r#"[{"name":"Movie","stream_id":1},{"name":"NF - Our House","stream_id":2}]"#)),
            ("get_vod_streams", "4", ResponseTemplate::new(200).set_body_string(r#"[{"name":"DE - Film","stream_id":3}]"#)),
            ("get_vod_streams", "3", ResponseTemplate::new(502)),
            ("get_series", "5", ResponseTemplate::new(200).set_body_string(r#"[{"name":"Show","series_id":1}]"#)),
        ] {
            Mock::given(query_param("action", action)).and(query_param("category_id", id))
                .respond_with(response).with_priority(1).expect(1).mount(&s).await;
        }
        let mut c = client(&s, "p");
        c.reduced = true;
        let updates = std::sync::Mutex::new(Vec::new());
        let catalog = c.load_catalog(true, Some(&|update| updates.lock().unwrap().push(update))).await.unwrap();
        assert!(catalog.channels.is_empty());
        let mut names: Vec<_> = catalog.movies.iter().map(|m| (m.name.as_str(), m.group.as_deref())).collect();
        names.sort_unstable();
        assert_eq!(names, [("DE - Film", Some("DE - DISNEY")), ("Movie", Some("NETFLIX")), ("NF - Our House", Some("NETFLIX"))]);
        assert_eq!(catalog.series[0].group.as_deref(), Some("HBO"));
        let updates = updates.into_inner().unwrap();
        assert!(updates[0].live.is_some());
        assert!(updates[1..].iter().all(|u| u.live.is_none() && u.total == 4));
        assert_eq!(updates[1..].iter().map(|u| u.completed).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
        assert_eq!((updates[5].movies, updates[5].series), (3, 1));
    }

    #[tokio::test]
    async fn keeps_live_when_one_category_is_empty_and_another_fails() {
        let s = server(1).await;
        Mock::given(query_param("action", "get_vod_categories"))
            .respond_with(ResponseTemplate::new(200).set_body_string(r#"[{"category_id":"2","category_name":"NETFLIX"},{"category_id":"3","category_name":"HBO"}]"#))
            .with_priority(1).mount(&s).await;
        for (id, status) in [("2", 200), ("3", 503)] {
            Mock::given(query_param("action", "get_vod_streams")).and(query_param("category_id", id))
                .respond_with(ResponseTemplate::new(status).set_body_string("[]")).with_priority(1).expect(1).mount(&s).await;
        }
        let catalog = client(&s, "p").load_catalog(true, None).await.unwrap();
        assert_eq!(catalog.channels.len(), 1);
        assert!(catalog.movies.is_empty());
    }

    #[tokio::test]
    async fn categories_keep_the_panels_order_and_a_lost_connection_is_an_error() {
        let ids = 1..=9;
        let list = ids.clone().map(|id| format!(r#"{{"category_id":"{id}","category_name":"C{id}"}}"#)).collect::<Vec<_>>().join(",");
        for lost in 0..=2 {
            let s = server(1).await;
            Mock::given(query_param("action", "get_vod_categories"))
                .respond_with(ResponseTemplate::new(200).set_body_string(format!("[{list}]"))).with_priority(1).mount(&s).await;
            for id in ids.clone() {
                let answer = if id <= lost {
                    ResponseTemplate::new(302).insert_header("location", "http://127.0.0.1:1/")
                } else {
                    // The first ones answer last.
                    ResponseTemplate::new(200).set_delay(std::time::Duration::from_millis(90 - 10 * id)).set_body_string(format!(r#"[{{"name":"M{id}","stream_id":{id}}}]"#))
                };
                Mock::given(query_param("action", "get_vod_streams")).and(query_param("category_id", id.to_string()))
                    .respond_with(answer).with_priority(1).mount(&s).await;
            }
            let result = client(&s, "p").load_catalog(true, None).await;
            if lost == 2 {
                assert!(matches!(result, Err(IptvError::Network(_))));
            } else {
                let names: Vec<_> = result.unwrap().movies.into_iter().map(|m| m.name).collect();
                assert_eq!(names, (lost + 1..=9).map(|id| format!("M{id}")).collect::<Vec<_>>());
            }
        }
    }

    #[tokio::test]
    async fn stops_asking_for_categories_once_an_account_with_one_connection_is_refused() {
        for (max, asked) in [(1, 2), (3, 4)] {
            let s = server(1).await;
            Mock::given(query_param_is_missing("action"))
                .respond_with(ResponseTemplate::new(200).set_body_string(format!(r#"{{"user_info":{{"auth":1,"max_connections":{max}}}}}"#)))
                .with_priority(1).mount(&s).await;
            let list = (1..=4).map(|id| format!(r#"{{"category_id":"{id}","category_name":"C{id}"}}"#)).collect::<Vec<_>>().join(",");
            Mock::given(query_param("action", "get_vod_categories"))
                .respond_with(ResponseTemplate::new(200).set_body_string(format!("[{list}]"))).with_priority(1).mount(&s).await;
            Mock::given(query_param("action", "get_vod_streams"))
                .respond_with(ResponseTemplate::new(403)).with_priority(1).expect(asked).mount(&s).await;
            let result = client(&s, "p").load_catalog(true, None).await;
            assert_eq!(result, Err(IptvError::Http(403)));
        }
    }

    #[tokio::test]
    async fn returns_an_error_after_live_when_all_vod_requests_fail() {
        let s = server(1).await;
        Mock::given(query_param("action", "get_vod_categories"))
            .respond_with(ResponseTemplate::new(200).set_body_string(r#"[{"category_id":"2","category_name":"NETFLIX"}]"#))
            .with_priority(1).mount(&s).await;
        Mock::given(query_param("action", "get_vod_streams"))
            .respond_with(ResponseTemplate::new(503)).with_priority(1).mount(&s).await;
        for by_category in [true, false] {
            let ready = std::sync::Mutex::new(false);
            let result = client(&s, "p").load_catalog(by_category, Some(&|update| {
                if update.live.is_some() {
                    *ready.lock().unwrap() = true;
                }
            })).await;
            assert_eq!(result, Err(IptvError::Http(503)));
            assert!(ready.into_inner().unwrap());
        }
    }

    #[tokio::test]
    async fn rejects_bad_credentials() {
        let s = server(0).await;
        let result = client(&s, "bad").catalog_with_progress(Some(&|_| panic!("unauthenticated catalogue"))).await;
        assert_eq!(result, Err(IptvError::AuthFailed));
    }

    fn show() -> Series {
        Series { added: None, imdb_id: None, year: None, id: "5".into(), name: "Show".into(), group: None, poster: None, rating: None, plot: None }
    }

    #[tokio::test]
    async fn a_series_page_asks_once_even_when_refused() {
        for status in [200, 403] {
            let s = MockServer::start().await;
            Mock::given(query_param("action", "get_series_info"))
                .respond_with(ResponseTemplate::new(status).set_body_string(r#"{"info":{"plot":"A heist."}}"#).set_delay(Duration::from_millis(100)))
                .expect(1).mount(&s).await;
            let (http, show) = (Http::new(), show());
            let page = || XtreamClient::new(Url::parse(&s.uri()).unwrap(), "u", "p", http.clone());
            let (a, b) = (page(), page());
            let (episodes, info) = tokio::join!(a.episodes(&show), b.series_info(&show));
            if status == 200 {
                assert_eq!((episodes, info.unwrap().plot.as_deref()), (Ok(vec![]), Some("A heist.")));
            } else {
                assert_eq!((episodes, info), (Err(IptvError::Http(403)), Err(IptvError::Http(403))));
            }
        }
    }

    /// Answers each connection after a moment and tells how many were open at once.
    async fn panel(max: &'static str) -> (Url, Arc<std::sync::atomic::AtomicUsize>) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        let (open, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let seen = most.clone();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let (open, seen) = (open.clone(), seen.clone());
                tokio::spawn(async move {
                    let mut buf = vec![0; 4096];
                    let n = socket.read(&mut buf).await.unwrap_or(0);
                    let request = String::from_utf8_lossy(&buf[..n]).into_owned();
                    seen.fetch_max(open.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                    let body = if request.contains("_categories") {
                        r#"[{"category_id":"1","category_name":"NETFLIX"},{"category_id":"2","category_name":"HBO"},{"category_id":"3","category_name":"CANAL"}]"#.to_string()
                    } else if request.contains("action=") {
                        "[]".into()
                    } else {
                        format!(r#"{{"user_info":{{"auth":1,"max_connections":{max}}}}}"#)
                    };
                    // The guide takes long enough to be interrupted; it ends when the app hangs up.
                    let wait = if request.contains("xmltv.php") { 400 } else { 30 };
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_millis(wait)) => {}
                        _ = socket.read(&mut buf) => {}
                    }
                    open.fetch_sub(1, Ordering::SeqCst);
                    let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}", body.len()).as_bytes()).await;
                });
            }
        });
        (url, most)
    }

    #[tokio::test]
    async fn an_account_with_one_connection_is_asked_one_thing_at_a_time() {
        use std::sync::atomic::Ordering;
        for (max, limited) in [("\"1\"", true), ("\"3\"", false), ("null", false)] {
            let (url, most) = panel(max).await;
            let http = Http::new();
            let c = XtreamClient::new(url, "u", "p", http.clone());
            let show = show();
            let (catalog, episodes) = tokio::join!(c.load_catalog(true, None), c.episodes(&show));
            assert_eq!((catalog.unwrap().account.unwrap().max_connections == Some(1), episodes), (limited, Ok(vec![])));
            assert_eq!(most.load(Ordering::SeqCst) == 1, limited, "{max}");
        }
    }

    #[tokio::test]
    async fn an_account_connection_is_used_again_then_closed_soon_after() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
        // Keeps its one connection open, as a panel does, and counts the requests until the app hangs up.
        let served = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let (mut buf, mut requests) = (vec![0; 4096], 0);
            while socket.read(&mut buf).await.unwrap_or(0) > 0 {
                requests += 1;
                let body = r#"{"user_info":{"auth":1,"max_connections":"1"}}"#;
                socket.write_all(format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
            }
            requests
        });
        let c = XtreamClient::new(url, "u", "p", Http::new());
        c.account().await.unwrap();
        c.account().await.unwrap();
        assert_eq!(tokio::time::timeout(Duration::from_secs(5), served).await.expect("still open").unwrap(), 2);
    }

    #[tokio::test]
    async fn a_series_opened_during_the_guide_goes_first() {
        let (url, most) = panel("1").await;
        let http = Http::new();
        let c = XtreamClient::new(url, "u", "p", http.clone());
        c.account().await.unwrap();
        let guide = c.with_credentials("xmltv.php");
        let started = std::time::Instant::now();
        let show = show();
        let (file, waited) = tokio::join!(http.to_disk(&guide), async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            c.episodes(&show).await.unwrap();
            started.elapsed()
        });
        assert!(file.is_ok());
        assert!(waited < Duration::from_millis(400), "{waited:?}");
        assert_eq!(most.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn the_list_and_the_guide_wait_while_an_account_with_one_connection_plays() {
        use std::sync::atomic::Ordering;
        for (max, waits) in [("1", true), ("3", false)] {
            let (url, most) = panel(max).await;
            let http = Http::new();
            let c = XtreamClient::new(url, "u", "p/#", http.clone());
            c.account().await.unwrap();
            let (guide, film) = (c.with_credentials("xmltv.php"), c.media("movie", "7", "mkv"));
            let started = std::time::Instant::now();
            let (catalog, file, ()) = tokio::join!(c.load_catalog(true, None), http.to_disk(&guide), async {
                tokio::time::sleep(Duration::from_millis(45)).await;
                assert!(http.plays(Some(film)).await);
                most.store(0, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(700)).await;
                assert_eq!(most.load(Ordering::SeqCst) == 0, waits, "{max}");
                http.plays(None).await;
            });
            assert!(catalog.is_ok() && file.is_ok());
            assert_eq!(started.elapsed() > Duration::from_millis(1100), waits);
        }
    }

    #[tokio::test]
    async fn a_video_waits_for_a_request_on_its_way_and_yields_to_a_later_choice() {
        let (url, most) = panel("1").await;
        let http = Http::new();
        let c = XtreamClient::new(url, "u", "p", http.clone());
        c.account().await.unwrap();
        let (film, show) = (c.media("movie", "7", "mkv"), show());
        let (episodes, opened, ()) = tokio::join!(c.episodes(&show), async {
            tokio::time::sleep(Duration::from_millis(10)).await;
            let started = std::time::Instant::now();
            (http.plays(Some(film)).await, started.elapsed() > Duration::from_millis(10))
        }, async {
            tokio::time::sleep(Duration::from_millis(15)).await;
            http.plays(None).await;
        });
        assert!(episodes.is_ok());
        assert_eq!(opened, (false, true));
        assert_eq!(most.load(std::sync::atomic::Ordering::SeqCst), 1);
        // Another account's video holds nothing back.
        assert!(http.plays(Some(Url::parse("http://other.test/movie/u/p/7.mkv").unwrap())).await);
        tokio::time::timeout(Duration::from_secs(2), c.account()).await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn episodes_sorted_by_season() {
        let s = server(1).await;
        let eps = client(&s, "p").episodes(&show()).await.unwrap();
        assert_eq!(eps.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), ["S1E1", "S2E1"]);
        assert_eq!(eps[0].stream.as_str(), format!("{}/series/u/p/901.mkv", s.uri()));
        assert_eq!(eps[0].plot.as_deref(), Some("Pilot"));
        assert_eq!((eps[1].season, eps[1].number, eps[1].aired), (Some(2), Some(1), None));
    }

    #[test]
    fn timeshift_url_uses_the_server_clock() {
        let c = XtreamClient::new(Url::parse("http://panel.test/").unwrap(), "u", "p", Http::new());
        // 2026-11-07 19:00 UTC, 45 min, on a server one hour ahead.
        let start = days_from_civil(2026, 11, 7) * 86_400 + 19 * 3600;
        let url = c.timeshift("42", start, start + 45 * 60, 3600);
        assert_eq!(url.as_str(), "http://panel.test/timeshift/u/p/45/2026-11-07:20-00/42.ts");
        assert_eq!(offset(parse_clock("2026-11-07 20:00:07").unwrap(), start), 3600);
        assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
    }

    #[test]
    fn credentials_are_escaped_in_paths() {
        let c = XtreamClient::new(Url::parse("http://panel.test:8080/").unwrap(), "a b", "p/#?", Http::new());
        assert_eq!(c.media("live", "1", "ts").as_str(), "http://panel.test:8080/live/a%20b/p%2F%23%3F/1.ts");
    }
}
