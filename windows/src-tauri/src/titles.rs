//! On Android the films and series of each source stay on this side: a provider lists hundreds of thousands, more than
//! the page of a small device can hold. The page gets the first ones and the counts, then asks for what it shows.

use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};

use nightglass_core::{Catalog, Genre, Movie, Series};
use serde::{Deserialize, Serialize};
use tauri::State;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// The first titles of a list, for the shelves of Home.
const FIRST: usize = 60;
/// The titles added last, for Home too.
const NEWEST: usize = 12;

/// Whether the page is given its titles by pages. `NG_TITLES` turns it on in a debug build on a computer.
pub fn paged() -> bool {
    cfg!(target_os = "android") || (cfg!(debug_assertions) && std::env::var_os("NG_TITLES").is_some())
}

pub trait Title: Clone {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn group(&self) -> Option<&str>;
    fn rating(&self) -> Option<f64>;
    fn added(&self) -> i64;
    /// When it was added or, for a series, last changed.
    fn recent(&self) -> i64;
    fn year(&self) -> Option<i64>;
    fn genres(&self) -> &[Genre];
    fn country(&self) -> Option<&str>;
}

macro_rules! title {
    ($type:ty, $recent:expr) => {
        impl Title for $type {
            fn id(&self) -> &str {
                &self.id
            }
            fn name(&self) -> &str {
                &self.name
            }
            fn group(&self) -> Option<&str> {
                self.group.as_deref()
            }
            fn rating(&self) -> Option<f64> {
                self.rating.filter(|r| *r > 0.0 && *r <= 10.0)
            }
            fn added(&self) -> i64 {
                self.added.unwrap_or(0)
            }
            fn recent(&self) -> i64 {
                let recent: fn(&$type) -> Option<i64> = $recent;
                recent(self).unwrap_or(0)
            }
            fn year(&self) -> Option<i64> {
                self.year
            }
            fn genres(&self) -> &[Genre] {
                &self.genres
            }
            fn country(&self) -> Option<&str> {
                self.country.as_deref()
            }
        }
    };
}
title!(Movie, |x| x.added);
title!(Series, |x| x.updated.or(x.added));

/// Case and accents don't matter: "ete" finds "Été". The whole text at once, for the sigma that ends a Greek word.
fn fold(s: &str) -> String {
    s.nfd().filter(|c| !is_combining_mark(*c)).collect::<String>().to_lowercase()
}

/// A source's catalogue, and its names folded for the search.
pub struct Held {
    catalog: Catalog,
    movies: OnceLock<Vec<String>>,
    series: OnceLock<Vec<String>>,
}

impl Held {
    /// Panels list a title once per category it is in: only the first keeps its id.
    pub fn new(mut catalog: Catalog) -> Self {
        distinct(&mut catalog.movies);
        distinct(&mut catalog.series);
        Held { catalog, movies: OnceLock::new(), series: OnceLock::new() }
    }

    /// Folds the names ahead of the first search: it takes a television more than a second.
    pub fn fold_names(&self) {
        names(&self.catalog.movies, &self.movies);
        names(&self.catalog.series, &self.series);
    }

    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// What the page gets at once: everything but the titles, and of these the ones Home shows.
    pub fn shown(&self) -> Shown {
        let Catalog { channels, movies, series, epg_url, account, programmes } = &self.catalog;
        Shown {
            titles: Some(Counts { movies: groups(movies), series: groups(series) }),
            catalog: Catalog {
                channels: channels.clone(),
                movies: first(movies),
                series: first(series),
                epg_url: epg_url.clone(),
                account: account.clone(),
                programmes: programmes.clone(),
            },
        }
    }
}

fn names<'a, T: Title>(list: &[T], folded: &'a OnceLock<Vec<String>>) -> &'a [String] {
    folded.get_or_init(|| list.iter().map(|x| fold(x.name())).collect())
}

fn distinct<T: Title>(list: &mut Vec<T>) {
    let mut seen = HashSet::with_capacity(list.len());
    let keep: Vec<bool> = list.iter().map(|x| seen.insert(x.id())).collect();
    let mut keep = keep.into_iter();
    list.retain(|_| keep.next().unwrap_or(true));
}

fn first<T: Title>(list: &[T]) -> Vec<T> {
    let (first, rest) = list.split_at(FIRST.min(list.len()));
    let mut newest: Vec<&T> = rest.iter().filter(|x| x.added() > 0).collect();
    newest.sort_by_key(|x| Reverse(x.added()));
    first.iter().chain(newest.into_iter().take(NEWEST)).cloned().collect()
}

type Group = (Option<String>, usize);

