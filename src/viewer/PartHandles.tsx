import { useFrame, useThree } from "@react-three/fiber";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Quaternion, Vector3, type Group, type PerspectiveCamera, type Vector2 } from "three";
import { useToken } from "../theme/useToken";
import { isMac } from "../window/platform";
import { createHandleControl, type ShownHandles } from "./handleControl";
import {
  ARROW_LENGTH,
  ARROW_START,
  canMoveAlong,
  handleFrame,
  metersPerPixel,
  RING_RADIUS,
  SCALE_LENGTH,
  scaleDirection,
  type DragResult,
  type HandleMode,
  type HandleView,
} from "./handles";
import type { ScenePart } from "./scene";

const UP = new Vector3(0, 1, 0);
const FORWARD = new Vector3(0, 0, 1);
const TIP_LENGTH = 18;
const FADED = 0.35;
/** Draws the border of each handle first, and all of them after the model. */
const ORDER = { border: 1000, fill: 1001 };

/** In pixels, how much each layer grows around the line. */
const LAYERS = [
  { name: "border", growth: 1.5 },
  { name: "fill", growth: 0 },
] as const;

/** One layer of a handle: a plain color, over everything else. */
function HandleMesh({
  layer,
  color,
  opacity,
  position,
  children,
}: {
  layer: "border" | "fill";
  color: string;
  opacity: number;
  position?: number;
  children: React.ReactNode;
}) {
  return (
    <mesh renderOrder={ORDER[layer]} position-y={position ?? 0} raycast={() => null}>
      {children}
      <meshBasicMaterial
        color={color}
        opacity={opacity}
        transparent
        depthTest={false}
        depthWrite={false}
        toneMapped={false}
      />
    </mesh>
  );
}

function StraightHandle({
  end,
  tip,
  color,
  opacity,
}: {
  end: number;
  tip: "cone" | "ball";
  color: string;
  opacity: number;
}) {
  const border = useToken("--panel");
  const lineEnd = tip === "cone" ? end - TIP_LENGTH : end;
  return LAYERS.map(({ name, growth }) => {
    const look = { layer: name, color: name === "border" ? border : color, opacity };
    return (
      <group key={name}>
        <HandleMesh {...look} position={(ARROW_START + lineEnd) / 2}>
          <cylinderGeometry args={[1.5 + growth, 1.5 + growth, lineEnd - ARROW_START, 12]} />
        </HandleMesh>
        <HandleMesh {...look} position={tip === "cone" ? end - TIP_LENGTH / 2 : end}>
          {tip === "cone" ? (
            <coneGeometry args={[6 + growth, TIP_LENGTH + 2 * growth, 24]} />
          ) : (
            <sphereGeometry args={[7 + growth, 24, 16]} />
          )}
        </HandleMesh>
      </group>
    );
  });
}

function RingHandle({ color, opacity }: { color: string; opacity: number }) {
  const border = useToken("--panel");
  return LAYERS.map(({ name, growth }) => (
    <HandleMesh
      key={name}
      layer={name}
      color={name === "border" ? border : color}
      opacity={opacity}
    >
      <torusGeometry args={[RING_RADIUS, 1.5 + growth, 8, 96]} />
    </HandleMesh>
  ));
}

/** Shows the handles of the selected part. Goes with the parts, after what moves the camera. */
export function PartHandles({
  mode,
  part,
  parts,
  onStart,
  onDrag,
  onEnd,
}: {
  mode: HandleMode;
  part: ScenePart;
  parts: ScenePart[];
  onStart: () => void;
  onDrag: (partId: string, axis: number | null, result: DragResult, pointer: Vector2) => void;
  onEnd: (isCancelled: boolean) => void;
}) {
  const getState = useThree((state) => state.get);
  const colors = [useToken("--axis-x"), useToken("--axis-y"), useToken("--axis-z")];
  const scaleColor = useToken("--selection");
  const rootRef = useRef<Group>(null);
  const [hovered, setHovered] = useState<number | null | undefined>(undefined);
  const [dragged, setDragged] = useState<number | null | undefined>(undefined);
  const active = dragged === undefined ? hovered : dragged;

  const shown = useMemo<ShownHandles>(
    () => ({ part, frame: handleFrame(mode, part, parts) }),
    [mode, part, parts],
  );
  const latest = useRef({ shown, onStart, onDrag, onEnd });
  useLayoutEffect(() => {
    latest.current = { shown, onStart, onDrag, onEnd };
  });

  // Another part or mode starts over, so a drag never goes from one to the other.
  useEffect(() => {
    const getView = (): HandleView => {
      const { camera, size } = getState();
      return { camera: camera as PerspectiveCamera, width: size.width, height: size.height };
    };
    let draggedAxis: number | null = null;
    const control = createHandleControl({
      canvas: getState().gl.domElement,
      getView,
      getHandles: () => latest.current.shown,
      isSnapKey: ({ ctrlKey, metaKey }) => (isMac() ? metaKey : ctrlKey),
      onHover: setHovered,
      onStart: (axis) => {
        draggedAxis = axis;
        setDragged(axis);
        latest.current.onStart();
      },
      onDrag: (result, pointer) => latest.current.onDrag(part.id, draggedAxis, result, pointer),
      onEnd: (isCancelled) => {
        setDragged(undefined);
        latest.current.onEnd(isCancelled);
      },
    });
    return control.dispose;
  }, [getState, mode, part.id]);

  useFrame(({ camera, size }) => {
    const root = rootRef.current;
    if (!root) return;
    camera.updateMatrixWorld();
    const view = { camera: camera as PerspectiveCamera, width: size.width, height: size.height };
    const { center, axes } = shown.frame;
    const unit = metersPerPixel(view, center);
    root.visible = unit > 0;
    if (!root.visible) return;
    root.scale.setScalar(unit);
    if (mode === "scale") {
      root.children[0].quaternion.setFromUnitVectors(UP, scaleDirection(view));
      return;
    }
    if (mode !== "move") return;
    root.children.forEach((arrow, axis) => {
      arrow.visible = canMoveAlong(view, center, axes[axis]);
    });
  });

  const { center, axes } = shown.frame;
  const opacityOf = (axis: number | null) => (active === undefined || active === axis ? 1 : FADED);
  return (
    <group ref={rootRef} position={center}>
      {mode === "scale" ? (
        <group>
          <StraightHandle end={SCALE_LENGTH} tip="ball" color={scaleColor} opacity={1} />
        </group>
      ) : (
        axes.map((direction, axis) => (
          <group
            key={axis}
            quaternion={new Quaternion().setFromUnitVectors(
              mode === "move" ? UP : FORWARD,
              direction,
            )}
          >
            {mode === "move" ? (
              <StraightHandle
                end={ARROW_LENGTH}
                tip="cone"
                color={colors[axis]}
                opacity={opacityOf(axis)}
              />
            ) : (
              <RingHandle color={colors[axis]} opacity={opacityOf(axis)} />
            )}
          </group>
        ))
      )}
    </group>
  );
}
