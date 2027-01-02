import type { ReactNode } from "react";
import { Modal } from "./Modal.tsx";

const ignore = () => undefined;

export function Cover({ children }: { children: ReactNode }) {
  return (
    <Modal className="over" stays onCancel={ignore}>
      <div className="glass over-card">{children}</div>
    </Modal>
  );
}
