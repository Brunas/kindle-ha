//! Every on-screen text of the home panel, per language, with date and number formats.
//! Placeholders in `{braces}` are filled with `kindle_ui::i18n::fill`.

use kindle_ui::i18n::Lang;

pub struct Texts {
    pub lang: Lang,
    pub title: &'static str,
    /// Days starting on Thursday (1 January 1970 was a Thursday), capitalized for the header.
    pub days: [&'static str; 7],
    pub months: [&'static str; 12],
    pub collection_subtitle: &'static str,
    pub battery_charging: &'static str,
    // Suggestions
    pub away_title: &'static str,
    pub since: &'static str,
    pub patio_open: &'static str,
    pub open_for: &'static str,
    pub outside_suffix: &'static str,
    pub steady: &'static str,
    pub co2_title: &'static str,
    pub co2_detail: &'static str,
    pub peak_until: &'static str,
    pub peak_now: &'static str,
    pub peak_detail: &'static str,
    pub peak_next: &'static str,
    pub soon: &'static str,
    pub peak_fire: &'static str,
    pub i_lit_a_fire: &'static str,
    pub bulky_title: &'static str,
    pub bulky_detail: &'static str,
    pub bin_title: &'static str,
    pub bins_title: &'static str,
    pub bin_detail: &'static str,
    pub bin_snow: &'static str,
    pub bin_out: &'static str,
    pub fire_title: &'static str,
    pub see: &'static str,
    // Rooms and outside
    pub set_to: &'static str,
    pub set_unknown: &'static str,
    pub back_to: &'static str,
    pub air_out: &'static str,
    pub air_so_so: &'static str,
    pub outside: &'static str,
    pub feels: &'static str,
    pub tonight: &'static str,
    pub tonight_lower: &'static str,
    // Actions
    pub actions: &'static str,
    pub bright: &'static str,
    pub dim: &'static str,
    pub bright_detail: &'static str,
    pub dim_detail: &'static str,
    pub tap_off: &'static str,
    pub coffee: &'static str,
    pub coffee_heating: &'static str,
    pub coffee_ready: &'static str,
    pub coffee_on: &'static str,
    pub tap_on: &'static str,
    pub windows_and_blinds: &'static str,
    pub fireplace: &'static str,
    pub fire_lit: &'static str,
    pub hourly_weather: &'static str,
    pub door: &'static str,
    pub door_open_left: &'static str,
    pub door_tap_open: &'static str,
    pub unlocked: &'static str,
    pub locking: &'static str,
    pub unlocking: &'static str,
    pub jammed: &'static str,
    pub lock_unreachable: &'static str,
    pub away: &'static str,
    pub tap_back: &'static str,
    pub leaving: &'static str,
    pub tap_away: &'static str,
    pub ha_disconnected_since: &'static str,
    pub ha_disconnected: &'static str,
    // Sub-screens
    pub leaving_question: &'static str,
    pub cancel: &'static str,
    pub leave: &'static str,
    pub ok: &'static str,
    pub back: &'static str,
    pub sub_footer: &'static str,
    pub stop: &'static str,
    pub sent: &'static str,
    pub fireplace_subtitle: &'static str,
    pub forecast_unavailable: &'static str,
    pub lit_at: &'static str,
    pub fire_lit_button: &'static str,
    pub tap_cancel: &'static str,
    pub forecast_waiting: &'static str,
    pub heating_on: &'static str,
    pub heating_on_in: &'static str,
    pub and: &'static str,
    pub alert_detail: &'static str,
    pub alert_close: &'static str,
    pub currently_set: &'static str,
    pub it_is: &'static str,
    pub new_set_point: &'static str,
    pub current_set_point: &'static str,
}

impl Texts {
    /// Hour of day: "9 h" / "9 h 30" in French, "9:00" / "9:30" in English.
    pub fn time(&self, h: i64, m: i64) -> String {
        match self.lang {
            Lang::Fr if m == 0 => format!("{} h", h),
            Lang::Fr => format!("{} h {:02}", h, m),
            Lang::En | Lang::Lt => format!("{}:{:02}", h, m),
        }
    }

    /// Hour label of the forecast: "17 h" / "5 pm".
    pub fn hour(&self, h: i64) -> String {
        match self.lang {
            Lang::Fr => format!("{} h", h),
            Lang::En | Lang::Lt => format!("{} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "am" } else { "pm" }),
        }
    }

    /// A number with one decimal, with the decimal separator of the language.
    pub fn decimal(&self, s: String) -> String {
        match self.lang {
            Lang::Fr => s.replace('.', ","),
            Lang::En | Lang::Lt => s,
        }
    }

    /// Sky condition of `weather.*` entities.
    pub fn sky(&self, state: &str) -> &'static str {
        let fr = self.lang == Lang::Fr;
        match state {
            "sunny" => {
                if fr {
                    "Ensoleillé"
                } else {
                    "Sunny"
                }
            }
            "clear-night" => {
                if fr {
                    "Nuit claire"
                } else {
                    "Clear night"
                }
            }
            "partlycloudy" => {
                if fr {
                    "Éclaircies"
                } else {
                    "Partly cloudy"
                }
            }
            "cloudy" => {
                if fr {
                    "Ciel couvert"
                } else {
                    "Cloudy"
                }
            }
            "fog" => {
                if fr {
                    "Brouillard"
                } else {
                    "Fog"
                }
            }
            "rainy" => {
                if fr {
                    "Pluie"
                } else {
                    "Rain"
                }
            }
            "pouring" => {
                if fr {
                    "Averses"
                } else {
                    "Pouring"
                }
            }
            "lightning" | "lightning-rainy" => {
                if fr {
                    "Orage"
                } else {
                    "Thunderstorm"
                }
            }
            "snowy" => {
                if fr {
                    "Neige"
                } else {
                    "Snow"
                }
            }
            "snowy-rainy" => {
                if fr {
                    "Pluie et neige"
                } else {
                    "Sleet"
                }
            }
            "hail" => {
                if fr {
                    "Grêle"
                } else {
                    "Hail"
                }
            }
            "windy" | "windy-variant" => {
                if fr {
                    "Venteux"
                } else {
                    "Windy"
                }
            }
            _ => {
                if fr {
                    "Météo"
                } else {
                    "Weather"
                }
            }
        }
    }
}

const EN: Texts = Texts {
    lang: Lang::En,
    title: "Home",
    days: ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"],
    months: ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
    collection_subtitle: "  ·  Collection {day}: {types}",
    battery_charging: "{n} % · charging",
    away_title: "Away mode{since}",
    since: " since {when}",
    patio_open: "Patio door open",
    open_for: "For {duration}{outside}",
    outside_suffix: ", {t} outside",
    steady: "steady",
    co2_title: "Open a window for 5 minutes",
    co2_detail: "CO₂ at {ppm} ppm · {room}",
    peak_until: "{name} peak until {time}",
    peak_now: "{name} peak in progress",
    peak_detail: "Heating lowered · avoid dryer, oven and dishwasher",
    peak_next: "{name} peak {when}",
    soon: "soon",
    peak_fire: "A fire the evening before is worth it",
    i_lit_a_fire: "I lit a fire",
    bulky_title: "Put the bulky items out tonight",
    bulky_detail: "At the curb, picked up during the week",
    bin_title: "Put the bin out: {types}",
    bins_title: "Put the bins out: {types}",
    bin_detail: "Collection {day} before 7 am{snow}",
    bin_snow: " · clear the snow around it",
    bin_out: "Bin out",
    fire_title: "Light the fire {rest}",
    see: "See  ›",
    set_to: "Set to {v}",
    set_unknown: "Set point unknown",
    back_to: " · {t} in {m} min",
    air_out: " · Air out",
    air_so_so: " · Stuffy",
    outside: "Outside",
    feels: "Feels {t}",
    tonight: "Tonight {t}",
    tonight_lower: "tonight {t}",
    actions: "Actions",
    bright: "Bright",
    dim: "Dim",
    bright_detail: "lamps and spots",
    dim_detail: "lamps only",
    tap_off: "tap: turn off",
    coffee: "Coffee",
    coffee_heating: "heating: {m} min",
    coffee_ready: "ready · off in {m} min",
    coffee_on: "on",
    tap_on: "tap: turn on",
    windows_and_blinds: "windows and blinds",
    fireplace: "Fireplace",
    fire_lit: "fire lit",
    hourly_weather: "hour by hour weather",
    door: "Door",
    door_open_left: "open · {m} min left",
    door_tap_open: "tap: open {m} min",
    unlocked: "unlocked",
    locking: "locking…",
    unlocking: "unlocking…",
    jammed: "lock jammed!",
    lock_unreachable: "lock unreachable",
    away: "Away",
    tap_back: "tap: we're back",
    leaving: "Leaving",
    tap_away: "tap: away mode",
    ha_disconnected_since: "HA disconnected · values from {time}",
    ha_disconnected: "HA disconnected",
    leaving_question: "Leaving?",
    cancel: "Cancel",
    leave: "Leave",
    ok: "OK",
    back: "‹  Back",
    sub_footer: "build {build} · closes by itself after {s} s without a touch",
    stop: "Stop",
    sent: "{what} sent",
    fireplace_subtitle: "Sky and temperature for the next 12 hours",
    forecast_unavailable: "forecast unavailable",
    lit_at: "Lit at {time}",
    fire_lit_button: "Fire lit",
    tap_cancel: "tap: cancel",
    forecast_waiting: "Forecast not received from HA yet",
    heating_on: "Heating is on",
    heating_on_in: "Heating is on in {rooms}",
    and: " and ",
    alert_detail: "{heating} · open for {m} min",
    alert_close: "Close it: this screen goes away by itself.",
    currently_set: "Currently set to {v} °C",
    it_is: "It is {t}",
    new_set_point: "New set point",
    current_set_point: "Current set point",
};

const FR: Texts = Texts {
    lang: Lang::Fr,
    title: "Maison",
    days: ["Jeudi", "Vendredi", "Samedi", "Dimanche", "Lundi", "Mardi", "Mercredi"],
    months: ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"],
    collection_subtitle: "  ·  Collecte {day} : {types}",
    battery_charging: "{n} % · en charge",
    away_title: "Mode absence{since}",
    since: " depuis {when}",
    patio_open: "Porte-fenêtre ouverte",
    open_for: "Depuis {duration}{outside}",
    outside_suffix: ", {t} dehors",
    steady: "stable",
    co2_title: "Ouvrez une fenêtre 5 minutes",
    co2_detail: "CO₂ à {ppm} ppm · {room}",
    peak_until: "Pointe {name} jusqu'à {time}",
    peak_now: "Pointe {name} en cours",
    peak_detail: "Chauffage baissé · évitez sécheuse, four et lave-vaisselle",
    peak_next: "Pointe {name} {when}",
    soon: "bientôt",
    peak_fire: "Un feu la veille au soir vaut le coup",
    i_lit_a_fire: "J'ai fait un feu",
    bulky_title: "Sortir les encombrants ce soir",
    bulky_detail: "Au chemin, ramassés dans la semaine",
    bin_title: "Sortir le bac : {types}",
    bins_title: "Sortir les bacs : {types}",
    bin_detail: "Collecte {day} avant 7 h{snow}",
    bin_snow: " · bac dégagé de la neige",
    bin_out: "Bac sorti",
    fire_title: "Allumer le feu {rest}",
    see: "Voir  ›",
    set_to: "Réglé sur {v}",
    set_unknown: "Consigne inconnue",
    back_to: " · {t} dans {m} min",
    air_out: " · Aérer",
    air_so_so: " · Air moyen",
    outside: "Dehors",
    feels: "Ressenti {t}",
    tonight: "Cette nuit {t}",
    tonight_lower: "cette nuit {t}",
    actions: "Actions",
    bright: "Lumineux",
    dim: "Tamisé",
    bright_detail: "lampes et projecteurs",
    dim_detail: "lampes seules",
    tap_off: "toucher : éteindre",
    coffee: "Café",
    coffee_heating: "chauffe : {m} min",
    coffee_ready: "prêt · arrêt dans {m} min",
    coffee_on: "allumée",
    tap_on: "toucher : allumer",
    windows_and_blinds: "fenêtres et stores",
    fireplace: "Cheminée",
    fire_lit: "feu allumé",
    hourly_weather: "météo heure par heure",
    door: "Porte",
    door_open_left: "ouverte · encore {m} min",
    door_tap_open: "toucher : ouvrir {m} min",
    unlocked: "déverrouillée",
    locking: "verrouillage…",
    unlocking: "déverrouillage…",
    jammed: "serrure bloquée !",
    lock_unreachable: "serrure injoignable",
    away: "Absence",
    tap_back: "toucher : on est rentrés",
    leaving: "On part",
    tap_away: "toucher : mode absence",
    ha_disconnected_since: "HA déconnecté · valeurs de {time}",
    ha_disconnected: "HA déconnecté",
    leaving_question: "On part ?",
    cancel: "Annuler",
    leave: "On part",
    ok: "OK",
    back: "‹  Retour",
    sub_footer: "build {build} · se ferme seul après {s} s sans toucher",
    stop: "Stop",
    sent: "{what} envoyé",
    fireplace_subtitle: "Ciel et température des 12 prochaines heures",
    forecast_unavailable: "prévision indisponible",
    lit_at: "Allumé à {time}",
    fire_lit_button: "Feu allumé",
    tap_cancel: "toucher : annuler",
    forecast_waiting: "Prévision pas encore reçue de HA",
    heating_on: "Le chauffage tourne",
    heating_on_in: "Le chauffage tourne dans {rooms}",
    and: " et ",
    alert_detail: "{heating} · ouverte depuis {m} min",
    alert_close: "Fermez-la : l'écran reviendra tout seul.",
    currently_set: "Réglé actuellement sur {v} °C",
    it_is: "Il fait {t}",
    new_set_point: "Nouvelle consigne",
    current_set_point: "Consigne actuelle",
};

pub fn texts(lang: Lang) -> &'static Texts {
    match lang {
        // No Lithuanian table in this app yet
        Lang::En | Lang::Lt => &EN,
        Lang::Fr => &FR,
    }
}
