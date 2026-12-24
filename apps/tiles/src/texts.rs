//! Every on-screen text of the tile panel, per language. Tile names come from `tiles.json`.
//! Placeholders in `{braces}` are filled with `kindle_ui::i18n::fill`.

use kindle_ui::i18n::Lang;

pub struct Texts {
    pub lang: Lang,
    /// Days starting on Thursday (1 January 1970 was a Thursday).
    pub days: [&'static str; 7],
    pub months: [&'static str; 12],
    /// Short day names, from Thursday.
    pub days_short: [&'static str; 7],
    pub today: &'static str,
    pub forecast_waiting: &'static str,
    pub precip_total: &'static str,
    pub no_precip: &'static str,
    /// When a weather warning starts and ends.
    pub from: &'static str,
    pub until: &'static str,
    pub unavailable: &'static str,
    pub tap_again: &'static str,
    /// Shown beside the X button after its first tap.
    pub exit_confirm: &'static str,
    pub tap_to_run: &'static str,
    pub sent: &'static str,
    pub ha_disconnected: &'static str,
    pub ha_disconnected_since: &'static str,
    pub feels: &'static str,
    pub footer: &'static str,
    /// Labels of common raw states (switches, locks, vacuums, weather conditions…).
    states: &'static [(&'static str, &'static str)],
}

impl Texts {
    /// A number with the decimal separator of the language.
    pub fn decimal(&self, s: String) -> String {
        match self.lang {
            Lang::Fr | Lang::Lt => s.replace('.', ","),
            Lang::En => s,
        }
    }

    /// Label of a raw state, if the language knows it.
    pub fn state(&self, raw: &str) -> Option<&'static str> {
        self.states.iter().find(|(k, _)| *k == raw).map(|(_, v)| *v)
    }

    /// Short name of a day (days since 1970) inside a text: "Fri", "ven.", "penkt.".
    pub fn day_inline(&self, day: i64) -> String {
        let name = self.days_short[day.rem_euclid(7) as usize];
        match self.lang {
            Lang::Lt => name.to_lowercase(),
            Lang::En | Lang::Fr => name.to_string(),
        }
    }

    /// "Monday 21 December" / "Lundi 21 décembre" / "Pirmadienis, gruodžio 21 d.".
    pub fn date(&self, weekday: usize, day: u32, month: u32) -> String {
        let (w, m) = (self.days[weekday % 7], self.months[(month as usize).clamp(1, 12) - 1]);
        match self.lang {
            Lang::Lt => format!("{}, {} {} d.", w, m, day),
            Lang::En | Lang::Fr => format!("{} {} {}", w, day, m),
        }
    }
}

const EN: Texts = Texts {
    lang: Lang::En,
    days: ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"],
    months: ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
    days_short: ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"],
    today: "Today",
    forecast_waiting: "Waiting for the forecast…",
    precip_total: "Precipitation in the next {h} h: {mm} mm",
    no_precip: "No precipitation in the next {h} h",
    from: "from {t}",
    until: "until {t}",
    unavailable: "unavailable",
    tap_again: "tap again to confirm",
    exit_confirm: "tap again to exit",
    tap_to_run: "tap to run",
    sent: "Sent",
    ha_disconnected: "HA disconnected",
    ha_disconnected_since: "HA disconnected · values from {time}",
    feels: "feels {t}",
    footer: "build {build}",
    states: &[
        ("on", "On"),
        ("off", "Off"),
        ("locked", "Locked"),
        ("unlocked", "Unlocked"),
        ("locking", "Locking…"),
        ("unlocking", "Unlocking…"),
        ("jammed", "Jammed!"),
        ("open", "Open"),
        ("opening", "Opening…"),
        ("closed", "Closed"),
        ("closing", "Closing…"),
        ("cleaning", "Cleaning"),
        ("docked", "Docked"),
        ("returning", "Returning"),
        ("idle", "Idle"),
        ("paused", "Paused"),
        ("error", "Error"),
        ("home", "Home"),
        ("not_home", "Away"),
        ("sunny", "Sunny"),
        ("clear-night", "Clear night"),
        ("partlycloudy", "Partly cloudy"),
        ("cloudy", "Cloudy"),
        ("fog", "Fog"),
        ("rainy", "Rain"),
        ("pouring", "Pouring"),
        ("lightning", "Thunderstorm"),
        ("lightning-rainy", "Thunderstorm"),
        ("snowy", "Snow"),
        ("snowy-rainy", "Sleet"),
        ("hail", "Hail"),
        ("windy", "Windy"),
        ("windy-variant", "Windy"),
        ("exceptional", "Exceptional"),
    ],
};

const FR: Texts = Texts {
    lang: Lang::Fr,
    days: ["Jeudi", "Vendredi", "Samedi", "Dimanche", "Lundi", "Mardi", "Mercredi"],
    months: ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"],
    days_short: ["jeu.", "ven.", "sam.", "dim.", "lun.", "mar.", "mer."],
    today: "Aujourd'hui",
    forecast_waiting: "Prévisions en attente…",
    precip_total: "Précipitations sur {h} h : {mm} mm",
    no_precip: "Pas de précipitations sur {h} h",
    from: "dès {t}",
    until: "jusqu'à {t}",
    unavailable: "indisponible",
    tap_again: "toucher encore pour confirmer",
    exit_confirm: "toucher encore pour quitter",
    tap_to_run: "toucher pour lancer",
    sent: "Envoyé",
    ha_disconnected: "HA déconnecté",
    ha_disconnected_since: "HA déconnecté · valeurs de {time}",
    feels: "ressenti {t}",
    footer: "build {build}",
    states: &[
        ("on", "Allumé"),
        ("off", "Éteint"),
        ("locked", "Verrouillé"),
        ("unlocked", "Déverrouillé"),
        ("locking", "Verrouillage…"),
        ("unlocking", "Déverrouillage…"),
        ("jammed", "Bloqué !"),
        ("open", "Ouvert"),
        ("opening", "Ouverture…"),
        ("closed", "Fermé"),
        ("closing", "Fermeture…"),
        ("cleaning", "Nettoie"),
        ("docked", "À la base"),
        ("returning", "Retour"),
        ("idle", "Inactif"),
        ("paused", "En pause"),
        ("error", "Erreur"),
        ("home", "Maison"),
        ("not_home", "Absent"),
        ("sunny", "Ensoleillé"),
        ("clear-night", "Nuit claire"),
        ("partlycloudy", "Éclaircies"),
        ("cloudy", "Ciel couvert"),
        ("fog", "Brouillard"),
        ("rainy", "Pluie"),
        ("pouring", "Averses"),
        ("lightning", "Orage"),
        ("lightning-rainy", "Orage"),
        ("snowy", "Neige"),
        ("snowy-rainy", "Pluie et neige"),
        ("hail", "Grêle"),
        ("windy", "Venteux"),
        ("windy-variant", "Venteux"),
        ("exceptional", "Exceptionnel"),
    ],
};

const LT: Texts = Texts {
    lang: Lang::Lt,
    days: ["Ketvirtadienis", "Penktadienis", "Šeštadienis", "Sekmadienis", "Pirmadienis", "Antradienis", "Trečiadienis"],
    // Genitive, as in "gruodžio 21 d."
    months: [
        "sausio",
        "vasario",
        "kovo",
        "balandžio",
        "gegužės",
        "birželio",
        "liepos",
        "rugpjūčio",
        "rugsėjo",
        "spalio",
        "lapkričio",
        "gruodžio",
    ],
    days_short: ["Ketv.", "Penkt.", "Šešt.", "Sekm.", "Pirm.", "Antr.", "Treč."],
    today: "Šiandien",
    forecast_waiting: "Laukiama orų prognozės…",
    precip_total: "Krituliai per {h} val.: {mm} mm",
    no_precip: "Per {h} val. kritulių nenumatoma",
    from: "nuo {t}",
    until: "iki {t}",
    unavailable: "nepasiekiamas",
    tap_again: "palieskite dar kartą",
    exit_confirm: "palieskite dar kartą, kad išeitumėte",
    tap_to_run: "palieskite paleisti",
    sent: "Išsiųsta",
    ha_disconnected: "HA atsijungė",
    ha_disconnected_since: "HA atsijungė · duomenys nuo {time}",
    feels: "juntama {t}",
    footer: "versija {build}",
    states: &[
        ("on", "Įjungta"),
        ("off", "Išjungta"),
        ("locked", "Užrakinta"),
        ("unlocked", "Atrakinta"),
        ("locking", "Rakinama…"),
        ("unlocking", "Atrakinama…"),
        ("jammed", "Užstrigo!"),
        ("open", "Atidaryta"),
        ("opening", "Atidaroma…"),
        ("closed", "Uždaryta"),
        ("closing", "Uždaroma…"),
        ("cleaning", "Valo"),
        ("docked", "Bazėje"),
        ("returning", "Grįžta"),
        ("idle", "Laukia"),
        ("paused", "Pristabdyta"),
        ("error", "Klaida"),
        ("home", "Namie"),
        ("not_home", "Išvykęs"),
        ("sunny", "Saulėta"),
        ("clear-night", "Giedra naktis"),
        ("partlycloudy", "Mažai debesuota"),
        ("cloudy", "Debesuota"),
        ("fog", "Rūkas"),
        ("rainy", "Lietus"),
        ("pouring", "Liūtis"),
        ("lightning", "Perkūnija"),
        ("lightning-rainy", "Perkūnija"),
        ("snowy", "Sniegas"),
        ("snowy-rainy", "Šlapdriba"),
        ("hail", "Kruša"),
        ("windy", "Vėjuota"),
        ("windy-variant", "Vėjuota"),
        ("exceptional", "Išskirtiniai orai"),
    ],
};

pub fn texts(lang: Lang) -> &'static Texts {
    match lang {
        Lang::En => &EN,
        Lang::Fr => &FR,
        Lang::Lt => &LT,
    }
}
