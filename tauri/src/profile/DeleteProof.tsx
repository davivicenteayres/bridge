import { useEffect, useState } from "react";
import { deleteProof, type AsksPresence } from "./profile.ts";

export function DeleteProof({ asks }: { asks: AsksPresence | undefined }) {
  const [isMissing, setIsMissing] = useState(false);
  useEffect(() => {
    let isOpen = true;
    void asks?.().then(
      (told) => {
        if (isOpen) setIsMissing(told);
      },
      () => {},
    );
    return () => {
      isOpen = false;
    };
  }, [asks]);
  return <p className="ask-message">{deleteProof(isMissing)}</p>;
}