/// The categories in the order they come, and how many titles each has.
fn groups<T: Title>(list: &[T]) -> Vec<Group> {
    let mut at: HashMap<Option<&str>, usize> = HashMap::new();
    let mut out: Vec<Group> = Vec::new();
    for x in list {
        let i = *at.entry(x.group()).or_insert_with(|| {
            out.push((x.group().map(str::to_owned), 0));
            out.len() - 1
        });
        out[i].1 += 1;
    }
    out
}

#[derive(Serialize)]
pub struct Counts {
    movies: Vec<Group>,
    series: Vec<Group>,
}

/// A catalogue as the page gets it. With `titles`, its films and series are only some of them.
#[derive(Serialize)]
pub struct Shown {
    #[serde(flatten)]
    catalog: Catalog,
    #[serde(skip_serializing_if = "Option::is_none")]
    titles: Option<Counts>,
}

impl From<Catalog> for Shown {
    fn from(catalog: Catalog) -> Self {
        Shown { catalog, titles: None }
    }
}

/// The catalogues held, by cache key.
#[derive(Default)]
pub struct Titles(Mutex<HashMap<String, Arc<Held>>>);

impl Titles {
    pub fn set(&self, key: String, held: Arc<Held>) {
        self.0.lock().unwrap().insert(key, held);
    }

    /// Last launch's: never over one that came from the source since.
    pub fn restore(&self, key: String, held: Arc<Held>) {
        self.0.lock().unwrap().entry(key).or_insert(held);
    }

    pub fn drop(&self, key: &str) {
        self.0.lock().unwrap().remove(key);
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Movies,
    Series,
}

#[derive(Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Order {
    #[default]
    Source,
    Recent,
    High,
    Low,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Query {
    /// Part of the name.
    text: String,
    /// The exact name.
    name: Option<String>,
    group: Option<String>,
    /// Categories behind the parental lock.
    skip: HashSet<String>,
    /// Only these.
    ids: Option<HashSet<String>>,
    genre: Option<Genre>,
    year: Option<i64>,
    country: Option<String>,
    /// Asks for the `Options` too.
    options: bool,
    /// Ratings the page looked up, by cache key and title ID: they win over the source's.
    scores: HashMap<String, f64>,
    order: Order,
    minimum: f64,
    offset: usize,
    limit: Option<usize>,
}

/// The genres, years and countries there are to pick from, whichever are picked now.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Options {
    genres: BTreeSet<Genre>,
    /// Latest first.
    years: BTreeSet<Reverse<i64>>,
    /// Those with the most titles first.
    countries: Vec<String>,
}

