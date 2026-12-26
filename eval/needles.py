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
    ("Zálohy miezd sa vyplácajú len do desiateho dňa v mesiaci.", "dokedy môžem pýtať peniaze pred výplatou"),
    ("Výťah v zadnom vchode má revíziu objednanú na marec.", "kedy príde technik skontrolovať zdviž"),
    ("Stravovacie poukážky si treba prevziať osobne u pani z personálneho.", "kde dostanem lístky na obed"),
    ("Tlačiareň na chodbe berie toner s označením na konci sedem.", "akú náplň kúpiť do spoločnej tlačiarne"),
    ("Kľúče od serverovne má iba správca siete a vedúci prevádzky.", "kto sa dostane k počítačom v uzamknutej miestnosti"),
    ("Nájomné za sklad sa zvyšuje od januára o päť percent.", "o koľko zdražie prenájom skladovacích priestorov"),
    ("Dovolenku nad tri dni treba nahlásiť aspoň dva týždne vopred.", "ako skoro mám povedať, že chcem voľno"),
    ("Pečiatka firmy sa nesmie vynášať mimo kancelárie.", "môžem si vziať razítko domov"),
    ("Zmluvu s upratovacou firmou možno vypovedať s mesačnou lehotou.", "za aký čas vieme ukončiť spoluprácu s upratovačmi"),
    ("Archív účtovných dokladov sa uchováva desať rokov.", "ako dlho musíme držať staré faktúry"),
    ("Hlavný uzáver vody sa nachádza v pivnici za červenými dverami.", "kde zastavím prívod vody pri havárii"),
    ("Firemný telefón sa po skončení pracovného pomeru vracia na recepciu.", "komu odovzdať mobil keď odchádzam z práce"),
    ("Objednávky nad tisíc eur podpisuje vždy konateľ.", "kto schvaľuje drahšie nákupy"),
    ("Lekárničku dopĺňa zdravotnícka hliadka každý polrok.", "kto sa stará o obväzy a náplasti"),
    ("Kamerový záznam z vchodu sa maže po siedmich dňoch.", "ako dlho ostávajú nahrávky od dverí"),
    ("Poplatok za vedenie účtu banka strháva posledný pracovný deň.", "kedy nám banka účtuje peniaze za konto"),
    ("Školenie o požiarnej ochrane bude v septembri v jedálni.", "kde a kedy sa budeme učiť čo robiť pri ohni"),
    ("Smeti sa vyvážajú v pondelok skoro ráno.", "v ktorý deň prídu smetiari"),
    ("Reklamácie tovaru vybavuje oddelenie nákupu do tridsiatich dní.", "na koho sa obrátiť s chybnou dodávkou"),
    ("Návštevy sa zapisujú do zošita pri vrátnici.", "kde sa evidujú hostia"),
    ("Heslo na wifi pre hostí visí na nástenke v kuchynke.", "ako sa pripojí návšteva na internet"),
    ("Klimatizácia sa nesmie nastavovať pod dvadsaťdva stupňov.", "aká je najnižšia povolená teplota chladenia"),
    ("Preddavok na energie sa platí štvrťročne dopredu.", "ako často posielame zálohu za elektrinu a plyn"),
    ("Skartovanie starých spisov robí externá firma raz ročne.", "kto likviduje vyradené papiere"),
    ("The company car must be refuelled before it is returned.", "treba dotankovať služobné auto"),
    ("Expense reports older than three months will not be reimbursed.", "dokedy musím odovzdať bločky na preplatenie"),
    ("The reception phone is forwarded to the manager after five.", "kto dvíha telefón po pracovnej dobe"),
    ("Passwords expire every ninety days and cannot be reused.", "ako často si musím meniť heslo"),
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

# never a copy of an article that is asked about: it would count as a miss for that question
asked = set()
for line in (ROOT / "eval" / "queries.tsv").read_text(encoding="utf-8").splitlines():
    c = line.split("\t")
    if not line.startswith("#") and len(c) > 2:
        asked.add((c[1], c[2]))
        asked.update(tuple(x.split(":", 1)) for x in "|".join(c[3:]).split("|") if x)
listed = [line.split("\t") for line in (ROOT / ".run" / "corpus.tsv").read_text(encoding="utf-8").splitlines()]
sources = sorted(ROOT / ".run" / "corpus" / f for f, lang, title in listed if f.endswith(".txt") and (lang, title) not in asked)
sources = [p for p in sources if p.stat().st_size > 4000]
rows = []
for i, (fact, question) in enumerate(FACTS):
    # three long articles glued together, the fact somewhere in the middle one
    parts = [p.read_text(encoding="utf-8") for p in r.sample(sources, 3)]
    middle = parts[1].split("\n\n")
    middle.insert(len(middle) // 2, fact)
    parts[1] = "\n\n".join(middle)
    name = f"sken-n{i:02d}.txt"
    (OUT / name).write_text("\n\n".join(parts), encoding="utf-8")
    rows.append((question, name, fact))
(ROOT / ".run" / "needle-queries.tsv").write_text("".join(f"{q}\t{n}\t{f}\n" for q, n, f in rows), encoding="utf-8")
print(len(rows), "documents with a buried fact")
