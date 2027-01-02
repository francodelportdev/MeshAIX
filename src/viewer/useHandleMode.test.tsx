// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { I18nProvider } from "../i18n/I18nProvider";
import { HandleModeButtons } from "./HandleModeButtons";
import { useHandleMode } from "./useHandleMode";

function Modes({ canEdit = true }: { canEdit?: boolean }) {
  const [mode, setMode] = useHandleMode(canEdit);
  return (
    <>
      <input aria-label="field" />
      <HandleModeButtons mode={mode} onChange={setMode} />
    </>
  );
}

const pressed = () =>
  screen
    .getAllByRole("button")
    .filter((button) => button.getAttribute("aria-pressed") === "true")
    .map((button) => button.getAttribute("aria-keyshortcuts"));

afterEach(cleanup);

it("changes with the buttons and with W, E and R, but not while typing", () => {
  render(<Modes />, { wrapper: I18nProvider });
  expect(pressed()).toEqual(["W"]);
  fireEvent.keyDown(document.body, { key: "e" });
  expect(pressed()).toEqual(["E"]);
  fireEvent.keyDown(document.body, { key: "R" });
  expect(pressed()).toEqual(["R"]);
  fireEvent.keyDown(screen.getByLabelText("field"), { key: "w" });
  fireEvent.keyDown(document.body, { key: "w", ctrlKey: true });
  expect(pressed()).toEqual(["R"]);
  fireEvent.click(screen.getAllByRole("button")[0]);
  expect(pressed()).toEqual(["W"]);
});

it("keeps the mode while there are no handles", () => {
  const { rerender } = render(<Modes canEdit={false} />, { wrapper: I18nProvider });
  fireEvent.keyDown(document.body, { key: "e" });
  expect(pressed()).toEqual(["W"]);
  rerender(<Modes />);
  fireEvent.keyDown(document.body, { key: "e" });
  expect(pressed()).toEqual(["E"]);
});
