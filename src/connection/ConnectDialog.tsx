import { useState } from "react";
import { ConnectionForm } from "./ConnectionForm";
import { ConnectionPicker } from "./ConnectionPicker";
import type { Connections } from "./useConnections";

/** The window with the saved connections, or with the form if there is none. */
export function ConnectDialog({
  connections,
  onClose,
}: {
  connections: Connections;
  onClose: () => void;
}) {
  /** The ID of the one that is changing, `new`, or null to see the list. */
  const [editing, setEditing] = useState<string | null>(null);
  const { saved, forgetProblem } = connections;
  const close = () => {
    forgetProblem();
    onClose();
  };
  if (editing !== null || saved.length === 0) {
    return (
      <ConnectionForm
        connection={saved.find(({ id }) => id === editing)}
        connections={connections}
        hasBack={saved.length > 0}
        onDone={() => {
          forgetProblem();
          setEditing(null);
        }}
        onClose={close}
      />
    );
  }
  return (
    <ConnectionPicker
      connections={connections}
      onAdd={() => setEditing("new")}
      onEdit={setEditing}
      onClose={close}
    />
  );
}
