// @vitest-environment jsdom
import { expect, it } from "vitest";
import { hideBrowserMenu } from "./contextMenu";

it("hides the menu of the browser, except in the fields", () => {
  hideBrowserMenu();
  const shows = (tag: string) => {
    const element = document.body.appendChild(document.createElement(tag));
    return element.dispatchEvent(new Event("contextmenu", { bubbles: true, cancelable: true }));
  };
  expect(["div", "canvas", "button"].map(shows)).toEqual([false, false, false]);
  expect(shows("input")).toBe(true);
});
