<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { scoreHistory, scoreOutcome } from "../chess/scoreHistory";
import { scoreText } from "../chess/commentary";
import type { GameSnapshot, PositionAnalysis } from "../types/game";

const props = defineProps<{ snapshot: GameSnapshot | null; analyses: PositionAnalysis[]; revision: number }>();
const scroller = ref<HTMLDivElement>();
const history = computed(() => scoreHistory(props.snapshot, props.analyses));
const width = computed(() => Math.max(480, history.value.points.length * 16 + 24));
const x = (index: number) => 20 + index * 16;
const height = (value: number) => Math.abs(value) / history.value.limit * 32;

function label(analysis: PositionAnalysis | undefined) {
  if (!analysis) return "等待评分";
  return scoreOutcome(analysis) ?? (analysis.score ? scoreText(analysis.score) : "暂无评分");
}

watch(() => props.snapshot?.revision, async () => {
  await nextTick();
  if (scroller.value) scroller.value.scrollLeft = scroller.value.scrollWidth;
});
</script>

<template>
  <div class="history-chart" role="group" aria-label="历史优势变化：零轴上方红柱为己方占优，下方绿柱为对方占优">
    <div class="scale" aria-hidden="true"><span>+{{ history.limit.toFixed(2) }}</span><span>0.0</span><span>−{{ history.limit.toFixed(2) }}</span></div>
    <div ref="scroller" class="chart-scroll">
      <svg :viewBox="`0 0 ${width} 100`" :style="{ width: `${width}px` }" preserveAspectRatio="none" aria-label="每步后的局势评分">
        <line x1="0" y1="42" :x2="width" y2="42" class="zero-axis" />
        <g v-for="(point, index) in history.points" :key="point.revision" :class="{ current: point.revision === revision }">
          <title>第 {{ point.revision }} 步 · {{ point.revision % 2 ? '红方' : '黑方' }}落子后：{{ label(point.analysis) }}</title>
          <rect v-if="point.value !== null && point.value !== 0" :x="x(index) - 5" :y="point.value > 0 ? 42 - height(point.value) : 42" width="10" :height="height(point.value)" :class="point.value > 0 ? 'positive' : 'negative'" />
          <text v-else-if="point.outcome" :x="x(index)" :y="point.outcome === '失败' ? 65 : 25" class="outcome">{{ point.outcome }}</text>
          <line v-else :x1="x(index) - 3" :x2="x(index) + 3" y1="42" y2="42" :class="point.value === 0 ? 'neutral' : 'pending'" />
          <circle v-if="point.revision === revision" :cx="x(index)" cy="82" r="2" class="selection" />
          <text v-if="index === 0 || point.revision % 10 === 0 || index === history.points.length - 1" :x="x(index)" y="96" class="step-label">{{ point.revision }}</text>
        </g>
        <text v-if="!history.points.length" :x="width / 2" y="70" class="empty-label">走棋后显示历史优势变化</text>
      </svg>
    </div>
  </div>
  <div class="chart-caption"><span class="positive-key">红 · 己方占优</span><span>每柱一步 · 己方视角</span><span class="negative-key">绿 · 对方占优</span></div>
</template>

<style scoped>
.history-chart { display: flex; flex-shrink: 0; gap: 8px; height: 112px; margin-top: 8px; }
.scale { flex: 0 0 32px; position: relative; height: 100px; color: #82917b; font-size: 9px; font-variant-numeric: tabular-nums; }
.scale span { position: absolute; right: 0; }
.scale span:nth-child(1) { top: 3px; }
.scale span:nth-child(2) { top: 36px; }
.scale span:nth-child(3) { top: 68px; }
.chart-scroll { min-width: 0; flex: 1; overflow-x: auto; scrollbar-width: thin; scrollbar-color: #59694a55 transparent; }
svg { display: block; min-width: 100%; height: 100px; overflow: visible; }
.zero-axis { stroke: #82957566; stroke-width: 1; }
.positive { fill: #ca7068; }
.negative { fill: #70a882; }
.current rect { stroke: #eee4c9; stroke-width: 1; }
.neutral { stroke: #d4c49d; stroke-width: 2; }
.pending { stroke: #687562; stroke-dasharray: 2 2; }
.outcome, .step-label, .empty-label { fill: #98a58e; text-anchor: middle; font: 10px "Segoe UI", "Microsoft YaHei", sans-serif; }
.outcome { fill: #d9c292; }
.selection { fill: #d9c292; }
.chart-caption { display: flex; flex-shrink: 0; justify-content: space-between; gap: 5px; margin-top: 2px; color: #82917b; font-size: 10px; line-height: 14px; }
.positive-key { color: #ca7068; }
.negative-key { color: #70a882; }
</style>
