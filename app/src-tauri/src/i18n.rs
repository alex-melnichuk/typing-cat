//! Localized tray menu labels and the settings window title.

pub struct Tray {
    pub show: &'static str,
    pub hide: &'static str,
    pub click_through: &'static str,
    pub on_top: &'static str,
    pub settings: &'static str,
    pub quit: &'static str,
    pub settings_title: &'static str,
}

pub fn tray(lang: &str) -> Tray {
    match lang {
        "uk" => Tray {
            show: "Показати кота",
            hide: "Сховати кота",
            click_through: "Клацати крізь кота",
            on_top: "Поверх усіх вікон",
            settings: "Налаштування…",
            quit: "Вийти",
            settings_title: "Мурчик — налаштування",
        },
        "ru" => Tray {
            show: "Показать кота",
            hide: "Спрятать кота",
            click_through: "Клики сквозь кота",
            on_top: "Поверх всех окон",
            settings: "Настройки…",
            quit: "Выход",
            settings_title: "Мурчик — настройки",
        },
        "pl" => Tray {
            show: "Pokaż kota",
            hide: "Ukryj kota",
            click_through: "Klikanie przez kota",
            on_top: "Zawsze na wierzchu",
            settings: "Ustawienia…",
            quit: "Zakończ",
            settings_title: "Murczyk — ustawienia",
        },
        "de" => Tray {
            show: "Katze zeigen",
            hide: "Katze ausblenden",
            click_through: "Durch die Katze klicken",
            on_top: "Immer im Vordergrund",
            settings: "Einstellungen…",
            quit: "Beenden",
            settings_title: "Murtschik — Einstellungen",
        },
        _ => Tray {
            show: "Show cat",
            hide: "Hide cat",
            click_through: "Click through the cat",
            on_top: "Always on top",
            settings: "Settings…",
            quit: "Quit",
            settings_title: "Murchyk — Settings",
        },
    }
}
