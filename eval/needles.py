#!/usr/bin/env python3
"""Facts buried in the middle of long documents whose heading is about something else, asked for
in other words. Shows that search reads the inside of files. Run after fetch.py."""
import pathlib, random

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / ".run" / "needles"
OUT.mkdir(parents=True, exist_ok=True)
r = random.Random(7)

# (the buried sentence, the question in other words)
FACTS = [
    ("Náhradný kľúč od archívu je uložený u vrátnika v obálke so žltou pečaťou.", "kde nájdem druhý kľúč k miestnosti so starými spismi"),
    ("Kávovar v zasadačke treba odvápniť vždy prvý piatok v mesiaci.", "kedy sa čistí prístroj na kávu od vodného kameňa"),
    ("Služobné auto má letné pneumatiky odložené v sklade za kotolňou.", "kam sme dali gumy na firemné vozidlo"),
    ("Heslo k poštovej schránke podateľne mení účtovníčka každý štvrťrok.", "kto a ako často obnovuje prístup do mailu podateľne"),
    ("Pri inventúre chýbali tri kalkulačky a jeden skartovač.", "čo sa nenašlo pri sčítaní majetku"),
    ("Upratovačka prichádza v utorok a vo štvrtok po šestnástej hodine.", "v ktoré dni sa upratuje"),
    ("Dodávateľ vody do automatu mešká, ďalší závoz bude až po sviatkoch.", "prečo nie sú nové barely s pitnou vodou"),
    ("Parkovacie miesto číslo dvanásť je vyhradené pre návštevy z daňového úradu.", "kde má zaparkovať kontrola z finančnej správy"),
    ("Poistná zmluva na budovu kryje aj škody po zatopení z prasknutého potrubia.", "máme zaplatené, keď nás vytopí pokazená rúra"),
    ("Cestovné príkazy sa odovzdávajú v modrom zakladači na druhom poschodí.", "kam dať papiere po služobnej ceste"),
    ("The fire extinguishers must be inspected again before the end of June.", "dokedy treba skontrolovať hasiace prístroje"),
    ("Overtime is compensated with time off unless the director approves payment.", "preplácajú sa nadčasy alebo sa berie voľno"),
]

sources = sorted(p for p in (ROOT / ".run" / "corpus").glob("*.txt") if p.stat().st_size > 4000)
rows = []
for i, (fact, question) in enumerate(FACTS):
    # three long articles glued together, the fact somewhere in the middle one
    parts = [p.read_text(encoding="utf-8") for p in r.sample(sources, 3)]
    middle = parts[1].split("\n\n")
    middle.insert(len(middle) // 2, fact)
    parts[1] = "\n\n".join(middle)
    name = f"sken-n{i:02d}.txt"
    (OUT / name).write_text("\n\n".join(parts), encoding="utf-8")
    rows.append((question, name))
(ROOT / ".run" / "needle-queries.tsv").write_text("".join(f"{q}\t{n}\n" for q, n in rows), encoding="utf-8")
print(len(rows), "documents with a buried fact")
