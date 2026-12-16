/*
 * Copyright (c) 2026 Serge Rosmorduc/Conservatoire National des Arts et Métiers, Paris, France
 * SPDX-License-Identifier: CECILL-C
 */

/// How the arrow keys move the cursor (like the Java `jsesh.ui.editor.arrows.ArrowKeyPolicy`).
///
/// All the logic of a way to handle the arrows lives in its policy, so that `EditorSession` doesn't change when the
/// choice changes.

/// What an arrow key does, in logical terms (like the Java `ArrowKeyMode.Command`).
export type ArrowCommand = "next" | "previous" | "nextLine" | "previousLine";

/// What a policy needs to know about the text being edited.
export interface ArrowContext {
  readonly isRightToLeft: boolean;
  readonly isVertical: boolean;
}

export interface ArrowKeyPolicy {
  /// What an arrow key (`"ArrowRight"`...) does in this context, or `undefined` if it does nothing.
  resolve(key: string, context: ArrowContext): ArrowCommand | undefined;
  /// Whether a word move bound to Left (`leftKey` true) or Right goes forward in the text.
  isWordMoveForward(leftKey: boolean, context: ArrowContext): boolean;
}

/// Arrows follow the screen: the right arrow moves to the right, that is backward in right-to-left text (the
/// behaviour of JSesh up to 9.0). In vertical text, Down and Up also move forward and backward, and Left/Right change
/// column.
export class VisualArrowKeyPolicy implements ArrowKeyPolicy {
  resolve(key: string, context: ArrowContext): ArrowCommand | undefined {
    const ltr = !context.isRightToLeft;
    if (context.isVertical) {
      switch (key) {
        case "ArrowRight":
          return ltr ? "nextLine" : "previousLine";
        case "ArrowLeft":
          return ltr ? "previousLine" : "nextLine";
        case "ArrowDown":
          return "next";
        case "ArrowUp":
          return "previous";
      }
      return undefined;
    }
    switch (key) {
      case "ArrowRight":
        return ltr ? "next" : "previous";
      case "ArrowLeft":
        return ltr ? "previous" : "next";
      case "ArrowDown":
        return "nextLine";
      case "ArrowUp":
        return "previousLine";
    }
    return undefined;
  }

  isWordMoveForward(leftKey: boolean, context: ArrowContext): boolean {
    return leftKey === context.isRightToLeft;
  }
}

/// Logical arrows (like the Java `LogicalArrowKeyPolicy`): they never depend on the text. The direction ("ltr", the
/// default, or "rtl") tells which horizontal arrow goes forward; the orientation ("horizontal", the default, for lines,
/// or "vertical" for columns) tells whether Left/Right (lines) or Up/Down (columns) move in the text.
export class LogicalArrowKeyPolicy implements ArrowKeyPolicy {
  constructor(
    readonly direction: "ltr" | "rtl" = "ltr",
    readonly orientation: "horizontal" | "vertical" = "horizontal",
  ) {}

  resolve(key: string, context: ArrowContext): ArrowCommand | undefined {
    const ltr = this.direction === "ltr";
    if (this.orientation === "horizontal") {
      switch (key) {
        case "ArrowRight":
          return ltr ? "next" : "previous";
        case "ArrowLeft":
          return ltr ? "previous" : "next";
        case "ArrowDown":
          return "nextLine";
        case "ArrowUp":
          return "previousLine";
      }
      return undefined;
    }
    switch (key) {
      case "ArrowDown":
        return "next";
      case "ArrowUp":
        return "previous";
      case "ArrowRight":
        return ltr ? "nextLine" : "previousLine";
      case "ArrowLeft":
        return ltr ? "previousLine" : "nextLine";
    }
    return undefined;
  }

  isWordMoveForward(leftKey: boolean): boolean {
    return leftKey === (this.direction === "rtl");
  }
}
