//! Made-up documents for `--demo`: screenshots and a first look. No real people or firms.
use rustyrag_engine::{Cmd, Engine};

const FILES: &[(&str, &str)] = &[
    ("Faktúra 2026-014 Vzorová s.r.o.txt", "Faktúra č. 2026-014\nDodávateľ: Vzorová s.r.o., Ukážková 1, Príkladovo\nPredmet: kancelársky papier a tonery\nSuma na úhradu: 248,40 EUR vrátane DPH 23 %\nDátum splatnosti: 15.01.2027\nVariabilný symbol: 2026014"),
    ("Zmluva o nájme kancelárie.txt", "Zmluva o nájme nebytových priestorov\nMesačné nájomné je 650 EUR a platí sa vopred do 5. dňa v mesiaci.\nVýpovedná lehota je tri mesiace a začína plynúť prvým dňom nasledujúceho mesiaca."),
    ("Travel expenses policy.txt", "Travel expenses policy\nEmployees are reimbursed for train tickets, fuel and hotel stays.\nSubmit receipts within 10 days after the business trip.\nThe meal allowance depends on the length of the trip."),
    ("Mzdy december.csv", "Meno;Oddelenie;Hrubá mzda;Odmena\nZamestnanec A;Účtáreň;1650;150\nZamestnanec B;Sklad;1420;100\nZamestnanec C;Obchod;1780;250"),
    ("Smernica o archivácii.txt", "Smernica o archivácii dokladov\nÚčtovné doklady sa uchovávajú desať rokov nasledujúcich po roku, ktorého sa týkajú.\nZa archív zodpovedá vedúci účtárne."),
];

/// Writes the files next to the library and adds them.
pub fn fill(engine: &Engine, dir: &std::path::Path) -> anyhow::Result<()> {
    let from = dir.join("demo-files");
    std::fs::create_dir_all(&from)?;
    for (name, text) in FILES {
        std::fs::write(from.join(name), text)?;
    }
    engine.send(Cmd::Add(vec![from]));
    Ok(())
}
