//! Where each region of Xbox Cloud Gaming is, for the settings (#238). The
//! service names a region as Azure does, such as `UKSOUTH`.
//!
//! The places are the "Physical location" of Azure's list of regions
//! (<https://learn.microsoft.com/en-us/azure/reliability/regions-list>, read
//! on 2026-12-26). It names a state or a country, and no city, for some.

use crate::text;

/// The place of the region `name`, in the window's language; the name itself
/// when the place is not known.
pub(crate) fn place(name: &str) -> &str {
    match name {
        "AUSTRALIAEAST" => text::region_australiaeast(),
        "AUSTRALIASOUTHEAST" => text::region_australiasoutheast(),
        "BRAZILSOUTH" => text::region_brazilsouth(),
        "CENTRALINDIA" => text::region_centralindia(),
        "CHILECENTRAL" => text::region_chilecentral(),
        "EASTUS" => text::region_eastus(),
        "EASTUS2" => text::region_eastus2(),
        "JAPANEAST" => text::region_japaneast(),
        "KOREACENTRAL" => text::region_koreacentral(),
        "MEXICOCENTRAL" => text::region_mexicocentral(),
        "NORTHCENTRALUS" => text::region_northcentralus(),
        "SOUTHCENTRALUS" => text::region_southcentralus(),
        "SOUTHINDIA" => text::region_southindia(),
        "SWEDENCENTRAL" => text::region_swedencentral(),
        "UKSOUTH" => text::region_uksouth(),
        "WESTEUROPE" => text::region_westeurope(),
        "WESTUS" => text::region_westus(),
        "WESTUS2" => text::region_westus2(),
        "WESTUS3" => text::region_westus3(),
        unknown => unknown,
    }
}

/// What sorts `place` by its country, and then by its place there. A place
/// without a comma is a country itself.
pub(crate) fn by_country(place: &str) -> (String, String) {
    let (city, country) = place.rsplit_once(", ").unwrap_or(("", place));
    (without_accents(country), without_accents(city))
}

/// `text` in small letters, with the accents of the window's languages left
/// out, so that "États-Unis" sorts at E and not after Z.
pub(crate) fn without_accents(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|letter| match letter {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'ç' => 'c',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_region_shows_as_its_place_and_an_unknown_one_as_its_name() {
        assert_eq!(place("UKSOUTH"), "London, United Kingdom");
        assert_eq!(place("WESTEUROPE"), "Netherlands");
        // Two regions are in one place.
        assert_ne!(place("EASTUS"), place("EASTUS2"));
        assert_eq!(place("MARSNORTH"), "MARSNORTH");
    }

    #[test]
    fn places_sort_by_country_and_then_by_city() {
        let mut places = [
            "Virginia (2), United States",
            "Netherlands",
            "Texas, United States",
            "Pune, India",
            "Virginia, United States",
            "London, United Kingdom",
            "Chennai, India",
        ];
        places.sort_by_key(|place| by_country(place));
        assert_eq!(
            places,
            [
                "Chennai, India",
                "Pune, India",
                "Netherlands",
                "London, United Kingdom",
                "Texas, United States",
                "Virginia, United States",
                "Virginia (2), United States",
            ]
        );

        let mut places = [
            "Londres, Royaume-Uni",
            "Texas, États-Unis",
            "Santiago, Chili",
        ];
        places.sort_by_key(|place| by_country(place));
        assert_eq!(places[1], "Texas, États-Unis");
    }
}
