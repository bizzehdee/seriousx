//! The country whose prices the store shows (#291). The two catalogues
//! answered for each of these on 2026-12-30
//! ([record](../../../docs/decisions/store.md)).

use crate::{cloud_region_name::without_accents, system_language, text};

/// A country's code, and what gives its name.
type Named = (&'static str, fn() -> &'static str);

/// Each country's code, as ISO 3166 has it, and its name in the window's
/// language.
const COUNTRIES: [Named; 63] = [
    ("AE", text::country_ae),
    ("AR", text::country_ar),
    ("AT", text::country_at),
    ("AU", text::country_au),
    ("BE", text::country_be),
    ("BG", text::country_bg),
    ("BR", text::country_br),
    ("CA", text::country_ca),
    ("CH", text::country_ch),
    ("CL", text::country_cl),
    ("CO", text::country_co),
    ("CR", text::country_cr),
    ("CY", text::country_cy),
    ("CZ", text::country_cz),
    ("DE", text::country_de),
    ("DK", text::country_dk),
    ("EE", text::country_ee),
    ("EG", text::country_eg),
    ("ES", text::country_es),
    ("FI", text::country_fi),
    ("FR", text::country_fr),
    ("GB", text::country_gb),
    ("GR", text::country_gr),
    ("HK", text::country_hk),
    ("HR", text::country_hr),
    ("HU", text::country_hu),
    ("ID", text::country_id),
    ("IE", text::country_ie),
    ("IL", text::country_il),
    ("IN", text::country_in),
    ("IS", text::country_is),
    ("IT", text::country_it),
    ("JP", text::country_jp),
    ("KR", text::country_kr),
    ("KW", text::country_kw),
    ("LT", text::country_lt),
    ("LU", text::country_lu),
    ("LV", text::country_lv),
    ("MT", text::country_mt),
    ("MX", text::country_mx),
    ("MY", text::country_my),
    ("NL", text::country_nl),
    ("NO", text::country_no),
    ("NZ", text::country_nz),
    ("PE", text::country_pe),
    ("PH", text::country_ph),
    ("PL", text::country_pl),
    ("PT", text::country_pt),
    ("QA", text::country_qa),
    ("RO", text::country_ro),
    ("RU", text::country_ru),
    ("SA", text::country_sa),
    ("SE", text::country_se),
    ("SG", text::country_sg),
    ("SI", text::country_si),
    ("SK", text::country_sk),
    ("TH", text::country_th),
    ("TR", text::country_tr),
    ("TW", text::country_tw),
    ("UA", text::country_ua),
    ("US", text::country_us),
    ("VN", text::country_vn),
    ("ZA", text::country_za),
];
/// The country taken when the system names none that has a store.
const USUAL: &str = "US";

/// A country that has the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreCountry(usize);

impl StoreCountry {
    /// The country with `code`, in any case of its letters.
    pub(crate) fn of_code(code: &str) -> Option<Self> {
        let is = |(own, _): &(&str, _)| own.eq_ignore_ascii_case(code);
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

    pub(crate) fn name(self) -> &'static str {
        COUNTRIES[self.0].1()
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
        for country in countries {
            assert_eq!(StoreCountry::of_code(country.code()), Some(country));
        }
    }
}
