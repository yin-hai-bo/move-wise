import type { Side } from "../types/game";

// 交互原型：局面经 --rules 验证，评分与解说为人工示例，不是引擎分析。
export const coachExample = {
  moves: ["h2e2", "h9g7"],
  labels: ["炮二平五", "马8进7"],
  history: [
    "rnbakabnr/9/1c5c1/p1p1p1p1p/9/9/P1P1P1P1P/1C5C1/9/RNBAKABNR w - - 0 1",
    "rnbakabnr/9/1c5c1/p1p1p1p1p/9/9/P1P1P1P1P/1C2C4/9/RNBAKABNR b - - 1 1",
    "rnbakab1r/9/1c4nc1/p1p1p1p1p/9/9/P1P1P1P1P/1C2C4/9/RNBAKABNR w - - 2 2",
  ],
  line: [
    { move: "b0c2", label: "马八进七", note: "出马护中，为左车出动腾出空间。", fen: "rnbakab1r/9/1c4nc1/p1p1p1p1p/9/9/P1P1P1P1P/1CN1C4/9/R1BAKABNR b - - 3 2" },
    { move: "b9c7", label: "马2进3", note: "黑方也出动另一匹马，继续发展子力。", fen: "r1bakab1r/9/1cn3nc1/p1p1p1p1p/9/9/P1P1P1P1P/1CN1C4/9/R1BAKABNR w - - 4 3" },
    { move: "a0b0", label: "车九平八", note: "车移至八路，准备沿直线投入战斗。", fen: "r1bakab1r/9/1cn3nc1/p1p1p1p1p/9/9/P1P1P1P1P/1CN1C4/9/1RBAKABNR b - - 5 3" },
  ],
};

export interface BoardPreview {
  fen: string;
  side: Side;
  lastMove?: string;
  arrow?: string;
  marks?: string[];
  label: string;
}
