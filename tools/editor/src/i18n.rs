//! Trilingual UI localization (German / English / Italian) for BMP2026Eddi 2.0.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lang(pub usize);

impl Lang {
    pub const DE: Self = Self(0);
    pub const EN: Self = Self(1);
    pub const IT: Self = Self(2);

    pub fn t(self, key: &'static str) -> &'static str {
        key.split('|')
            .nth(self.0)
            .unwrap_or_else(|| key.split('|').next().unwrap_or(key))
    }
}

pub const TABS: [&str; 10] = [
    "Pakete|Packages|Pacchetti",
    "Vereine & Ligen|Clubs & Leagues|Club e Leghe",
    "Kader|Squads|Rose",
    "Europa & Trikots|Europe & Kits|Europa e Divise",
    "Wappen|Crests|Stemmi",
    "Porträts|Portraits|Ritratti",
    "Grafiken|Graphics|Grafica",
    "Stadien & Szenen|Stadiums & Scenes|Stadi e Scene",
    "Classic|Classic|Classic",
    "Werkstatt|Workshop|Officina",
];

pub const ALL_KEYS: &[&str] = &[
    "Spielordner öffnen|Open game folder|Apri cartella gioco",
    "Speichern|Save|Salva",
    "Abbrechen|Cancel|Annulla",
    "Rückgängig|Undo|Annulla",
    "Wiederherstellen|Redo|Ripristina",
    "Aktiv|Enabled|Attivo",
    "Deaktiviert|Disabled|Disattivato",
    "Fehlerhaft|Invalid|Non valido",
    "Aktivieren|Enable|Attiva",
    "Deaktivieren|Disable|Disattiva",
    "Kopie mit neuer ID erstellen|Create copy with new ID|Crea copia con nuovo ID",
    "Karriere vorhanden – Strukturänderung besser als Kopie speichern!|Existing career detected – save structural changes as a copy!|Carriera esistente – salva le modifiche strutturali come copia!",
    "Alter|Age|Età",
    "Geburtsdatum|Birth date|Data di nascita",
    "Marktwert|Market value|Valore di mercato",
    "Spielfuß|Foot|Piede",
    "Zufall|Random|Casuale",
    "Exportieren|Export|Esporta",
    "Importieren|Import|Importa",
    "Entfernen|Remove|Rimuovi",
    "Zum Wappen|Go to crest|Vai allo stemma",
    "Zum Verein|Back to club|Torna al club",
];
