import { Glass } from "../shell/Glass.tsx";
import { Modal } from "../shell/Modal.tsx";
import { asks } from "./PresetsScreen.tsx";
import { presetButtons } from "../words/presets.ts";

export function LeaveDrafts({
  name,
  onLeave,
  onStay,
}: {
  name: string;
  onLeave: () => void;
  onStay: () => void;
}) {
  const { title, says, yes } = asks(name).leave;
  return (
    <Modal onCancel={() => onStay()}>
      <Glass className="ask" tint="orange" label={title}>
        <h2 className="ask-title">{title}</h2>
        <p className="ask-message">{says}</p>
        <div className="ask-buttons">
          <button type="button" className="capsule" autoFocus onClick={onStay}>
            {presetButtons.keepEditing()}
          </button>
          <button type="button" className="capsule danger" onClick={onLeave}>
            {yes}
          </button>
        </div>
      </Glass>
    </Modal>
  );
}
