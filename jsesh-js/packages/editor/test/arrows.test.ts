/*
 * Copyright (c) 2026 Serge Rosmorduc/Conservatoire National des Arts et Métiers, Paris, France
 * SPDX-License-Identifier: CECILL-C
 */

import { describe, expect, it } from "vitest";
import { LogicalArrowKeyPolicy, VisualArrowKeyPolicy, type ArrowContext } from "../src/arrows.js";
import { EditorSession } from "../src/session.js";

function session(mdc: string): EditorSession {
  const s = new EditorSession();
  s.setMdc(mdc);
  s.moveCaret(1);
  return s;
}

function key(s: EditorSession, k: string, modifiers: Record<string, boolean> = {}): void {
  expect(s.handleKey({ key: k, ...modifiers })).toBe(true);
}

describe("arrow policies", () => {
  const context = (isRightToLeft = false, isVertical = false): ArrowContext => ({ isRightToLeft, isVertical });

  it("resolves the four logical modes to commands", () => {
    const cases: [LogicalArrowKeyPolicy, string, string, string, string][] = [
      [new LogicalArrowKeyPolicy("ltr", "horizontal"), "next", "previous", "nextLine", "previousLine"],
      [new LogicalArrowKeyPolicy("rtl", "horizontal"), "previous", "next", "nextLine", "previousLine"],
      [new LogicalArrowKeyPolicy("ltr", "vertical"), "nextLine", "previousLine", "next", "previous"],
      [new LogicalArrowKeyPolicy("rtl", "vertical"), "previousLine", "nextLine", "next", "previous"],
    ];
    for (const [policy, right, left, down, up] of cases) {
      const ctx = context();
      expect(policy.resolve("ArrowRight", ctx)).toBe(right);
      expect(policy.resolve("ArrowLeft", ctx)).toBe(left);
      expect(policy.resolve("ArrowDown", ctx)).toBe(down);
      expect(policy.resolve("ArrowUp", ctx)).toBe(up);
    }
    expect(new LogicalArrowKeyPolicy().resolve("Home", context())).toBeUndefined();
  });

  it("resolves visual arrows from the context", () => {
    const policy = new VisualArrowKeyPolicy();
    const ltr = context();
    const rtl = context(true);
    const ltrColumns = context(false, true);
    const rtlColumns = context(true, true);
    expect(["ArrowRight", "ArrowLeft", "ArrowDown", "ArrowUp"].map((k) => policy.resolve(k, ltr))).toEqual([
      "next",
      "previous",
      "nextLine",
      "previousLine",
    ]);
    expect(["ArrowRight", "ArrowLeft", "ArrowDown", "ArrowUp"].map((k) => policy.resolve(k, rtl))).toEqual([
      "previous",
      "next",
      "nextLine",
      "previousLine",
    ]);
    expect(["ArrowRight", "ArrowLeft", "ArrowDown", "ArrowUp"].map((k) => policy.resolve(k, ltrColumns))).toEqual([
      "nextLine",
      "previousLine",
      "next",
      "previous",
    ]);
    expect(["ArrowRight", "ArrowLeft", "ArrowDown", "ArrowUp"].map((k) => policy.resolve(k, rtlColumns))).toEqual([
      "previousLine",
      "nextLine",
      "next",
      "previous",
    ]);
  });

  it("decides word-move direction from direction only", () => {
    const ltr = context();
    const rtl = context(true);
    expect(new LogicalArrowKeyPolicy("ltr", "vertical").isWordMoveForward(false, ltr)).toBe(true);
    expect(new LogicalArrowKeyPolicy("ltr", "vertical").isWordMoveForward(true, ltr)).toBe(false);
    expect(new LogicalArrowKeyPolicy("rtl", "vertical").isWordMoveForward(true, rtl)).toBe(true);
    expect(new LogicalArrowKeyPolicy("rtl", "vertical").isWordMoveForward(false, rtl)).toBe(false);
    const visual = new VisualArrowKeyPolicy();
    expect(visual.isWordMoveForward(true, ltr)).toBe(false);
    expect(visual.isWordMoveForward(false, ltr)).toBe(true);
    expect(visual.isWordMoveForward(true, rtl)).toBe(true);
    expect(visual.isWordMoveForward(false, rtl)).toBe(false);
  });
});

