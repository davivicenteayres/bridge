import type { ReactNode } from "react";
import { Modal } from "./Modal.tsx";

const stays = () => undefined;

export function Cover({ children }: { children: ReactNode }) {
  return (
    <Modal className="over" onCancel={stays}>
      <div
        className="glass over-card"
        onKeyDown={(event) => {
          if (event.key === "Escape") event.preventDefault();
        }}
      >
        {children}
      </div>
    </Modal>
  );
}
