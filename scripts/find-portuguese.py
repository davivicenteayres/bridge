#!/usr/bin/env python3
import json, pathlib, re, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
LETTERS = re.compile(r"[ãõâêôçáéíóúà]", re.IGNORECASE)
WORD = re.compile(r"[a-zà-ÿ]+")
HOLE = re.compile(r"\{[^{}]*\}")
DOTS = re.compile(r"…|\.{2,}")
SAME_WORD = {"commit", "mac", "preset"}
ALIKE = str.maketrans({"i": "l", "1": "l", "|": "l", "0": "o"})


def sides(value):
    if "pt" in value and "en" in value:
        yield value["pt"], value["en"]
        return
    for inner in value.values():
        if isinstance(inner, dict):
            yield from sides(inner)


def phrases(folder=ROOT / "Resources/words"):
    for file in sorted(folder.glob("*.json")):
        for group in json.loads(file.read_text()).values():
            for pair in sides(group):
                if all(isinstance(one, str) for one in pair):
                    yield pair


def words(text):
    return set(WORD.findall(HOLE.sub(" ", text).lower()))


def finder(pairs):
    pairs = list(pairs)
    english = set().union(*(words(en) for _, en in pairs))
    portuguese = set().union(*(words(pt) for pt, _ in pairs)) - english
    whole = {pt for pt, en in pairs if pt != en} - {en for _, en in pairs}

    def why(text, kept=()):
        text = " ".join(text.split())
        for one in kept:
            text = one.sub(" ", text).strip()
        found = sorted(words(text) & portuguese)
        if found:
            return f"tem palavras em português: {', '.join(found)}"
        if text in whole:
            return "é a frase em português"
        return "tem letras do português" if LETTERS.search(text) else None

    return why


def forgotten(pairs):
    pairs = [(pt, en, words(pt), words(en)) for pt, en in pairs]
    translated = set().union(*(pt - en for _, _, pt, en in pairs))
    english = set().union(*(en - pt for _, _, pt, en in pairs))
    kept = translated - english - SAME_WORD
    allow = allowed()
    for pt, en, _, seen in pairs:
        rest = en
        for one in allow:
            rest = one.sub(" ", rest)
        if seen & kept:
            yield en, f"tem palavras em português: {', '.join(sorted(seen & kept))}"
        elif LETTERS.search(rest):
            yield en, "tem letras do português"


def check_phrases(folder):
    pairs = list(phrases(folder))
    if len(pairs) < 1000:
        sys.exit(f"find-portuguese: só li {len(pairs)} frase(s) em {folder}: assim não provo nada.")
    left = list(forgotten(pairs))
    for text, reason in left:
        print(f"frases: o inglês '{text}' {reason}")
    if not left:
        print(f"find-portuguese: {len(pairs)} frases em inglês, nenhuma com português.")
    sys.exit(1 if left else 0)


def plain(text):
    return re.sub(r"[^\w]", "", text.lower().translate(ALIKE))


def given(token, names):
    before, after = (plain(part) for part in DOTS.split(token, maxsplit=1))
    return len(before) > 1 and any(name.startswith(before) and name.endswith(after) for name in names)


def unnoised(line, seen, ends):
    line = DOTS.sub("…", line)
    for text in sorted((DOTS.sub("…", one) for one in seen if DOTS.search(one)), key=len, reverse=True):
        line = line.replace(text, " ")
    names = {plain(text) for text in seen if "-" in text and " " not in text}
    line = " ".join(token for token in line.split() if "…" not in token or not given(token, names))
    if "…" not in line or len(plain(line)) < 2 or (line.endswith("…") and plain(line) in ends):
        return None
    return line


def cuts(lines, seen, ends=frozenset()):
    dotted = [[plain(part) for part in DOTS.split(text)] for text in seen if DOTS.search(text)]
    for line in lines:
        if "\t" in line:
            text, *about = line.split("\t")
            yield text, " · ".join(about)
            continue
        if (line := unnoised(line, seen, ends)) is None:
            continue
        before, after = (plain(part) for part in DOTS.split(line, maxsplit=1))
        if any(one[at].endswith(before[-12:]) and one[at + 1].startswith(after[:12]) for one in dotted for at in range(len(one) - 1)):
            continue
        whole = [text for text in seen if before and plain(text).startswith(before) and plain(text).endswith(after)]
        yield min(whole or [line], key=len), f"na imagem lê-se '{line}'"


def allowed():
    return [re.compile(one) for one in json.loads((ROOT / "scripts/demo-in-portuguese.json").read_text())]


def main():
    if sys.argv[1:2] == ["--phrases"] and len(sys.argv) <= 3:
        check_phrases(pathlib.Path(sys.argv[2]) if len(sys.argv) == 3 else ROOT / "Resources/words")
    if len(sys.argv) not in (3, 4):
        sys.exit("uso: find-portuguese.py TELA ARQUIVO_COM_UM_TEXTO_POR_LINHA [ARQUIVO_COM_OS_CORTADOS] | --phrases [PASTA]")
    screen, file, *cut = sys.argv[1:]
    seen = [line.strip() for line in pathlib.Path(file).read_text(encoding="utf-8").splitlines() if line.strip()]
    if len(seen) < 5:
        sys.exit(f"find-portuguese: em {screen} só li {len(seen)} texto(s): assim não provo nada.")
    why, kept = finder(phrases()), allowed()
    ends = {plain(en) for _, en in phrases() if en.endswith(".")}
    left = {text: reason for text in dict.fromkeys(seen) if (reason := why(text, kept))}
    for text, reason in left.items():
        print(f"{screen}: '{text}' {reason}")
    short = list(cuts([line for one in cut for line in pathlib.Path(one).read_text(encoding="utf-8").splitlines() if line.strip()], seen, ends))
    for text, about in short:
        print(f"{screen}: '{text}' está cortado: {about}")
    sys.exit(1 if left or short else 0)


if __name__ == "__main__":
    main()
