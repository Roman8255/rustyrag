#!/usr/bin/env python3
"""Fetch school-like test documents from Wikipedia (CC BY-SA) into .run/corpus.

Files are numbered so that the first N of them make a library of size N: the articles the
questions in queries.tsv ask about come first. Nothing fetched is committed."""
import csv, json, pathlib, re, subprocess, sys, time, urllib.parse, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / ".run" / "corpus"
TOTAL = int(sys.argv[1]) if len(sys.argv) > 1 else 1000
MAX_CHARS = 6000  # about the length of school notes

SK = ["dejiny Slovenska", "stredovek", "starovek Rím Grécko", "svetová vojna", "slovenskí spisovatelia",
      "slovenská literatúra poézia", "biológia bunka", "živočíchy cicavce", "rastliny", "ľudské telo orgán",
      "chémia prvok zlúčenina", "fyzika zákon", "matematika veta geometria", "geografia Slovenska rieka pohorie",
      "štát Európy", "ekonómia trh", "účtovníctvo daň", "informatika počítač", "filozofia", "hudba výtvarné umenie",
      "vesmír planéta", "ekológia životné prostredie"]
EN = ["world history", "human biology", "economics", "computer science", "physics law"]


def get(url, tries=5):
    for n in range(tries):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "RustyRagEval/0.1"})
            with urllib.request.urlopen(req, timeout=30) as r:
                return r.read()
        except Exception as e:
            if n == tries - 1:
                raise
            time.sleep(2 ** n * 2 if "429" in str(e) else 1)


def api(lang, **params):
    params.update(action="query", format="json", formatversion="2", maxlag="5")
    url = f"https://{lang}.wikipedia.org/w/api.php?" + urllib.parse.urlencode(params)
    for n in range(6):
        answer = json.loads(get(url))
        if "query" in answer:
            return answer
        print("waiting:", answer.get("error", {}).get("code"), file=sys.stderr)
        time.sleep(5 * (n + 1))
    raise RuntimeError("no answer: " + json.dumps(answer)[:200])


def search(lang, term, limit):
    hits = api(lang, list="search", srsearch=term, srlimit=limit, srnamespace=0)["query"]["search"]
    return [(lang, h["title"]) for h in hits]


def text_of(lang, title):
    page = api(lang, prop="extracts", explaintext=1, redirects=1, titles=title)["query"]["pages"][0]
    return page.get("title", title), page.get("extract", "")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    wanted = []
    with open(ROOT / "eval" / "queries.tsv", encoding="utf-8") as f:
        for row in csv.reader(f, delimiter="\t"):
            if row and not row[0].startswith("#"):
                wanted.append((row[1], row[2]))
    wanted = list(dict.fromkeys(wanted))
    per = TOTAL // len(SK) + 15
    lists = [search("sk", t, min(per, 100)) for t in SK] + [search("en", t, 30) for t in EN]
    # one from each topic in turn, so that any first N files are a mix
    rest = [l[i] for i in range(max(map(len, lists))) for l in lists if i < len(l)]
    queue = wanted + [x for x in dict.fromkeys(rest) if x not in wanted]
    n, names, seen = 0, [], set()
    for lang, title in queue:
        if n >= TOTAL:
            break
        try:
            real, text = text_of(lang, title)
        except Exception as e:
            print("skip", title, e, file=sys.stderr)
            continue
        if len(text) < 600 or (lang, real) in seen:
            if (lang, title) in wanted:
                print("MISSING TARGET", lang, title, len(text), file=sys.stderr)
            continue
        seen.add((lang, real))
        n += 1
        text = f"{real}\n\n{text[:MAX_CHARS]}\n\nZdroj: {lang}.wikipedia.org, CC BY-SA 4.0\n"
        stem = f"{n:04d} {re.sub(r'[/\\:*?\"<>|]', ' ', real)[:80]}"
        path = OUT / f"{stem}.txt"
        path.write_text(text, encoding="utf-8")
        if n % 5 == 0:  # every fifth as a Word file, to exercise that reader too
            docx = OUT / f"{stem}.docx"
            if subprocess.run(["textutil", "-convert", "docx", "-inputencoding", "UTF-8", "-output", docx, path]).returncode == 0:
                path.unlink()
                path = docx
        names.append((path.name, lang, title))
        if n % 100 == 0:
            print(n, "files", flush=True)
        time.sleep(0.2)
    with open(OUT.parent / "corpus.tsv", "w", encoding="utf-8") as f:
        f.writelines(f"{a}\t{b}\t{c}\n" for a, b, c in names)
    print("done", n)


main()
