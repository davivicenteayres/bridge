import { useEffect, useState } from "react";
import { Segmented } from "../shell/Segmented.tsx";
import { languageCard } from "../words/speaking.ts";
import {
  choices,
  choose,
  coreLanguage,
  type LanguageChoice,
  type LanguageSource,
} from "./language.ts";

export function LanguageRow({
  source = coreLanguage,
  first = null,
}: {
  source?: LanguageSource;
  first?: LanguageChoice | null;
}) {
  const [chosen, setChosen] = useState(first);
  const [hasFailed, setFailed] = useState(false);
  useEffect(() => {
    let isHere = true;
    source.read().then(
      (kept) => {
        if (isHere) setChosen((now) => now ?? kept);
      },
      () => false,
    );
    return () => {
      isHere = false;
    };
  }, [source]);
  const pick = (choice: LanguageChoice) => {
    const before = chosen;
    setChosen(choice);
    setFailed(false);
    choose(source, choice).catch(() => {
      setChosen(before);
      setFailed(true);
    });
  };
  return (
    <li>
      <div>
        <span>{languageCard.title()}</span>
        {hasFailed ? (
          <small className="problem" role="alert">
            {languageCard.notSaved()}
          </small>
        ) : null}
      </div>
      <Segmented name={languageCard.title()} options={choices()} chosen={chosen} pick={pick} />
    </li>
  );
}
