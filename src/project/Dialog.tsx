import { useId, useLayoutEffect, useRef, type ReactNode } from "react";

/** A window over the app that has to be closed before going on. Escape closes it. */
export function Dialog({
  title,
  text,
  onClose,
  content,
  children,
}: {
  title: string;
  text: string;
  onClose: () => void;
  /** What goes between the text and the buttons, which makes it wider. */
  content?: ReactNode;
  /** The buttons, with the safest one first. */
  children: ReactNode;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [titleId, textId] = [useId(), useId()];

  // Before it leaves the page, so the focus goes back to where it was.
  useLayoutEffect(() => {
    const element = dialog.current;
    element?.showModal();
    return () => element?.close();
  }, []);

  return (
    <dialog
      ref={dialog}
      aria-labelledby={titleId}
      aria-describedby={textId}
      className={`m-auto max-h-[calc(100vh-2rem)] w-[calc(100%-2rem)] flex-col ${content ? "max-w-lg" : "max-w-md"} rounded-2xl border border-line bg-panel text-text shadow-lg backdrop:bg-bg/70 open:flex`}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      <div className="min-h-0 overflow-y-auto p-6 pb-2">
        <h2 id={titleId} className="text-2xl font-bold">
          {title}
        </h2>
        <p id={textId} className="mt-2 break-words text-muted">
          {text}
        </p>
        {content}
      </div>
      <div className="flex shrink-0 flex-wrap gap-2 p-6 pt-4">{children}</div>
    </dialog>
  );
}