/// Some of the titles asked for, each with the position of its source in the request, and how many there are in all.
#[derive(Debug, PartialEq, Serialize)]
pub struct Page<T> {
    count: usize,
    list: Vec<(usize, T)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    options: Option<Options>,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum Found {
    Movies(Page<Movie>),
    Series(Page<Series>),
}

fn page<'a, T: Title + 'a>(sources: impl Iterator<Item = (usize, &'a str, &'a [T], &'a OnceLock<Vec<String>>)>, query: &Query) -> Page<T> {
    let text = fold(query.text.trim());
    let by_rating = matches!(query.order, Order::High | Order::Low);
    let rated = by_rating || query.minimum > 0.0;
    let mut options = Options::default();
    let mut countries: HashMap<&str, usize> = HashMap::new();
    let mut found: Vec<(usize, &T, Option<f64>)> = Vec::new();
    for (source, key, list, folded) in sources {
        let names = (!text.is_empty()).then(|| names(list, folded));
        for (i, x) in list.iter().enumerate() {
            if names.is_some_and(|names| !names[i].contains(&text))
                || query.name.as_deref().is_some_and(|name| x.name() != name)
                || query.group.as_deref().is_some_and(|group| x.group() != Some(group))
                || x.group().is_some_and(|group| query.skip.contains(group))
                || query.ids.as_ref().is_some_and(|ids| !ids.contains(x.id()))
            {
                continue;
            }
            if query.options {
                options.genres.extend(x.genres());
                options.years.extend(x.year().map(Reverse));
                if let Some(country) = x.country() {
                    *countries.entry(country).or_default() += 1;
                }
            }
            if query.genre.is_some_and(|genre| !x.genres().contains(&genre))
                || query.year.is_some_and(|year| x.year() != Some(year))
                || query.country.as_deref().is_some_and(|country| x.country() != Some(country))
            {
                continue;
            }
            let looked_up = || if query.scores.is_empty() { None } else { query.scores.get(&format!("{key}{}", x.id())).copied() };
            let rating = if rated { looked_up().or_else(|| x.rating()) } else { None };
            if query.minimum > 0.0 && rating.is_none_or(|r| r < query.minimum) {
                continue;
            }
            found.push((source, x, rating));
        }
    }
    if query.order == Order::Recent {
        found.sort_by_key(|(_, x, _)| Reverse(x.recent()));
    }
    if by_rating {
        // Titles without a rating come last either way.
        found.sort_by(|(_, _, a), (_, _, b)| match (a, b) {
            (Some(a), Some(b)) if query.order == Order::High => b.total_cmp(a),
            (Some(a), Some(b)) => a.total_cmp(b),
            (a, b) => a.is_none().cmp(&b.is_none()),
        });
    }
    let list = found.iter().skip(query.offset).take(query.limit.unwrap_or(usize::MAX)).map(|(source, x, _)| (*source, (*x).clone())).collect();
    let mut countries: Vec<_> = countries.into_iter().collect();
    countries.sort_unstable_by_key(|&(country, n)| (Reverse(n), country));
    options.countries = countries.into_iter().map(|(country, _)| country.to_owned()).collect();
    Page { count: found.len(), list, options: query.options.then_some(options) }
}

fn find(held: &[(usize, String, Arc<Held>)], kind: Kind, query: &Query) -> Found {
    match kind {
        Kind::Movies => Found::Movies(page(held.iter().map(|(i, key, h)| (*i, key.as_str(), h.catalog.movies.as_slice(), &h.movies)), query)),
        Kind::Series => Found::Series(page(held.iter().map(|(i, key, h)| (*i, key.as_str(), h.catalog.series.as_slice(), &h.series)), query)),
    }
}

/// The films or series of `sources` (cache keys) that `query` asks for.
#[tauri::command]
pub async fn titles(titles: State<'_, Titles>, sources: Vec<String>, kind: Kind, query: Query) -> Result<Found, String> {
    let held: Vec<_> = {
        let all = titles.0.lock().unwrap();
        sources.into_iter().enumerate().filter_map(|(i, key)| all.get(&key).cloned().map(|h| (i, key, h))).collect()
    };
    tauri::async_runtime::spawn_blocking(move || find(&held, kind, &query)).await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn movie(id: &str, name: &str, group: &str, rating: Option<f64>, added: i64) -> Movie {
        serde_json::from_value(serde_json::json!({ "id": id, "name": name, "group": group, "stream": "test:", "rating": rating, "added": added })).unwrap()
    }

    fn held(movies: Vec<Movie>) -> Arc<Held> {
        Arc::new(Held::new(Catalog { movies, ..Default::default() }))
    }

    fn ask(held: &[(usize, String, Arc<Held>)], query: serde_json::Value) -> (usize, Vec<String>) {
        let Found::Movies(page) = find(held, Kind::Movies, &serde_json::from_value(query).unwrap()) else { panic!("series") };
        (page.count, page.list.into_iter().map(|(source, m)| format!("{source}{}", m.id)).collect())
    }

    fn two_sources() -> Vec<(usize, String, Arc<Held>)> {
        vec![
            (0, "one".into(), held(vec![
                movie("a", "NF - Our House", "NETFLIX", Some(5.2), 0),
                movie("b", "Été", "FR", None, 0),
                movie("a", "NF - Our House", "NEW", Some(5.2), 0),
                movie("c", "Dune", "FR", Some(8.0), 0),
            ])),
            (2, "two".into(), held(vec![movie("a", "IT - OUR HOUSE", "IT", Some(9.0), 0)])),
        ]
    }

    #[test]
    fn finds_names_in_every_source_whatever_the_case_and_accents() {
        let all = two_sources();
        assert_eq!(ask(&all, serde_json::json!({ "text": " our house " })), (2, vec!["0a".into(), "2a".into()]));
        assert_eq!(ask(&all, serde_json::json!({ "name": "Dune" })), (1, vec!["0c".into()]));
        assert_eq!(ask(&all, serde_json::json!({ "text": "ETE" })), (1, vec!["0b".into()]));
        assert_eq!(ask(&all, serde_json::json!({ "text": "our house", "skip": ["NETFLIX"] })), (1, vec!["2a".into()]));
    }

    #[test]
    fn finds_a_name_typed_in_full_in_any_script() {
        let all = vec![(0, "one".into(), held(vec![movie("a", "Ο ΝΟΜΟΣ", "GR", None, 0), movie("b", "スーパーマン", "JP", None, 0), movie("c", "WALL·E", "EN", None, 0)]))];
        for (text, id) in [("νομος", "0a"), ("スーパーマン", "0b"), ("wall·e", "0c")] {
            assert_eq!(ask(&all, serde_json::json!({ "text": text })), (1, vec![id.into()]));
        }
    }

    #[test]
    fn gives_a_category_by_pages_and_says_how_many_there_are() {
        let all = two_sources();
        assert_eq!(ask(&all, serde_json::json!({ "limit": 2 })), (4, vec!["0a".into(), "0b".into()]));
        assert_eq!(ask(&all, serde_json::json!({ "limit": 2, "offset": 2 })), (4, vec!["0c".into(), "2a".into()]));
        assert_eq!(ask(&all, serde_json::json!({ "group": "FR", "offset": 1 })), (2, vec!["0c".into()]));
        assert_eq!(ask(&all, serde_json::json!({ "offset": 9 })), (4, vec![]));
        assert_eq!(ask(&all[..1], serde_json::json!({ "ids": ["c", "gone"] })), (1, vec!["0c".into()]));
    }

    #[test]
    fn sorts_by_the_ratings_looked_up_then_the_sources_and_leaves_the_unrated_last() {
        let all = two_sources();
        assert_eq!(ask(&all, serde_json::json!({ "order": "high" })).1, ["2a", "0c", "0a", "0b"]);
        assert_eq!(ask(&all, serde_json::json!({ "order": "low" })).1, ["0a", "0c", "2a", "0b"]);
        assert_eq!(ask(&all, serde_json::json!({ "order": "high", "scores": { "oneb": 9.5 } })).1, ["0b", "2a", "0c", "0a"]);
        assert_eq!(ask(&all, serde_json::json!({ "minimum": 8.0 })), (2, vec!["0c".into(), "2a".into()]));
    }

    #[test]
    fn filters_by_genre_year_and_country_and_says_what_there_is_to_pick() {
        let film = |id: &str, genres: &[&str], year: Option<i64>, country: Option<&str>, added: i64| -> Movie {
            serde_json::from_value(serde_json::json!({ "id": id, "name": id, "group": "G", "stream": "test:", "genres": genres, "year": year, "country": country, "added": added })).unwrap()
        };
        let all = vec![(0, "one".into(), held(vec![
            film("a", &["horror", "scifi"], Some(1999), Some("EN"), 5),
            film("b", &["horror"], Some(2024), Some("FR"), 9),
            film("c", &[], None, None, 0),
            film("d", &["action"], Some(2024), Some("FR"), 7),
        ]))];
        assert_eq!(ask(&all, serde_json::json!({ "genre": "horror" })), (2, vec!["0a".into(), "0b".into()]));
        assert_eq!(ask(&all, serde_json::json!({ "year": 2024, "country": "FR", "genre": null })).1, ["0b", "0d"]);
        assert_eq!(ask(&all, serde_json::json!({ "genre": "horror", "year": 2024 })).1, ["0b"]);
        assert_eq!(ask(&all, serde_json::json!({ "order": "recent" })).1, ["0b", "0d", "0a", "0c"]);
        let Found::Movies(page) = find(&all, Kind::Movies, &serde_json::from_value(serde_json::json!({ "options": true, "year": 1999 })).unwrap()) else { panic!("series") };
        assert_eq!(page.count, 1);
        assert_eq!(serde_json::to_value(page.options).unwrap(), serde_json::json!({ "genres": ["action", "horror", "scifi"], "years": [2024, 1999], "countries": ["FR", "EN"] }));
        let show: Series = serde_json::from_str(r#"{"id":"s","name":"S","added":1,"updated":8}"#).unwrap();
        assert_eq!(show.recent(), 8, "a new episode makes a series recent");
    }

    #[test]
    fn the_page_gets_the_first_titles_the_newest_and_the_counts() {
        let mut movies: Vec<Movie> = (0..200).map(|i| movie(&i.to_string(), "Film", if i < 150 { "A" } else { "B" }, None, 0)).collect();
        movies[180].added = Some(20);
        movies[190].added = Some(30);
        let shown = held(movies).shown();
        let ids: Vec<&str> = shown.catalog.movies.iter().map(|m| m.id.as_str()).collect();
        assert_eq!((ids.len(), ids[0], ids[FIRST - 1], &ids[FIRST..]), (FIRST + 2, "0", "59", &["190", "180"][..]));
        let json = serde_json::to_value(&shown).unwrap();
        assert_eq!(json["titles"], serde_json::json!({ "movies": [["A", 150], ["B", 50]], "series": [] }));
        assert!(serde_json::to_value(Shown::from(Catalog::default())).unwrap().get("titles").is_none());
    }

    #[test]
    fn a_catalogue_from_the_cache_never_replaces_a_newer_one() {
        let titles = Titles::default();
        let (new, old) = (held(vec![movie("new", "New", "A", None, 0)]), held(vec![]));
        titles.set("s".into(), new);
        titles.restore("s".into(), old.clone());
        assert_eq!(titles.0.lock().unwrap()["s"].catalog.movies.len(), 1);
        titles.drop("s");
        titles.restore("s".into(), old);
        assert_eq!(titles.0.lock().unwrap()["s"].catalog.movies.len(), 0);
    }
}
