#!/usr/bin/env python3
"""Made-up invoices and contracts that look alike, and questions about single ones: the hard
case for an accountant. No real firms, people or numbers. Writes .run/invoices and their list."""
import pathlib, random

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / ".run" / "invoices"
OUT.mkdir(parents=True, exist_ok=True)
r = random.Random(2026)

A = ["Modrá", "Zelená", "Horná", "Dolná", "Nová", "Stará", "Tichá", "Jasná", "Severná", "Južná"]
B = ["Lúka", "Dolina", "Hruška", "Studňa", "Lipa", "Skala", "Breza", "Ryba"]
FIRMS = [f"{a} {b} s.r.o." for a in A for b in B]
THINGS = ["kancelársky papier", "tonery do tlačiarne", "upratovacie služby", "opravu strechy", "prenájom kopírky",
          "dodávku elektriny", "účtovný softvér", "kancelárske stoličky", "poštovné služby", "servis klimatizácie",
          "webové stránky", "dopravu tovaru", "stravné lístky", "školenie BOZP", "revíziu hasiacich prístrojov"]
MONTHS = ["január", "február", "marec", "apríl", "máj", "jún", "júl", "august", "september", "október", "november", "december"]

docs, asks, pairs = [], [], set()
for i in range(400):
    while True:
        firm, thing, month = r.choice(FIRMS), r.choice(THINGS), r.randrange(12)
        if (firm, thing) not in pairs:
            break
    pairs.add((firm, thing))
    number = f"2026-{1000 + i}"
    amount = f"{r.randrange(20, 4000)},{r.randrange(100):02d}"
    if i % 8 == 7:
        text = (f"Zmluva o dielo č. {number}\nDodávateľ: {firm}\nPredmet zmluvy: {thing}.\n"
                f"Zmluva sa uzatvára od 1. {month + 1}. 2026 na dobu jedného roka.\nMesačná cena je {amount} EUR bez DPH.\n"
                f"Výpovedná lehota je {r.randrange(1, 4)} mesiace.\n")
        ask = f"zmluva s firmou {firm} na {thing}"
    else:
        text = (f"Faktúra č. {number}\nDodávateľ: {firm}\nOdberateľ: Ukážková spoločnosť a.s.\n"
                f"Fakturujeme vám {thing} za {MONTHS[month]} 2026.\nSuma na úhradu: {amount} EUR vrátane DPH.\n"
                f"Variabilný symbol: {number.replace('-', '')}\nSplatnosť: 14 dní od vystavenia.\n")
        ask = r.choice([f"faktúra číslo {number}", f"koľko sme platili firme {firm} za {thing}",
                        f"faktúra na sumu {amount} EUR", f"{firm} {thing} {MONTHS[month]}"])
    name = f"sken-f{i:04d}.txt"
    (OUT / name).write_text(text, encoding="utf-8")
    docs.append(name)
    asks.append((ask, name))

with open(ROOT / ".run" / "invoices.tsv", "w", encoding="utf-8") as f:
    f.writelines(f"{n}\n" for n in docs)
with open(ROOT / ".run" / "invoice-queries.tsv", "w", encoding="utf-8") as f:
    f.writelines(f"{a}\t{n}\n" for a, n in asks[::8][:25] + asks[7::8][:15])
print(len(docs), "documents")
