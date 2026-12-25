//! Lightweight offline localization pipeline for English, French, Spanish, and German.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Locale {
    #[default]
    En,
    Fr,
    Es,
    De,
}

impl Locale {
    pub fn from_code(code: &str) -> Self {
        let lower = code.trim().to_ascii_lowercase();
        if lower.starts_with("fr") {
            Locale::Fr
        } else if lower.starts_with("es") {
            Locale::Es
        } else if lower.starts_with("de") {
            Locale::De
        } else {
            Locale::En
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::Fr => "fr",
            Locale::Es => "es",
            Locale::De => "de",
        }
    }
}

/// Returns a localized display name for core OBD-II PIDs, falling back to English.
pub fn localize_pid_name(locale: Locale, pid: u8, english_name: &str) -> String {
    let translated = match (locale, pid) {
        (Locale::En, _) => return english_name.to_string(),
        (Locale::Fr, 0x04) => "Charge moteur",
        (Locale::Fr, 0x05) => "Température liquide de refroidissement",
        (Locale::Fr, 0x06) => "Correction carburant court terme (B1)",
        (Locale::Fr, 0x07) => "Correction carburant long terme (B1)",
        (Locale::Fr, 0x0B) => "Pression collecteur d'admission (MAP)",
        (Locale::Fr, 0x0C) => "Régime moteur",
        (Locale::Fr, 0x0D) => "Vitesse du véhicule",
        (Locale::Fr, 0x0E) => "Avance à l'allumage",
        (Locale::Fr, 0x0F) => "Température air d'admission",
        (Locale::Fr, 0x10) => "Débit d'air massique (MAF)",
        (Locale::Fr, 0x11) => "Position papillon",
        (Locale::Fr, 0x2F) => "Niveau de carburant",
        (Locale::Fr, 0x42) => "Tension batterie / module",
        (Locale::Fr, 0x44) => "Rapport air/carburant (Lambda)",
        (Locale::Es, 0x04) => "Carga del motor",
        (Locale::Es, 0x05) => "Temperatura del refrigerante",
        (Locale::Es, 0x06) => "Ajuste de combustible corto plazo (B1)",
        (Locale::Es, 0x07) => "Ajuste de combustible largo plazo (B1)",
        (Locale::Es, 0x0B) => "Presión absoluta del múltiple (MAP)",
        (Locale::Es, 0x0C) => "RPM del motor",
        (Locale::Es, 0x0D) => "Velocidad del vehículo",
        (Locale::Es, 0x0E) => "Avance de encendido",
        (Locale::Es, 0x0F) => "Temperatura del aire de admisión",
        (Locale::Es, 0x10) => "Flujo de aire másico (MAF)",
        (Locale::Es, 0x11) => "Posición del acelerador",
        (Locale::Es, 0x2F) => "Nivel de combustible",
        (Locale::Es, 0x42) => "Voltaje de la batería / módulo",
        (Locale::Es, 0x44) => "Relación aire/combustible (Lambda)",
        (Locale::De, 0x04) => "Motorlast",
        (Locale::De, 0x05) => "Kühlmitteltemperatur",
        (Locale::De, 0x06) => "Kurzzeit-Kraftstofftrimm (B1)",
        (Locale::De, 0x07) => "Langzeit-Kraftstofftrimm (B1)",
        (Locale::De, 0x0B) => "Saugrohrdruck (MAP)",
        (Locale::De, 0x0C) => "Motordrehzahl",
        (Locale::De, 0x0D) => "Fahrzeuggeschwindigkeit",
        (Locale::De, 0x0E) => "Zündzeitpunkt-Vorverstellung",
        (Locale::De, 0x0F) => "Ansauglufttemperatur",
        (Locale::De, 0x10) => "Luftmassenmesser (MAF)",
        (Locale::De, 0x11) => "Drosselklappenstellung",
        (Locale::De, 0x2F) => "Kraftstoffstand",
        (Locale::De, 0x42) => "Bordspannung / Modulspannung",
        (Locale::De, 0x44) => "Luft-Kraftstoff-Verhältnis (Lambda)",
        _ => return english_name.to_string(),
    };
    translated.to_string()
}

