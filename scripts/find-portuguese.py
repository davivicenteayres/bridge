#!/usr/bin/env python3
import json, pathlib, re, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
LETTERS = re.compile(r"[ãõâêôçáéíóúà]", re.IGNORECASE)
WORD = re.compile(r"[a-zà-ÿ]+")
HOLE = re.compile(r"\{[^{}]*\}")


def sides(value):
    if "pt" in value and "en" in value:
        yield value["pt"], value["en"]
        return
    for inner in value.values():
        if isinstance(inner, dict):
            yield from sides(inner)


def phrases():
    for file in sorted((ROOT / "Resources/words").glob("*.json")):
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

    def why(text):
        text = " ".join(text.split())
        found = sorted(words(text) & portuguese)
        if found:
            return f"tem palavras portuguesas: {', '.join(found)}"
        if text in whole:
            return "é a frase portuguesa"
        return "tem letras portuguesas" if LETTERS.search(text) else None

    return why


def allowed():
    return [re.compile(one) for one in json.loads((ROOT / "scripts/demo-in-portuguese.json").read_text())]


def main():
    if len(sys.argv) != 3:
        sys.exit("uso: find-portuguese.py TELA ARQUIVO_COM_UM_TEXTO_POR_LINHA")
    screen, file = sys.argv[1:]
    seen = [line.strip() for line in pathlib.Path(file).read_text(encoding="utf-8").splitlines() if line.strip()]
    if len(seen) < 5:
        sys.exit(f"find-portuguese: em {screen} só li {len(seen)} texto(s): assim não provo nada.")
    why, kept = finder(phrases()), allowed()
    left = {text: reason for text in dict.fromkeys(seen) if not any(one.fullmatch(text) for one in kept) and (reason := why(text))}
    for text, reason in left.items():
        print(f"{screen}: '{text}' {reason}")
    sys.exit(1 if left else 0)


if __name__ == "__main__":
    main()
