use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Map, Value};
use url::Url;

use crate::http::{Errand, Lane, double, each_object, int, objects, outcome, str, url};
use crate::xmltv::{civil_from_days, days_from_civil};
use crate::{Account, Catalog, CatalogProgress, Channel, Connections, Episode, Http, Info, IptvError, Movie, Result, Series};

/// Makes a title of its row and category.
type Read<T> = fn(&XtreamClient, &Map<String, Value>, Option<String>) -> Option<T>;

/// Xtream Codes `player_api.php`.
#[derive(Clone)]
pub struct XtreamClient {
    pub server: Url,
    pub username: String,
    pub password: String,
    /// Fewer live channels (see `KNOWN`): on by default on Android, off elsewhere; the app's setting overrides it.
    pub reduced: bool,
    /// Films and series are not asked for.
    pub live_only: bool,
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

/// Whether the answer to a sign-in lets the account in.
fn judge(answer: &Value) -> Result<()> {
    let field = |name: &str| answer.get("user_info").and_then(|u| u.get(name));
    if int(field("auth")) != Some(1) {
        return Err(IptvError::AuthFailed);
    }
    // Panels name other states too, and an unknown one may well play.
    match str(field("status")) {
        Some(status) if ["expired", "banned", "disabled"].contains(&status.trim().to_lowercase().as_str()) => Err(IptvError::Inactive(status.trim().into())),
        _ => Ok(()),
    }
}

impl XtreamClient {
    pub fn new(server: Url, username: &str, password: &str, http: Http) -> Self {
        XtreamClient { server, username: username.to_string(), password: password.to_string(), reduced: cfg!(target_os = "android"), live_only: false, http }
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
    async fn get_aside(&self, action: Option<&str>) -> Result<Value> {
        let errand = if action.is_some() { Errand::List } else { Errand::SignIn };
        self.http.aside(&self.with_credentials("player_api.php"), errand, || self.ask(action, &[])).await
    }

    async fn ask(&self, action: Option<&str>, extra: &[(&str, &str)]) -> Result<Value> {
        // A panel can answer anything with the sign-in that failed.
        let refusal = |answer: &Value| if action.is_none() || answer.get("user_info").is_some_and(|u| u.get("auth").is_some()) { judge(answer) } else { Ok(()) };
        let answer = self.http.of_account(self.api(action, extra), refusal).await;
        outcome(action.unwrap_or("account"), &answer);
        answer
    }

    async fn series_page(&self, series: &Series) -> Result<Value> {
        let (action, id) = (Some("get_series_info"), [("series_id", series.id.as_str())]);
        self.lane().shared(self.api(action, &id), self.get(action, &id)).await
    }

    /// Empty sections come back as `[]`, `{}` or `null` depending on the panel.
    async fn list(&self, action: &str) -> Result<Vec<serde_json::Map<String, Value>>> {
        Ok(objects(self.get_aside(Some(action)).await?))
    }

    /// Every film or series, in one request: asked for each of its hundreds of categories, a provider may take the app for
    /// an attack. The list is kept on disk and read title by title, as a television cannot hold it.
    async fn titles<T: Send + 'static>(
        &self,
        action: &'static str,
        categories: HashMap<String, String>,
        read: Read<T>,
    ) -> Result<Vec<T>> {
        let url = self.api(Some(action), &[]);
        let ask = || {
            self.http.aside(&url, Errand::Titles, || async {
                let file = self.http.download(&url).await;
                outcome(action, &file);
                file
            })
        };
        let file = match ask().await {
            Err(IptvError::Network(_)) => ask().await,
            answer => answer,
        }?;
        let client = self.clone();
        tokio::task::spawn_blocking(move || {
            let open = || std::fs::File::open(&file.path).map_err(|e| IptvError::File(e.to_string()));
            let mut titles = Vec::new();
            each_object(std::io::BufReader::new(open()?), |row| {
                let group = str(row.get("category_id")).and_then(|id| categories.get(&id).cloned());
                titles.extend(read(&client, &row, group));
            })
            .map_err(|_| {
                let mut start = Vec::new();
                let _ = open().map(|file| std::io::Read::read_to_end(&mut std::io::Read::take(file, 120), &mut start));
                IptvError::BadResponse(String::from_utf8_lossy(&start).into_owned())
            })?;
            Ok(titles)
        })
        .await
        .map_err(|e| IptvError::BadResponse(e.to_string()))?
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

    /// How many videos the account plays right now, and how many it may, asked even while one opens. None when it does not say.
    pub async fn connections(&self) -> Result<Option<Connections>> {
        let account = self.get(None, &[]).await?;
        let field = |name: &str| int(account.get("user_info").and_then(|u| u.get(name)));
        Ok(field("active_cons").zip(field("max_connections").filter(|&max| max > 0)).map(|(active, max)| Connections { active, max }))
    }

    /// Not said: as good as one, since a second connection may get the viewer blocked. 0 is no limit.
    fn allows(&self, connections: Option<i64>) {
        self.lane().set_parallel(connections.is_some_and(|max| max != 1));
    }

    /// The account is known here from now on, as it last described itself.
    pub fn recall(&self, account: Option<&Account>) {
        self.lane();
        self.http.home(&self.server);
        if let Some(account) = account {
            self.allows(account.max_connections);
        }
    }

    /// Checks the credentials and reads the subscription: status, expiry, connections.
    pub async fn account(&self) -> Result<Account> {
        let root = self.get_aside(None).await?;
        let info = root.get("user_info");
        let field = |name: &str| info.and_then(|u| u.get(name));
        self.allows(int(field("max_connections")));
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

    /// `by_category`: titles in the order of the panel's categories, for a device that lists the categories as they come.
    async fn load_catalog(&self, by_category: bool, report: Option<&(dyn Fn(CatalogProgress) + Sync)>) -> Result<Catalog> {
        let mut catalog = self.live_catalog().await?;
        if let Some(report) = report {
            report(CatalogProgress { live: Some(catalog.clone()), service: "Xtream".into(), completed: 0, total: 0, movies: 0, series: 0 });
        }
        if self.live_only {
            return Ok(catalog);
        }

        let (vc, sc) = tokio::try_join!(self.categories("get_vod_categories"), self.categories("get_series_categories"))?;
        // Lists received, films and series.
        let received = std::sync::Mutex::new((0, 0, 0));
        let progress = |lists, films, shows| {
            let mut received = received.lock().unwrap_or_else(|e| e.into_inner());
            *received = (received.0 + lists, received.1 + films, received.2 + shows);
            if let Some(report) = report {
                let (completed, movies, series) = *received;
                report(CatalogProgress { live: None, service: "Xtream".into(), completed, total: 2, movies, series });
            }
        };
        progress(0, 0, 0);
        let names = |list: &[(String, String)]| list.iter().cloned().collect::<HashMap<_, _>>();
        // They take turns: a refused first list ends it before the second is asked for.
        let (mut movies, mut series) = tokio::try_join!(
            async {
                let list = self.titles("get_vod_streams", names(&vc), Self::movie).await?;
                progress(1, list.len(), 0);
                Ok(list)
            },
            async {
                let list = self.titles("get_series", names(&sc), Self::show).await?;
                progress(1, 0, list.len());
                Ok(list)
            }
        )?;
        if by_category {
            let order = |list: &[(String, String)]| list.iter().enumerate().rev().map(|(i, (_, name))| (name.clone(), i)).collect::<HashMap<_, _>>();
            let place = |order: &HashMap<String, usize>, group: &Option<String>| group.as_ref().and_then(|name| order.get(name).copied()).unwrap_or(usize::MAX);
            let (films, shows) = (order(&vc), order(&sc));
            movies.sort_by_key(|m| place(&films, &m.group));
            series.sort_by_key(|s| place(&shows, &s.group));
        }
        (catalog.movies, catalog.series) = (movies, series);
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

    /// Two categories of films and one of series, and what the two lists answer.
    async fn lists(max: u32, films: ResponseTemplate, series: ResponseTemplate, asked: [u64; 2]) -> MockServer {
        let s = server(1).await;
        Mock::given(query_param_is_missing("action"))
            .respond_with(ResponseTemplate::new(200).set_body_string(format!(r#"{{"user_info":{{"auth":1,"max_connections":{max}}}}}"#)))
            .with_priority(1).mount(&s).await;
        for (action, body) in [
            ("get_live_categories", r#"[{"category_id":"7","category_name":"DK| NEWS"}]"#),
            ("get_vod_categories", r#"[{"category_id":"2","category_name":"NETFLIX"},{"category_id":"4","category_name":"DE - DISNEY"}]"#),
            ("get_series_categories", r#"[{"category_id":"5","category_name":"HBO"}]"#),
        ] {
            Mock::given(query_param("action", action)).respond_with(ResponseTemplate::new(200).set_body_string(body))
                .with_priority(1).mount(&s).await;
        }
        for (action, answer, asked) in [("get_vod_streams", films, asked[0]), ("get_series", series, asked[1])] {
            Mock::given(query_param("action", action)).and(query_param_is_missing("category_id"))
                .respond_with(answer).with_priority(1).expect(asked).mount(&s).await;
        }
        s
    }

    fn ok(body: &str) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_string(body)
    }

    #[tokio::test]
    async fn a_small_list_of_channels_keeps_every_title_each_list_asked_once() {
        let films = r#"[{"name":"DE - Film","stream_id":3,"category_id":4},{"name":"Lost","stream_id":9,"category_id":"8"},
            {"name":"Movie","stream_id":1,"category_id":"2"},{"name":"NF - Our House","stream_id":2,"category_id":"2"}]"#;
        for (by_category, order) in [(true, ["Movie", "NF - Our House", "DE - Film", "Lost"]), (false, ["DE - Film", "Lost", "Movie", "NF - Our House"])] {
            let s = lists(1, ok(films), ok(r#"[{"name":"Show","series_id":1,"category_id":"5"}]"#), [1, 1]).await;
            let mut c = client(&s, "p");
            c.reduced = true;
            let updates = std::sync::Mutex::new(Vec::new());
            let catalog = c.load_catalog(by_category, Some(&|update| updates.lock().unwrap().push(update))).await.unwrap();
            assert!(catalog.channels.is_empty());
            assert_eq!(catalog.movies.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), order);
            let group = |name| catalog.movies.iter().find(|m| m.name == name).unwrap().group.as_deref();
            assert_eq!((group("DE - Film"), group("Movie"), group("Lost")), (Some("DE - DISNEY"), Some("NETFLIX"), None));
            assert_eq!(catalog.series[0].group.as_deref(), Some("HBO"));
            let updates = updates.into_inner().unwrap();
            assert!(updates[0].live.is_some());
            assert!(updates[1..].iter().all(|u| u.live.is_none() && u.total == 2));
            assert_eq!(updates[1..].iter().map(|u| u.completed).collect::<Vec<_>>(), [0, 1, 2]);
            assert_eq!((updates[3].movies, updates[3].series), (4, 1));
        }
    }

    #[tokio::test]
    async fn a_list_that_fails_is_an_error_after_live() {
        let lost = || ResponseTemplate::new(302).insert_header("location", "http://127.0.0.1:1/");
        for (films, series, asked, error) in [
            (ResponseTemplate::new(503), ok("[]"), [1, 0], Some(503)),
            (ok("[]"), ResponseTemplate::new(503), [1, 1], Some(503)),
            // Refused: the other list is not asked for.
            (ResponseTemplate::new(403), ok("[]"), [1, 0], Some(403)),
            // A lost connection is tried once more.
            (ok("[]"), lost(), [1, 2], None),
            (ok("[]"), ok("<html>"), [1, 1], None),
        ] {
            let s = lists(1, films, series, asked).await;
            let ready = std::sync::Mutex::new(false);
            let result = client(&s, "p").load_catalog(true, Some(&|update| *ready.lock().unwrap() |= update.live.is_some())).await;
            match error {
                Some(status) => assert_eq!(result, Err(IptvError::Http(status))),
                None => assert!(matches!(&result, Err(IptvError::Network(_))) || result == Err(IptvError::BadResponse("<html>".into())), "{result:?}"),
            }
            assert!(ready.into_inner().unwrap());
        }
    }

    #[tokio::test]
    async fn rejects_bad_credentials() {
        let s = server(0).await;
        let result = client(&s, "bad").catalog_with_progress(Some(&|_| panic!("unauthenticated catalogue"))).await;
        assert_eq!(result, Err(IptvError::AuthFailed));
    }

    #[tokio::test]
    async fn an_account_that_is_over_is_asked_for_nothing_more() {
        for (status, over) in [("Expired", true), ("banned", true), ("Disabled", true), ("Active", false), ("Trial", false), ("", false)] {
            let s = server(1).await;
            Mock::given(query_param_is_missing("action"))
                .respond_with(ok(&format!(r#"{{"user_info":{{"auth":1,"status":"{status}"}}}}"#)))
                .with_priority(1).mount(&s).await;
            let result = client(&s, "p").catalog().await;
            assert_eq!(result.is_err(), over, "{status}");
            if over {
                assert_eq!(result, Err(IptvError::Inactive(status.into())));
                assert_eq!(s.received_requests().await.unwrap().len(), 1);
            }
        }
    }

    #[tokio::test]
    async fn a_busy_server_says_how_long_to_wait() {
        for (after, error) in [
            ("120", IptvError::Later { status: 429, seconds: 120 }),
            ("9999999", IptvError::Later { status: 429, seconds: 86_400 }),
            ("Sun, 06 Nov 1994 08:49:37 GMT", IptvError::Later { status: 429, seconds: 0 }),
            ("soon", IptvError::Http(429)),
        ] {
            let s = MockServer::start().await;
            Mock::given(path("/player_api.php")).respond_with(ResponseTemplate::new(429).insert_header("retry-after", after)).mount(&s).await;
            assert_eq!(client(&s, "p").catalog().await, Err(error));
        }
    }

    /// A panel that blocks an address after refusals too close together, as those with flood protection do.
    #[tokio::test]
    async fn pages_opened_on_a_refused_account_never_send_a_burst() {
        for answer in [ResponseTemplate::new(403), ResponseTemplate::new(404), ResponseTemplate::new(200).set_body_string(r#"{"user_info":{"auth":0}}"#)] {
            let s = MockServer::start().await;
            let times = Arc::new(std::sync::Mutex::new(Vec::new()));
            let seen = times.clone();
            Mock::given(path("/player_api.php"))
                .respond_with(move |_: &wiremock::Request| {
                    seen.lock().unwrap().push(std::time::Instant::now());
                    answer.clone()
                })
                .mount(&s).await;
            let http = Http::new();
            let account = |user: &str| XtreamClient::new(Url::parse(&s.uri()).unwrap(), user, "p", http.clone());
            assert!(account("old").catalog().await.is_err());
            let movie = |id: u32| Movie { id: format!("xt-vod-{id}"), ..serde_json::from_str(r#"{"id":"","name":"","stream":""}"#).unwrap() };
            let (a, b, c) = (account("old"), account("older"), account("oldest"));
            let (first, second) = (movie(1), movie(2));
            let _ = tokio::join!(a.movie_info(&first), b.catalog(), c.movie_info(&second));
            let times = times.lock().unwrap();
            assert_eq!(times.len(), 4);
            let close = times.windows(2).filter(|pair| pair[1] - pair[0] < crate::refusals::SPACING - Duration::from_millis(5)).count();
            assert_eq!(close, 0, "{times:?}");
            let report = http.journal().report("");
            assert!(report.contains("4 requests") && report.contains("4 refused") && !report.contains("old"), "{report}");
        }
    }

    #[tokio::test]
    async fn a_refused_video_holds_back_the_next_one_of_its_account_only() {
        let s = server(1).await;
        let c = client(&s, "p");
        c.account().await.unwrap();
        let film = c.media("movie", "7", "mkv");
        let opens = async |url: &Url| {
            let started = std::time::Instant::now();
            assert!(c.http.plays(Some(url.clone())).await);
            started.elapsed()
        };
        let elsewhere = Url::parse(&format!("{}/a/dead/channel.ts", s.uri())).unwrap();
        c.http.video_refused(&elsewhere, 404);
        assert!(opens(&film).await < Duration::from_millis(100), "a dead link of a playlist is no refusal of an account");
        c.http.video_refused(&film, 500);
        assert!(opens(&film).await < Duration::from_millis(200));
        c.http.video_refused(&film, 403);
        assert!(opens(&film).await > Duration::from_millis(250));
        c.http.video_opened(&elsewhere);
        assert!(opens(&film).await > Duration::from_millis(250));
        c.http.video_opened(&film);
        assert!(opens(&film).await < Duration::from_millis(100), "zapping is quick again once a channel opened");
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
        panel_counting(max, |_| true).await
    }

    async fn panel_counting(max: &'static str, counts: fn(&str) -> bool) -> (Url, Arc<std::sync::atomic::AtomicUsize>) {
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
                    let one = usize::from(counts(&request));
                    seen.fetch_max(open.fetch_add(one, Ordering::SeqCst) + one, Ordering::SeqCst);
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
                    open.fetch_sub(one, Ordering::SeqCst);
                    let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}", body.len()).as_bytes()).await;
                });
            }
        });
        (url, most)
    }

    #[tokio::test]
    async fn an_account_with_one_connection_is_asked_one_thing_at_a_time() {
        use std::sync::atomic::Ordering;
        for (max, limited) in [("\"1\"", true), ("\"3\"", false), ("null", true), ("\"0\"", false)] {
            let (url, most) = panel(max).await;
            let http = Http::new();
            let c = XtreamClient::new(url, "u", "p", http.clone());
            let show = show();
            let (catalog, episodes) = tokio::join!(c.load_catalog(true, None), c.episodes(&show));
            assert_eq!((catalog.is_ok(), episodes), (true, Ok(vec![])));
            assert_eq!(most.load(Ordering::SeqCst) == 1, limited, "{max}");
        }
    }

    #[tokio::test]
    async fn lists_and_guides_of_a_server_come_one_at_a_time_whatever_its_accounts_allow() {
        use std::sync::atomic::Ordering;
        let (url, most) = panel_counting("\"3\"", |request| ["action=", "xmltv.php", ".m3u"].iter().any(|list| request.contains(list))).await;
        let http = Http::new();
        let account = |user: &str| XtreamClient::new(url.clone(), user, "p", http.clone());
        let (a, b) = (account("a"), account("b"));
        let playlist = crate::M3uSource::new(url.join("list.m3u").unwrap(), None, http.clone());
        let guides = [a.with_credentials("xmltv.php"), url.join("xmltv.php").unwrap()];
        let (first, second, third, guide, other) =
            tokio::join!(a.load_catalog(true, None), b.load_catalog(false, None), playlist.catalog(), http.to_disk(&guides[0]), http.to_disk(&guides[1]));
        assert!(first.is_ok() && second.is_ok() && third.is_ok() && guide.is_ok() && other.is_ok());
        assert_eq!(most.load(Ordering::SeqCst), 1);
        let report = http.journal().report("");
        assert!(report.contains("17 requests"), "no guide starts between two lists: {report}");
    }

    #[tokio::test]
    async fn a_new_source_signs_in_and_lists_its_channels_before_the_titles_another_waits_for() {
        let (url, _) = panel("\"3\"").await;
        let http = Http::new();
        let order = std::sync::Mutex::new(Vec::new());
        let asks = async |errand: Errand, name: &'static str| {
            let _turn = http.list_turn(&url, errand).await;
            order.lock().unwrap().push(name);
        };
        let films = http.list_turn(&url, Errand::Titles).await;
        let c = XtreamClient::new(url.clone(), "new", "p", http.clone());
        tokio::join!(asks(Errand::Titles, "series"), asks(Errand::List, "channels"), async {
            tokio::time::timeout(Duration::from_secs(5), c.account()).await.expect("no wait for a list").unwrap();
            drop(films);
        });
        assert_eq!(*order.lock().unwrap(), ["channels", "series"]);
    }

    #[tokio::test]
    async fn a_list_that_waited_for_another_source_still_leaves_its_account_a_moment_after_a_video() {
        let (url, _) = panel("\"1\"").await;
        for guide in [false, true] {
            let http = Http::new();
            let c = XtreamClient::new(url.clone(), "u", "p", http.clone());
            c.account().await.unwrap();
            let other = http.list_turn(&url, Errand::List).await;
            let address = c.with_credentials("xmltv.php");
            let ((), stopped) = tokio::join!(
                async {
                    if guide {
                        http.to_disk(&address).await.unwrap();
                    } else {
                        c.categories("get_live_categories").await.unwrap();
                    }
                },
                async {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    assert!(http.plays(Some(c.media("live", "1", "ts"))).await);
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    http.plays(None).await;
                    drop(other);
                    std::time::Instant::now()
                }
            );
            assert!(stopped.elapsed() > Duration::from_secs(2), "guide {guide}: {:?}", stopped.elapsed());
        }
    }

    #[tokio::test]
    async fn what_a_viewer_opens_does_not_wait_for_the_list_of_an_account_with_connections_left() {
        let (url, most) = panel("\"3\"").await;
        let http = Http::new();
        let c = XtreamClient::new(url, "u", "p", http.clone());
        c.account().await.unwrap();
        let (guide, show) = (c.with_credentials("xmltv.php"), show());
        let (file, waited) = tokio::join!(http.to_disk(&guide), async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            let started = std::time::Instant::now();
            c.episodes(&show).await.unwrap();
            started.elapsed()
        });
        assert!(file.is_ok() && waited < Duration::from_millis(200), "{waited:?}");
        assert_eq!(most.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert!(http.journal().report("").contains("3 requests"), "the guide goes on");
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
        let plays = async |after: u64, film: Url| {
            tokio::time::sleep(Duration::from_millis(after)).await;
            let started = std::time::Instant::now();
            (http.plays(Some(film)).await, started.elapsed())
        };
        let (episodes, first, second) = tokio::join!(c.episodes(&show), plays(10, film), plays(15, c.media("movie", "8", "mkv")));
        assert!(episodes.is_ok());
        assert!(!first.0 && first.1 < Duration::from_millis(30), "gives up at once: {first:?}");
        assert!(second.0 && second.1 > Duration::from_millis(10), "{second:?}");
        assert_eq!(most.load(std::sync::atomic::Ordering::SeqCst), 1);
        // Another account's video holds nothing back.
        assert!(http.plays(Some(Url::parse("http://other.test/movie/u/p/7.mkv").unwrap())).await);
        tokio::time::timeout(Duration::from_secs(2), c.account()).await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn only_the_last_channel_of_a_rapid_zapping_opens_and_not_at_once() {
        let s = server(1).await;
        let c = client(&s, "p");
        c.account().await.unwrap();
        c.lane().set_parallel(false);
        let channel = |n: usize| c.media("live", &n.to_string(), "ts");
        assert!(c.http.plays(Some(channel(0))).await);
        let zaps = (1..=5).map(|n| {
            let (http, url) = (c.http.clone(), channel(n));
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(n as u64 * 10)).await;
                (http.plays(Some(url)).await, std::time::Instant::now())
            })
        });
        let started = std::time::Instant::now();
        let mut opened = Vec::new();
        for zap in zaps.collect::<Vec<_>>() {
            opened.push(zap.await.unwrap());
        }
        assert_eq!(opened.iter().map(|(opens, _)| *opens).collect::<Vec<_>>(), [false, false, false, false, true]);
        assert!(opened[4].1 - started >= Duration::from_millis(105));
    }

    #[tokio::test]
    async fn a_stop_or_a_later_choice_wins_over_one_still_closing_the_video_before() {
        let s = server(1).await;
        let c = client(&s, "p");
        c.account().await.unwrap();
        c.lane().set_parallel(false);
        let channel = |n: usize| c.media("live", &n.to_string(), "ts");
        let stops = std::sync::atomic::AtomicUsize::new(0);
        let zap = async |after: u64, url: Url| {
            tokio::time::sleep(Duration::from_millis(after)).await;
            c.http.plays_in("main", Some(url), async {
                stops.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(100)).await;
            }).await.is_some()
        };
        assert!(zap(0, channel(0)).await);
        let (opens, ()) = tokio::join!(zap(0, channel(1)), async {
            tokio::time::sleep(Duration::from_millis(20)).await;
            c.http.stopped("main");
        });
        assert!(!opens, "stopped while the video before was closing");
        assert_eq!(stops.swap(0, std::sync::atomic::Ordering::SeqCst), 1);

        assert!(zap(0, channel(2)).await);
        c.http.stopped("main");
        tokio::time::sleep(Duration::from_millis(80)).await;
        let started = std::time::Instant::now();
        assert!(zap(0, channel(2)).await);
        assert!(started.elapsed() < Duration::from_millis(40), "what stopped a while ago is waited for no more");
        assert_eq!(stops.load(std::sync::atomic::Ordering::SeqCst), 0);

        let opening = c.http.plays_in("tile-1", Some(channel(2)), async {}).await.unwrap();
        assert!(opening.wanted());
        c.http.stopped("tile-1");
        assert!(!opening.wanted(), "stopped between its turn and its player");
        drop(opening);

        let elsewhere = Url::parse("http://other.test/live.ts").unwrap();
        assert_eq!(tokio::join!(zap(0, channel(3)), zap(20, elsewhere), zap(40, channel(4))), (false, false, true));
        assert_eq!(stops.load(std::sync::atomic::Ordering::SeqCst), 1);
        stops.store(0, std::sync::atomic::Ordering::SeqCst);
        c.lane().set_parallel(true);
        assert!(zap(0, channel(5)).await);
        assert_eq!(stops.load(std::sync::atomic::Ordering::SeqCst), 0, "several connections: nothing to close first");
    }

    #[tokio::test]
    async fn pictures_missing_on_a_provider_s_server_are_spaced_and_hold_nothing_else_back() {
        use crate::refusals::SPACING;
        let s = server(1).await;
        Mock::given(path("/logo.png")).respond_with(ResponseTemplate::new(200).set_body_bytes(vec![7; 100])).mount(&s).await;
        let c = client(&s, "p");
        c.account().await.unwrap();
        let picture = async |name: &str, limit: usize| c.http.picture(&Url::parse(&format!("{}/{name}.png", s.uri())).unwrap(), limit).await;
        let started = std::time::Instant::now();
        assert_eq!(picture("logo", 100).await.unwrap().len(), 100);
        assert!(matches!(picture("logo", 99).await, Err(IptvError::BadResponse(_))));
        assert!(matches!(picture("gone", 100).await, Err(IptvError::Http(404))));
        c.account().await.unwrap();
        assert!(started.elapsed() < SPACING, "an account is asked at once whatever pictures are missing");
        let (first, second) = tokio::join!(picture("gone", 100), picture("gone", 100));
        assert!(first.is_err() && second.is_err());
        assert!(started.elapsed() >= SPACING * 2 - Duration::from_millis(10));
        assert!(picture("logo", 100).await.is_ok());
        c.http.video_refused(&c.media("live", "1", "ts"), 403);
        assert!(tokio::time::timeout(SPACING, picture("logo", 100)).await.is_err(), "after a refusal, nothing but what matters");
        c.account().await.unwrap();
        assert!(tokio::time::timeout(SPACING * 2, picture("logo", 100)).await.unwrap().is_ok(), "the account is accepted again");
        let report = c.http.journal().report("");
        assert!(report.contains("picture") && !report.contains("gone"), "{report}");
    }

    #[tokio::test]
    async fn a_source_kept_from_an_earlier_launch_is_known_before_it_is_asked_for_anything() {
        use crate::refusals::SPACING;
        let s = MockServer::start().await;
        for name in ["/a.png", "/b.png", "/c.png"] {
            Mock::given(path(name)).respond_with(ResponseTemplate::new(403)).expect(1).mount(&s).await;
        }
        let c = client(&s, "p");
        let several = |max_connections| Account { status: None, expires: None, max_connections, active_connections: None, trial: false, message: None };
        c.recall(Some(&several(Some(3))));
        assert!(c.lane().parallel());
        c.recall(None);
        assert!(c.lane().parallel(), "nothing new about the account");
        c.recall(Some(&several(None)));
        assert!(!c.lane().parallel());
        let started = std::time::Instant::now();
        let picture = async |name: &str| c.http.picture(&Url::parse(&format!("{}/{name}.png", s.uri())).unwrap(), 10).await;
        let (a, b, c) = tokio::join!(picture("a"), picture("b"), picture("c"));
        assert!(a.is_err() && b.is_err() && c.is_err());
        assert!(started.elapsed() >= SPACING * 2 - Duration::from_millis(10), "each a while after the last one was refused, once");
    }

    #[tokio::test]
    async fn pictures_of_other_servers_are_asked_for_four_at_a_time() {
        let s = MockServer::start().await;
        Mock::given(wiremock::matchers::method("GET")).respond_with(ResponseTemplate::new(200).set_delay(Duration::from_millis(60))).mount(&s).await;
        let (http, url) = (Http::new(), Url::parse(&s.uri()).unwrap());
        let started = std::time::Instant::now();
        let asked: Vec<_> = (0..9).map(|_| tokio::spawn({ let (http, url) = (http.clone(), url.clone()); async move { http.picture(&url, 10).await } })).collect();
        for one in asked {
            one.await.unwrap().unwrap();
        }
        assert!(started.elapsed() >= Duration::from_millis(180));
    }

    #[tokio::test]
    async fn a_list_leaves_a_refused_video_the_time_to_be_asked_for_again() {
        let s = server(1).await;
        let c = client(&s, "p");
        c.account().await.unwrap();
        c.lane().set_parallel(false);
        let film = c.media("movie", "7", "mkv");
        assert!(c.http.plays(Some(film.clone())).await);
        c.http.video_refused(&film, 458);
        c.http.ended("main", |_| true);
        let (list, asked) = tokio::join!(async { c.account().await.map(|_| std::time::Instant::now()) }, async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            c.connections().await.map(|_| std::time::Instant::now())
        });
        assert!(asked.unwrap() < list.unwrap());
    }

    #[tokio::test]
    async fn a_tile_or_a_television_holds_the_list_back_until_it_stops() {
        let s = server(1).await;
        let c = client(&s, "p");
        c.account().await.unwrap();
        c.lane().set_parallel(false);
        let film = c.media("movie", "7", "mkv");
        assert!(c.http.plays_in("tile-1", Some(film.clone()), async {}).await.is_some());
        let waits = async || tokio::time::timeout(Duration::from_millis(150), c.account()).await.is_err();
        assert!(waits().await);
        c.http.ended("tile-1", |url| url.path().ends_with("8.mkv"));
        assert!(waits().await, "what ended is not what the tile was told to open since");
        c.http.stopped("main");
        assert!(waits().await);
        c.http.ended("tile-1", |url| *url == film);
        tokio::time::timeout(Duration::from_secs(5), c.account()).await.unwrap().unwrap();
    }

    #[tokio::test]
    async fn connections_are_asked_for_while_a_video_opens() {
        for (info, expected) in [
            (r#""auth":1,"active_cons":"1","max_connections":"1""#, Ok(Some(Connections { active: 1, max: 1 }))),
            (r#""auth":1,"active_cons":0,"max_connections":2"#, Ok(Some(Connections { active: 0, max: 2 }))),
            (r#""auth":1,"active_cons":"4","max_connections":"0""#, Ok(None)),
            (r#""auth":1,"max_connections":null"#, Ok(None)),
            (r#""auth":0"#, Err(IptvError::AuthFailed)),
        ] {
            let s = MockServer::start().await;
            Mock::given(wiremock::matchers::method("GET")).respond_with(ResponseTemplate::new(200).set_body_string(format!(r#"{{"user_info":{{{info}}}}}"#))).mount(&s).await;
            let c = client(&s, "p");
            c.lane();
            assert!(c.http.plays(Some(c.media("live", "1", "ts"))).await);
            assert_eq!(tokio::time::timeout(Duration::from_secs(5), c.connections()).await.unwrap(), expected);
        }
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