/// Returns a localized `(title, explanation)` for high-frequency DTCs, or keeps English when untranslated.
pub fn localize_dtc_summary(
    locale: Locale,
    code: &str,
    english_title: &str,
    english_explanation: &str,
) -> (String, String) {
    if locale == Locale::En {
        return (english_title.to_string(), english_explanation.to_string());
    }
    let upper = code.trim().to_ascii_uppercase();
    let translated = match (locale, upper.as_str()) {
        (Locale::Fr, "P0300") => (
            "Ratés d'allumage aléatoires / multiples",
            "Le moteur subit des ratés sur plusieurs cylindres, provoquant vibrations ou ralenti instable.",
        ),
        (Locale::Fr, "P0301") => (
            "Raté d'allumage cylindre 1 détecté",
            "Le cylindre 1 ne brûle pas le mélange correctement, entraînant une perte de puissance.",
        ),
        (Locale::Fr, "P0171") => (
            "Mélange trop pauvre (Banc 1)",
            "Trop d'air ou pas assez de carburant atteint le banc 1.",
        ),
        (Locale::Fr, "P0420") => (
            "Efficacité du catalyseur insuffisante",
            "Le convertisseur catalytique ne filtre plus suffisamment les gaz d'échappement.",
        ),
        (Locale::Fr, "P0217") => (
            "Surchauffe du liquide de refroidissement",
            "Le moteur a dépassé la température de sécurité. Arrêtez-vous en toute sécurité.",
        ),
        (Locale::Fr, "P0562") => (
            "Tension système basse",
            "La tension batterie/alternateur est descendue sous la normale.",
        ),
        (Locale::Es, "P0300") => (
            "Fallos de encendido aleatorios / múltiples",
            "El motor falla en varios cilindros, causando vibraciones o ralentí inestable.",
        ),
        (Locale::Es, "P0301") => (
            "Fallo de encendido en el cilindro 1",
            "El cilindro 1 no quema el combustible de forma constante.",
        ),
        (Locale::Es, "P0171") => (
            "Sistema demasiado pobre (Banco 1)",
            "Llega demasiado aire o muy poco combustible al banco 1.",
        ),
        (Locale::Es, "P0420") => (
            "Eficiencia del catalizador por debajo del umbral",
            "El convertidor catalítico no filtra los gases de escape como se esperaba.",
        ),
        (Locale::Es, "P0217") => (
            "Sobrecalentamiento del refrigerante del motor",
            "El motor superó la temperatura segura. Deténgase de forma segura.",
        ),
        (Locale::Es, "P0562") => (
            "Voltaje del sistema bajo",
            "El voltaje de la batería/alternador cayó por debajo del nivel normal.",
        ),
        (Locale::De, "P0300") => (
            "Zufällige / mehrfache Zündaussetzer",
            "Der Motor hat Aussetzer in mehreren Zylindern (unruhiger Leerlauf/Vibrationen).",
        ),
        (Locale::De, "P0301") => (
            "Zündaussetzer Zylinder 1 erkannt",
            "Zylinder 1 verbrennt den Kraftstoff nicht gleichmäßig.",
        ),
        (Locale::De, "P0171") => (
            "Gemisch zu mager (Bank 1)",
            "Zu viel Luft oder zu wenig Kraftstoff erreicht Bank 1.",
        ),
        (Locale::De, "P0420") => (
            "Katalysator-Wirkungsgrad unter Schwellenwert",
            "Der Katalysator reinigt die Abgase nicht mehr ausreichend.",
        ),
        (Locale::De, "P0217") => (
            "Kühlmittel-Übertemperatur",
            "Der Motor hat die sichere Betriebstemperatur überschritten. Sicher anhalten.",
        ),
        (Locale::De, "P0562") => (
            "Systemspannung zu niedrig",
            "Die Batterie-/Generatorspannung ist unter den Normalwert gefallen.",
        ),
        _ => return (english_title.to_string(), english_explanation.to_string()),
    };
    (translated.0.to_string(), translated.1.to_string())
}

pub fn localize_status_label(locale: Locale, status: &str) -> &'static str {
    match (locale, status.to_ascii_lowercase().as_str()) {
        (Locale::Fr, "active") => "Actif",
        (Locale::Fr, "pending") => "En attente",
        (Locale::Fr, "permanent") => "Permanent",
        (Locale::Es, "active") => "Activo",
        (Locale::Es, "pending") => "Pendiente",
        (Locale::Es, "permanent") => "Permanente",
        (Locale::De, "active") => "Aktiv",
        (Locale::De, "pending") => "Ausstehend",
        (Locale::De, "permanent") => "Dauerhaft",
        (_, "active") => "Active",
        (_, "pending") => "Pending",
        (_, "permanent") => "Permanent",
        _ => "Unknown",
    }
}