describe("logical arrows (default)", () => {
  it("moves the cursor logically, whatever the direction of the text", () => {
    for (const options of [{}, { textDirection: "RIGHT_TO_LEFT" }, { textOrientation: "VERTICAL" }] as const) {
      const s = session("n-p-d");
      s.setOptions(options);
      s.moveCaret(1);
      s.handleKey({ key: "ArrowRight" });
      expect(s.state.caret).toBe(2);
      s.handleKey({ key: "ArrowLeft" });
      expect(s.state.caret).toBe(1);
    }
  });

  it("swaps the horizontal arrows if the right arrow is backward", () => {
    const s = session("n-p-d");
    s.arrowPolicy = new LogicalArrowKeyPolicy("rtl");
    s.handleKey({ key: "ArrowRight" });
    expect(s.state.caret).toBe(0);
    s.handleKey({ key: "ArrowLeft" });
    expect(s.state.caret).toBe(1);
  });

  it("uses Up and Down inside a column in column mode", () => {
    const s = session("n-p-d");
    s.arrowPolicy = new LogicalArrowKeyPolicy("ltr", "vertical");
    s.handleKey({ key: "ArrowDown" });
    expect(s.state.caret).toBe(2);
    s.handleKey({ key: "ArrowUp" });
    expect(s.state.caret).toBe(1);
    s.handleKey({ key: "ArrowRight" });
    expect(s.state.caret).toBe(3);
    s.handleKey({ key: "ArrowLeft" });
    expect(s.state.caret).toBe(0);
  });

  it("changes line with Up and Down in every policy", () => {
    const s = new EditorSession();
    s.setMdc("A1-A2-!B1-B2-!C1");
    for (const policy of [
      new LogicalArrowKeyPolicy("ltr", "horizontal"),
      new LogicalArrowKeyPolicy("rtl", "horizontal"),
      new VisualArrowKeyPolicy(),
    ]) {
      s.arrowPolicy = policy;
      s.moveCaret(1);
      s.handleKey({ key: "ArrowDown" });
      expect(s.state.caret).toBe(3);
      s.handleKey({ key: "ArrowDown" });
      expect(s.state.caret).toBe(6);
      s.handleKey({ key: "ArrowDown" });
      expect(s.state.caret).toBe(7);
      s.handleKey({ key: "ArrowUp" });
      expect(s.state.caret).toBe(3);
      s.handleKey({ key: "ArrowUp" });
      expect(s.state.caret).toBe(0);
      s.handleKey({ key: "ArrowUp" });
      expect(s.state.caret).toBe(0);
    }
  });

  it("keeps Home and End on the current line", () => {
    const s = new EditorSession();
    s.setMdc("A1-B1-!C1-D1-!E1");
    s.moveCaret(4); // between C1 and D1 on line 2
    s.handleKey({ key: "Home" });
    expect(s.state.caret).toBe(3);
    s.handleKey({ key: "End" });
    expect(s.state.caret).toBe(5);
    s.handleKey({ key: "Home" });
    expect(s.state.caret).toBe(3);
  });

  it("extends the selection to the next line with Shift+Down", () => {
    const s = new EditorSession();
    s.setMdc("A1-A2-!B1");
    s.moveCaret(1);
    key(s, "ArrowDown", { shiftKey: true });
    expect(s.state).toMatchObject({ caret: 3, selection: 2, selectionStart: 1, selectionEnd: 3 });
    key(s, "ArrowUp", { shiftKey: true });
    expect(s.state).toMatchObject({ caret: 0, selection: 1, selectionStart: 0, selectionEnd: 1 });
  });

  it("moves by word with Ctrl/Alt+Left and Right", () => {
    // "ab cd  ef" | A1 | "gh"
    const s = new EditorSession();
    s.setMdc("+lab cd  ef+s-A1-+lgh+s");
    s.moveCaret(0);
    for (const expected of [2, 5, 9, 10, 12, 12]) {
      s.handleKey({ key: "ArrowRight", altKey: true });
      expect(s.state.caret).toBe(expected);
    }
    for (const expected of [10, 9, 7, 3, 0, 0]) {
      s.handleKey({ key: "ArrowLeft", altKey: true });
      expect(s.state.caret).toBe(expected);
    }
  });

  it("extends the selection by word", () => {
    const s = new EditorSession();
    s.setMdc("+lab cd  ef+s-A1-+lgh+s");
    s.moveCaret(3);
    key(s, "ArrowRight", { altKey: true, shiftKey: true });
    expect(s.state).toMatchObject({ caret: 5, selection: 2, selectionStart: 3, selectionEnd: 5 });
    key(s, "ArrowRight", { altKey: true, shiftKey: true });
    expect(s.state).toMatchObject({ caret: 9, selection: 6, selectionStart: 3, selectionEnd: 9 });
    key(s, "ArrowLeft", { altKey: true, shiftKey: true });
    expect(s.state).toMatchObject({ caret: 7, selection: 4, selectionStart: 3, selectionEnd: 7 });
  });
});

describe("visual arrows", () => {
  it("reverses the arrows in right-to-left text", () => {
    const s = new EditorSession();
    s.arrowPolicy = new VisualArrowKeyPolicy();
    s.setOptions({ textDirection: "RIGHT_TO_LEFT" });
    s.setMdc("a-b-c");
    s.handleKey({ key: "Home" });
    s.handleKey({ key: "ArrowLeft" });
    expect(s.state.caret).toBe(1);
  });

  it("uses Down and Up as well in vertical text", () => {
    const s = session("a-b-c");
    s.arrowPolicy = new VisualArrowKeyPolicy();
    s.setOptions({ textOrientation: "VERTICAL" });
    s.moveCaret(1);
    s.handleKey({ key: "ArrowDown" });
    expect(s.state.caret).toBe(2);
    s.handleKey({ key: "ArrowRight" });
    expect(s.state.caret).toBe(3);
  });

  it("moves words according to the direction at the caret", () => {
    const s = new EditorSession();
    s.arrowPolicy = new VisualArrowKeyPolicy();
    s.setMdc("+lab cd+s");
    s.setOptions({ textDirection: "RIGHT_TO_LEFT" });
    s.moveCaret(0);
    // In right-to-left text, Left goes forward.
    s.handleKey({ key: "ArrowLeft", altKey: true });
    expect(s.state.caret).toBe(2);
  });
});
