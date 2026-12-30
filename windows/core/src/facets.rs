//! What the lists of films and series can be filtered by. Providers seldom fill these fields, so the names tell the rest:
//! "FR - Dune (2021)", in "FR | SCIENCE-FICTION".

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Genre {
    Action,
    Adventure,
    Animation,
    Biography,
    Comedy,
    Crime,
    Documentary,
    Drama,
    Family,
    Fantasy,
    History,
    Horror,
    Music,
    Mystery,
    Reality,
    Romance,
    SciFi,
    Sport,
    Thriller,
    War,
    Western,
}

/// shortcut: English and French words only, add a language's when a provider that uses it turns up.
fn genre(word: &str) -> Option<Genre> {
    Some(match word {
        "action" => Genre::Action,
        "adventure" | "adventures" | "aventure" | "aventures" => Genre::Adventure,
        "animation" | "animations" | "anime" | "animes" | "animé" | "animés" => Genre::Animation,
        "biography" | "biographie" | "biopic" | "biopics" => Genre::Biography,
        "comedy" | "comedies" | "comedie" | "comédie" | "comédies" => Genre::Comedy,
        "crime" | "crimes" | "policier" | "policiers" => Genre::Crime,
        "documentary" | "documentaries" | "documentaire" | "documentaires" => Genre::Documentary,
        "drama" | "dramas" | "drame" | "drames" => Genre::Drama,
        "family" | "famille" | "familial" | "kids" | "enfant" | "enfants" | "jeunesse" => Genre::Family,
        "fantasy" | "fantastique" | "fantastiques" => Genre::Fantasy,
        "history" | "histoire" | "historique" | "historiques" => Genre::History,
        "horror" | "horreur" | "epouvante" | "épouvante" => Genre::Horror,
        "music" | "musical" | "musicals" | "musique" => Genre::Music,
        "mystery" | "mystere" | "mystère" => Genre::Mystery,
        "reality" | "réalité" | "téléréalité" | "telerealite" => Genre::Reality,
        "romance" | "romances" | "romantique" | "romantiques" => Genre::Romance,
        "sci" | "scifi" | "sf" | "science" => Genre::SciFi,
        "sport" | "sports" => Genre::Sport,
        "thriller" | "thrillers" => Genre::Thriller,
        "war" | "guerre" => Genre::War,
        "western" | "westerns" => Genre::Western,
        _ => return None,
    })
}

fn genres_in(text: &str) -> Vec<Genre> {
    let mut found: Vec<Genre> = text.to_lowercase().split(|c: char| !c.is_alphabetic()).filter_map(genre).collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// The genres the provider gives, or else those its category is named after.
pub fn genres(given: Option<&str>, group: Option<&str>) -> Vec<Genre> {
    [given, group].into_iter().flatten().map(genres_in).find(|found| !found.is_empty()).unwrap_or_default()
}

/// "Dune (2021) 4K", "Dune [2021]" or "Dune - 2021". A bare number is part of the title: "Blade Runner 2049".
pub fn year_in(name: &str) -> Option<i64> {
    let year = |text: &str| {
        let year = text.trim();
        (year.len() == 4 && year.bytes().all(|c| c.is_ascii_digit())).then(|| year.parse().ok()).flatten().filter(|y| (1880..=2100).contains(y))
    };
    name.rsplit(['(', '[']).find_map(|part| year(part.split_once([')', ']'])?.0)).or_else(|| year(name.rsplit_once(" - ")?.1))
}

/// Countries and languages, as the panels abbreviate them. A list, as services have such prefixes too: NF, AMZ.
const COUNTRIES: &[&str] = &[
    "AF", "AFR", "AL", "AM", "AR", "ARA", "ARB", "AT", "AU", "AZ", "BA", "BE", "BG", "BR", "CA", "CH", "CL", "CN", "CO", "CY", "CZ", "DE", "DEU",
    "DK", "DZ", "EE", "EG", "EN", "ENG", "ES", "ESP", "EXYU", "FI", "FR", "FRA", "GB", "GE", "GER", "GR", "HR", "HU", "IE", "IL", "IN", "IQ", "IR",
    "IS", "IT", "ITA", "JP", "KR", "KU", "KW", "LAT", "LB", "LT", "LU", "LV", "MA", "MK", "MT", "MX", "NL", "NLD", "NO", "NZ", "PE", "PH", "PK", "PL",
    "POL", "POR", "PT", "QA", "RO", "RS", "RU", "RUS", "SA", "SE", "SI", "SK", "SY", "TH", "TN", "TR", "TUR", "UA", "UK", "US", "USA", "VN", "ZA",
];

/// "FR | Dune", "|FR| Dune", "[FR] Dune", "FR - Dune". Not "IT: Chapter Two".
fn country_in(text: &str) -> Option<&str> {
    let text = text.trim_start().trim_start_matches(['|', '[', '(']).trim_start();
    let (code, rest) = text.split_at(text.find(|c: char| !c.is_ascii_uppercase())?);
    if !rest.starts_with(" - ") && !rest.trim_start().starts_with(['|', ']', ')']) {
        return None;
    }
    let code = if code == "GB" { "UK" } else { code };
    COUNTRIES.contains(&code).then_some(code)
}

/// The country or language a category is for, or else the one a title is named with.
pub fn country(name: &str, group: Option<&str>) -> Option<String> {
    group.and_then(country_in).or_else(|| country_in(name)).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_genres_in_english_and_french_and_falls_back_on_the_category() {
        assert_eq!(genres(Some("Sci-Fi & Fantasy, Drama"), None), [Genre::Drama, Genre::Fantasy, Genre::SciFi]);
        assert_eq!(genres(Some("Science-Fiction / COMÉDIE"), Some("FR | HORREUR")), [Genre::Comedy, Genre::SciFi]);
        for given in [None, Some(""), Some("N/A")] {
            assert_eq!(genres(given, Some("FR | ACTION / AVENTURE 4K")), [Genre::Action, Genre::Adventure]);
        }
        assert_eq!(genres(None, Some("NETFLIX WARNER")), []);
        assert_eq!(serde_json::to_value(Genre::SciFi).unwrap(), "scifi");
    }

    #[test]
    fn finds_a_year_set_apart_from_the_title() {
        for name in ["Dune (2021)", "FR - Dune [2021] 4K", "Dune (2021) (VOSTFR)", "Dune - 2021"] {
            assert_eq!(year_in(name), Some(2021), "{name}");
        }
        for name in ["Blade Runner 2049", "1917", "Film (1080)", "Film (12345)", "Film (Été", ""] {
            assert_eq!(year_in(name), None, "{name}");
        }
    }

    #[test]
    fn finds_the_country_of_a_category_before_the_one_of_a_title() {
        for (name, group, code) in [
            ("FR - Dune", None, Some("FR")),
            ("|GB| Dune", None, Some("UK")),
            ("[EN] Dune", Some("ACTION"), Some("EN")),
            ("IT - Chapter Two", Some("FR | HORREUR"), Some("FR")),
            ("IT: Chapter Two", None, None),
            ("NF - Our House", Some("NETFLIX"), None),
            ("FR", Some("|FR|"), Some("FR")),
            ("Été", Some(""), None),
        ] {
            assert_eq!(country(name, group).as_deref(), code, "{name}");
        }
    }
}
