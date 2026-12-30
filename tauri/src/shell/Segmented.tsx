import { useSlide } from "../design/useSlide.ts";

export type Segment<Id extends string> = {
  id: Id;
  label: string;
  disabled?: boolean;
  title?: string | undefined;
};

export function Segmented<Id extends string>({
  name,
  options,
  chosen,
  pick,
}: {
  name: string;
  options: readonly Segment<Id>[];
  chosen: Id | null;
  pick: (id: Id) => void;
}) {
  const strip = useSlide(options.findIndex((option) => option.id === chosen));
  return (
    <div className="segmented" role="group" aria-label={name} ref={strip}>
      {options.map((option) => (
        <button
          key={option.id}
          type="button"
          aria-pressed={option.id === chosen}
          disabled={option.disabled}
          title={option.title}
          onClick={() => pick(option.id)}
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}
