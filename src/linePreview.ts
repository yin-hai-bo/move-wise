export interface LinePreview {
  step: number;
  moves: string[];
}

export const linePreviewWindow = "line-preview";
export const linePreviewEvents = {
  update: "line-preview-update",
  ready: "line-preview-ready",
  advance: "line-preview-advance",
  close: "line-preview-close",
};
