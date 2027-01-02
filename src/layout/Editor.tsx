import { useCallback, useLayoutEffect, useRef, useState } from "react";
import { ChatPanel } from "../chat/ChatPanel";
import { ConnectDialog } from "../connection/ConnectDialog";
import { useConnections } from "../connection/useConnections";
import { Header } from "../header/Header";
import { InspectorPanel } from "../inspector/InspectorPanel";
import { useMaterialPreview } from "../inspector/useMaterialPreview";
import { useTransformPreview } from "../inspector/useTransformPreview";
import { OpeningNotice } from "../project/OpeningNotice";
import { ProjectDialogs } from "../project/ProjectDialogs";
import { SaveNotice } from "../project/SaveNotice";
import { useProject } from "../project/useProject";
import type { Navigation } from "../viewer/navigation";
import { useScene } from "../viewer/useScene";
import { Viewer } from "../viewer/Viewer";
import { hasNativeButtons } from "../window/platform";
import { useIsMaximized } from "../window/useIsMaximized";
import { AgentNotice } from "./AgentNotice";
import { EditingContext } from "./EditingContext";
import { ErrorNotice } from "./ErrorNotice";
import { PartsPanel } from "./PartsPanel";
import { useShortcuts } from "./useShortcuts";

const NO_STEPS = { canUndo: false, canRedo: false };

/** The main screen: the model in the center and its panels around it. */
export function Editor() {
  const scene = useScene();
  const { parts, openedModels, selectedId, selectPart, opening, isAgentWorking, edit } = scene;
  // What is changed while another model opens would be lost when it appears.
  const isOpening = opening !== null;
  const canEdit = !isOpening && !isAgentWorking;
  const history = !canEdit ? { ...scene.history, ...NO_STEPS } : scene.history;
  const project = useProject(scene);
  const connections = useConnections();
  const [isConnecting, setIsConnecting] = useState(false);
  const transform = useTransformPreview(parts, scene);
  const material = useMaterialPreview(transform.parts, edit);
  const { cancel: cancelTransform } = transform;
  const { cancel: cancelMaterial } = material;
  useLayoutEffect(() => {
    if (!isAgentWorking) return;
    // The engine only takes what was confirmed before, so nothing else can stay on screen.
    cancelTransform();
    cancelMaterial();
  }, [isAgentWorking, cancelTransform, cancelMaterial]);
  const deletePart = useCallback(
    (partId: string) => void edit("delete_part", { part_id: partId }),
    [edit],
  );
  const deleteSelected = useCallback(() => {
    if (selectedId) deletePart(selectedId);
  }, [deletePart, selectedId]);
  useShortcuts({
    canEdit,
    undo: history.undo,
    redo: history.redo,
    deleteSelected,
    save: project.save,
    open: project.open,
  });
  const setVisibility = (partId: string, isVisible: boolean) =>
    void edit("set_visibility", { part_id: partId, visible: isVisible });
  const navigationRef = useRef<Navigation>(null);
  const isMaximized = useIsMaximized();
  const { problem, has_file } = project.status;
  const error = project.error ?? scene.error;

  // Without the bar of the system, nothing else separates the window from the ones behind.
  const hasBorder = !isMaximized && !hasNativeButtons();
  return (
    <EditingContext value={!isAgentWorking}>
      <div className={`flex h-screen flex-col ${hasBorder ? "border border-line" : ""}`}>
        <Header
          project={project}
          history={history}
          modelName={connections.chosen?.name}
          onConnect={() => setIsConnecting(true)}
          isMaximized={isMaximized}
        />
        <div className="grid min-h-0 flex-1 grid-cols-[316px_1fr] grid-rows-2 lg:grid-cols-[232px_1fr_316px] lg:grid-rows-1">
          <div className="contents" inert={isOpening}>
            <PartsPanel
              parts={material.parts}
              selectedId={selectedId}
              onSelect={selectPart}
              onFrame={(part) => navigationRef.current?.framePart(part)}
              onSetVisibility={setVisibility}
            />
          </div>
          <main className="col-start-2 row-span-2 row-start-1 flex min-h-0 min-w-0 flex-col lg:row-span-1">
            <div className="relative min-w-0 flex-[1_0_200px] bg-viewport">
              <div className="contents" inert={isOpening}>
                <Viewer
                  navigationRef={navigationRef}
                  transform={transform}
                  triedMaterial={material.tried}
                  openedModels={openedModels}
                  selectedId={selectedId}
                  onSelect={selectPart}
                />
              </div>
              <div className="absolute inset-x-4 top-4 mx-auto grid max-w-lg gap-2 empty:hidden">
                {opening && <OpeningNotice opening={opening} onCancel={scene.cancelOpening} />}
                {problem && project.isProblemShown && (
                  <SaveNotice
                    problem={problem}
                    hasFile={has_file}
                    onSaveAs={project.saveAs}
                    onReplace={project.replaceFile}
                    onClose={() => project.showProblem(false)}
                  />
                )}
                {error && <ErrorNotice error={error} />}
              </div>
              {isAgentWorking && <AgentNotice />}
            </div>
            <div className="contents" inert={isOpening}>
              <ChatPanel
                projectName={project.name}
                selectedId={selectedId}
                isConnected={connections.chosen !== undefined}
                // Before the first model arrives, nobody knows.
                isEmpty={openedModels > 0 && parts.length === 0}
                canUndo={history.canUndo}
                onConnect={() => setIsConnecting(true)}
              />
            </div>
          </main>
          <div className="contents" inert={isOpening}>
            <InspectorPanel
              part={material.parts.find((part) => part.id === selectedId)}
              parts={parts}
              onRename={(partId, name) => edit("rename_part", { part_id: partId, name })}
              onSetVisibility={setVisibility}
              onDelete={deletePart}
              onPreviewMaterial={material.preview}
              onCommitMaterial={material.commit}
              transform={transform}
              onPlaceOnFloor={(partId) => void edit("place_on_floor", { part_id: partId })}
              onReset={(partId) => void edit("reset_part", { part_id: partId })}
              onSelect={selectPart}
              onChangeMaterial={(partId, change) =>
                edit("set_material", { part_id: partId, ...change })
              }
            />
          </div>
        </div>
        {isConnecting && (
          <ConnectDialog connections={connections} onClose={() => setIsConnecting(false)} />
        )}
        <ProjectDialogs project={project} />
      </div>
    </EditingContext>
  );
}
