#!/usr/bin/env python3
"""Fetch school-like test documents from Wikipedia (CC BY-SA) into .run/corpus.

Files are numbered so that the first N of them make a library of size N: the articles the
questions in queries.tsv ask about come first. Nothing fetched is committed."""
import csv, hashlib, html, json, pathlib, re, subprocess, sys, time, urllib.error, urllib.parse, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / ".run" / "corpus"
TOTAL = int(sys.argv[1]) if len(sys.argv) > 1 else 1000
CACHE = ROOT / ".run" / "cache"
MAX_CHARS = 6000  # about the length of school notes

SK = ["dejiny Slovenska", "stredovek", "starovek Rím Grécko", "svetová vojna", "slovenskí spisovatelia",
      "slovenská literatúra poézia", "biológia bunka", "živočíchy cicavce", "rastliny", "ľudské telo orgán",
      "chémia prvok zlúčenina", "fyzika zákon", "matematika veta geometria", "geografia Slovenska rieka pohorie",
      "štát Európy", "ekonómia trh", "účtovníctvo daň", "informatika počítač", "filozofia", "hudba výtvarné umenie",
      "vesmír planéta", "ekológia životné prostredie"]
EN = ["world history", "human biology", "economics", "computer science", "physics law"]


def get(url, tries=12):
    """One request at a time, and as patient as the server asks."""
    cache = CACHE / hashlib.sha256(url.encode()).hexdigest()
    if cache.exists():
        return cache.read_bytes()
    for n in range(tries):
        time.sleep(1.5)
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "RustyRagEval/0.1"})
            with urllib.request.urlopen(req, timeout=60) as r:
                body = r.read()
            if b'"error"' not in body[:200]:
                CACHE.mkdir(parents=True, exist_ok=True)
                cache.write_bytes(body)
            return body
        except urllib.error.HTTPError as e:
            if e.code != 429 or n == tries - 1:
                raise
            after = e.headers.get("Retry-After", "")
            wait = int(after) if after.isdigit() else min(30 * (n + 1), 180)
            print("asked to wait", wait, "s", file=sys.stderr, flush=True)
            time.sleep(wait)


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


def plain(w):
    """Wiki markup to readable text; good enough for search tests."""
    w = re.sub(r"<!--.*?-->|<ref[^>]*/>|<ref[^>]*>.*?</ref>|<(math|gallery|timeline|score)[^>]*>.*?</\1>", " ", w, flags=re.S)
    for pattern in (r"\{\{[^{}]*\}\}", r"\{\|[^{}]*?\|\}"):  # templates, then tables, inside out
        while True:
            w, n = re.subn(pattern, " ", w, flags=re.S)
            if not n:
                break
    w = re.sub(r"\[\[(?:Súbor|File|Image|Obrázok|Kategória|Category):(?:[^\[\]]|\[\[[^\]]*\]\])*\]\]", " ", w, flags=re.I)
    w = re.sub(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]", r"\1", w)
    w = re.sub(r"\[https?://\S+ ?([^\]]*)\]", r"\1", w)
    w = re.sub(r"'{2,}|<[^>]+>", "", w)
    w = re.sub(r"^=+\s*(.*?)\s*=+\s*$", r"\1", w, flags=re.M)
    w = re.sub(r"^[*#:;]+\s*", "", w, flags=re.M)
    w = html.unescape(w)
    return re.sub(r"\n\s*\n+", "\n\n", re.sub(r"[ \t]+", " ", w)).strip()


def texts_of(lang, titles):
    """{asked title: (real title, text)} for up to 50 pages in as few requests as it takes."""
    params = dict(prop="revisions", rvprop="content", rvslots="main", redirects=1, titles="|".join(titles))
    pages, renames, more = {}, {}, {}
    while True:
        answer = api(lang, **params, **more)
        q = answer["query"]
        for r in q.get("normalized", []) + q.get("redirects", []):
            renames[r["from"]] = r["to"]
        for page in q["pages"]:
            if "revisions" in page:
                pages[page["title"]] = plain(page["revisions"][0]["slots"]["main"]["content"])
        if "continue" not in answer:
            break
        more = answer["continue"]
    found = {}
    for t in titles:
        real = t
        for _ in range(3):
            real = renames.get(real, real)
        if real in pages:
            found[t] = (real, pages[real])
    return found


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    wanted = []
    with open(ROOT / "eval" / "queries.tsv", encoding="utf-8") as f:
        for row in csv.reader(f, delimiter="\t"):
            if row and not row[0].startswith("#"):
                wanted.append((row[1], row[2]))
                wanted += [tuple(x.split(":", 1)) for x in row[3].split("|") if len(row) > 3 and x]
    wanted = list(dict.fromkeys(wanted))
    per = TOTAL // len(SK) + 15
    lists = [search("sk", t, min(per, 100)) for t in SK] + [search("en", t, 30) for t in EN]
    # one from each topic in turn, so that any first N files are a mix
    rest = [l[i] for i in range(max(map(len, lists))) for l in lists if i < len(l)]
    queue = wanted + [x for x in dict.fromkeys(rest) if x not in wanted]
    n, names, seen, got = 0, [], set(), {}
    for i, (lang, title) in enumerate(queue):
        if n >= TOTAL:
            break
        if (lang, title) not in got:
            batch = [t for l, t in queue[i:] if l == lang][:50]
            found = texts_of(lang, batch)
            got.update({(lang, t): found.get(t, (t, "")) for t in batch})
        real, text = got[(lang, title)]
        if len(text) < (150 if (lang, title) in wanted else 600) or (lang, real) in seen:
            if (lang, title) in wanted:
                print("MISSING TARGET", lang, title, len(text), file=sys.stderr)
            continue
        seen.add((lang, real))
        n += 1
        text = f"{real}\n\n{text[:MAX_CHARS]}\n\nZdroj: {lang}.wikipedia.org, CC BY-SA 4.0\n"
        stem = f"sken{n:04d}"  # nobody names files well, so the names say nothing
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
    with open(OUT.parent / "corpus.tsv", "w", encoding="utf-8") as f:
        f.writelines(f"{a}\t{b}\t{c}\n" for a, b, c in names)
    print("done", n)


main()
