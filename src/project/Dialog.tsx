import { useEffect, useId, useRef, type ReactNode } from "react";

/** A question that has to be answered before going on. Escape closes it. */
export function Dialog({
  title,
  text,
  onClose,
  children,
}: {
  title: string;
  text: string;
  onClose: () => void;
  /** The buttons, with the safest one first. */
  children: ReactNode;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [titleId, textId] = [useId(), useId()];

  useEffect(() => {
    const element = dialog.current;
    element?.showModal();
    return () => element?.close();
  }, []);

  return (
    <dialog
      ref={dialog}
      aria-labelledby={titleId}
      aria-describedby={textId}
      className="m-auto w-[calc(100%-2rem)] max-w-md rounded-2xl border border-line bg-panel p-6 text-text shadow-lg backdrop:bg-bg/70"
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      <h2 id={titleId} className="text-2xl font-bold">
        {title}
      </h2>
      <p id={textId} className="mt-2 break-words text-muted">
        {text}
      </p>
      <div className="mt-6 flex flex-wrap gap-2">{children}</div>
    </dialog>
  );
}
