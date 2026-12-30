//! The country whose prices the store shows (#291). The two catalogues
//! answered for each of these on 2026-12-30
//! ([record](../../../docs/decisions/store.md)).

use crate::{cloud_region_name::without_accents, system_language, text};

/// A country's codes of two and of three letters, and what gives its name.
type Named = (&'static str, &'static str, fn() -> &'static str);

/// Each country's codes, as ISO 3166 has them, and its name in the window's
/// language.
const COUNTRIES: [Named; 63] = [
    ("AE", "ARE", text::country_ae),
    ("AR", "ARG", text::country_ar),
    ("AT", "AUT", text::country_at),
    ("AU", "AUS", text::country_au),
    ("BE", "BEL", text::country_be),
    ("BG", "BGR", text::country_bg),
    ("BR", "BRA", text::country_br),
    ("CA", "CAN", text::country_ca),
    ("CH", "CHE", text::country_ch),
    ("CL", "CHL", text::country_cl),
    ("CO", "COL", text::country_co),
    ("CR", "CRI", text::country_cr),
    ("CY", "CYP", text::country_cy),
    ("CZ", "CZE", text::country_cz),
    ("DE", "DEU", text::country_de),
    ("DK", "DNK", text::country_dk),
    ("EE", "EST", text::country_ee),
    ("EG", "EGY", text::country_eg),
    ("ES", "ESP", text::country_es),
    ("FI", "FIN", text::country_fi),
    ("FR", "FRA", text::country_fr),
    ("GB", "GBR", text::country_gb),
    ("GR", "GRC", text::country_gr),
    ("HK", "HKG", text::country_hk),
    ("HR", "HRV", text::country_hr),
    ("HU", "HUN", text::country_hu),
    ("ID", "IDN", text::country_id),
    ("IE", "IRL", text::country_ie),
    ("IL", "ISR", text::country_il),
    ("IN", "IND", text::country_in),
    ("IS", "ISL", text::country_is),
    ("IT", "ITA", text::country_it),
    ("JP", "JPN", text::country_jp),
    ("KR", "KOR", text::country_kr),
    ("KW", "KWT", text::country_kw),
    ("LT", "LTU", text::country_lt),
    ("LU", "LUX", text::country_lu),
    ("LV", "LVA", text::country_lv),
    ("MT", "MLT", text::country_mt),
    ("MX", "MEX", text::country_mx),
    ("MY", "MYS", text::country_my),
    ("NL", "NLD", text::country_nl),
    ("NO", "NOR", text::country_no),
    ("NZ", "NZL", text::country_nz),
    ("PE", "PER", text::country_pe),
    ("PH", "PHL", text::country_ph),
    ("PL", "POL", text::country_pl),
    ("PT", "PRT", text::country_pt),
    ("QA", "QAT", text::country_qa),
    ("RO", "ROU", text::country_ro),
    ("RU", "RUS", text::country_ru),
    ("SA", "SAU", text::country_sa),
    ("SE", "SWE", text::country_se),
    ("SG", "SGP", text::country_sg),
    ("SI", "SVN", text::country_si),
    ("SK", "SVK", text::country_sk),
    ("TH", "THA", text::country_th),
    ("TR", "TUR", text::country_tr),
    ("TW", "TWN", text::country_tw),
    ("UA", "UKR", text::country_ua),
    ("US", "USA", text::country_us),
    ("VN", "VNM", text::country_vn),
    ("ZA", "ZAF", text::country_za),
];
/// The country taken when the system names none that has a store.
const USUAL: &str = "US";

/// A country that has the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreCountry(usize);

impl StoreCountry {
    /// The country with `code`, in any case of its letters.
    pub(crate) fn of_code(code: &str) -> Option<Self> {
        let is = |(own, ..): &Named| own.eq_ignore_ascii_case(code);
        COUNTRIES.iter().position(is).map(Self)
    }

    /// Every country, by its name in the window's language.
    pub(crate) fn by_name() -> Vec<Self> {
        let mut all: Vec<Self> = (0..COUNTRIES.len()).map(Self).collect();
        all.sort_by_cached_key(|country| without_accents(country.name()));
        all
    }

    pub(crate) fn code(self) -> &'static str {
        COUNTRIES[self.0].0
    }

    /// The code of three letters, which the store shows.
    pub(crate) fn short(self) -> &'static str {
        COUNTRIES[self.0].1
    }

    pub(crate) fn name(self) -> &'static str {
        COUNTRIES[self.0].2()
    }

    /// The country for the setting `chosen`; that of the system for none.
    pub(crate) fn wanted(chosen: Option<Self>) -> Self {
        chosen.unwrap_or_else(|| Self::of_system(&system_language::regions()))
    }

    /// The first of `regions` that has a store.
    fn of_system(regions: &[String]) -> Self {
        let known = regions.iter().find_map(|code| Self::of_code(code));
        known.or_else(|| Self::of_code(USUAL)).unwrap_or(Self(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_systems_first_region_with_a_store_is_taken() {
        for (regions, wanted) in [
            (vec!["GB"], "GB"),
            (vec!["pl"], "PL"),
            (vec!["CN", "TW"], "TW"),
            (vec!["AQ"], "US"),
            (vec![], "US"),
        ] {
            let regions: Vec<String> = regions.into_iter().map(str::to_owned).collect();
            assert_eq!(StoreCountry::of_system(&regions).code(), wanted);
        }
    }

    #[test]
    fn a_chosen_country_goes_before_the_systems() {
        let japan = StoreCountry::of_code("jp").unwrap();
        assert_eq!(StoreCountry::wanted(Some(japan)), japan);
        assert_eq!(StoreCountry::of_code("ZZ"), None);
        assert_eq!(StoreCountry::of_code(""), None);
    }

    #[test]
    fn the_countries_are_listed_once_and_by_name() {
        let countries = StoreCountry::by_name();
        assert_eq!(countries.len(), COUNTRIES.len());
        assert_eq!(countries[0].name(), "Argentina");
        assert_eq!(countries.last().unwrap().name(), "Vietnam");
        let short: std::collections::HashSet<_> =
            countries.iter().map(|country| country.short()).collect();
        assert_eq!(short.len(), COUNTRIES.len());
        assert!(short.iter().all(|code| code.len() == 3));
        assert_eq!(StoreCountry::of_code("GB").unwrap().short(), "GBR");
        for country in countries {
            assert_eq!(StoreCountry::of_code(country.code()), Some(country));
        }
    }
}
