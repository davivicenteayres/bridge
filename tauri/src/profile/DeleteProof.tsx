import { useEffect, useState } from "react";
import { deleteProof } from "./profile.ts";

export type AsksPresence = () => Promise<boolean>;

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
