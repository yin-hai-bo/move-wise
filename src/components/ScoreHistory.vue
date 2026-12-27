<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { reviewTarget, scoreHistory, scoreLabel, scoreOutcome } from "../chess/scoreHistory";
import type { ReviewMarks } from "../chess/gameReview";
import type { GameSnapshot, PositionAnalysis } from "../types/game";

const props = defineProps<{ marks: ReviewMarks; snapshot: GameSnapshot | null; analyses: PositionAnalysis[]; revision: number; moves: string[]; busy: boolean; showChart: boolean }>();
const emit = defineEmits<{ review: [revision: number]; leave: [] }>();
const scroller = ref<HTMLDivElement>();
const history = computed(() => scoreHistory(props.snapshot, props.analyses));
const width = computed(() => Math.max(480, history.value.points.length * 16 + 24));
const x = (index: number) => 20 + index * 16;
const barHeight = computed(() => Object.keys(props.marks).length ? 28 : 32);
const height = (value: number) => Math.abs(value) / history.value.limit * barHeight.value;

const labels = computed(() => history.value.points.map((point, index) =>
  scoreLabel(point.revision, props.moves[index], point.analysis, props.marks[point.revision])));

function column(revision: number) {
  return scroller.value?.querySelector<SVGGElement>(`[data-ply="${revision}"]`);
}

function navigate(event: KeyboardEvent, revision: number) {
  if (props.busy || event.altKey || event.ctrlKey || event.metaKey) return;
  const target = reviewTarget(event.key, revision, history.value.points.length);
  if (!target) return;
  event.preventDefault();
  column(target)?.focus();
  emit("review", target);
}

watch([scroller, () => props.revision], () => {
  column(props.revision || 1)?.scrollIntoView({ block: "nearest", inline: "nearest" });
}, { flush: "post" });
</script>

<template>
  <div v-if="showChart" class="history-chart" role="group" aria-label="历史优势变化：零轴上方红柱为己方占优，下方绿柱为对方占优">
    <div class="scale" aria-hidden="true"><span>+{{ history.limit.toFixed(2) }}</span><span>0.0</span><span>−{{ history.limit.toFixed(2) }}</span></div>
    <div ref="scroller" class="chart-scroll">
      <svg :viewBox="`0 0 ${width} 100`" :style="{ width: `${width}px` }" preserveAspectRatio="none" aria-label="每步后的局势评分">
        <line x1="0" y1="42" :x2="width" y2="42" class="zero-axis" />
        <g v-for="(point, index) in history.points" :key="point.revision" class="column"
          :data-ply="point.revision" role="button" :aria-label="labels[index]" :aria-disabled="busy"
          :aria-current="point.revision === revision || undefined" :tabindex="!busy && point.revision === (revision || 1) ? 0 : -1"
          @click="!busy && emit('review', point.revision)" @keydown="navigate($event, point.revision)">
          <title>{{ labels[index] }}</title>
          <rect class="hit" :x="x(index) - 8" width="16" height="100" />
          <rect v-if="point.value !== null && point.value !== 0" :x="x(index) - 5" :y="point.value > 0 ? 42 - height(point.value) : 42" width="10" :height="height(point.value)" :class="point.value > 0 ? 'positive' : 'negative'" />
          <text v-else-if="point.outcome" :x="x(index)" :y="point.outcomeBelow ? 65 : 25" class="outcome">{{ point.outcome }}</text>
          <line v-else-if="!scoreOutcome(point.analysis)" :x1="x(index) - 3" :x2="x(index) + 3" y1="42" y2="42" :class="point.value === 0 ? 'neutral' : 'pending'" />
          <text v-if="marks[point.revision]" :x="x(index)" y="10" class="rating">{{ marks[point.revision].symbol }}</text>
          <circle v-if="point.revision === revision" :cx="x(index)" cy="82" r="2" class="selection" />
          <text v-if="index === 0 || point.revision % 10 === 0 || index === history.points.length - 1" :x="x(index)" y="96" class="step-label">{{ point.revision }}</text>
        </g>
      </svg>
    </div>
  </div>
  <div class="chart-caption">
    <span v-if="showChart" class="positive-key">红 · 己方占优</span>
    <button class="return-home" @click="emit('leave')">
      <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><rect x="2" y="2" width="8" height="8" rx="1" fill="currentColor" /></svg>
      退出对弈
    </button>
    <span v-if="showChart" class="negative-key">绿 · 对方占优</span>
  </div>
</template>

<style scoped>
.history-chart { display: flex; flex-shrink: 0; gap: 8px; height: 112px; margin-top: 8px; }
.scale { flex: 0 0 32px; position: relative; height: 100px; color: #82917b; font-size: 9px; font-variant-numeric: tabular-nums; }
.scale span { position: absolute; right: 0; }
.scale span:nth-child(1) { top: 3px; }
.scale span:nth-child(2) { top: 36px; }
.scale span:nth-child(3) { top: 68px; }
.chart-scroll { min-width: 0; flex: 1; overflow-x: auto; scrollbar-width: thin; scrollbar-color: #59694a55 transparent; }
.chart-scroll > svg { display: block; min-width: 100%; height: 100px; overflow: visible; }
.zero-axis { stroke: #82957566; stroke-width: 1; }
.positive { fill: #ca7068; }
.negative { fill: #70a882; }
.column { outline: none; }
.column:not([aria-disabled="true"]) { cursor: pointer; }
.column > :not(.hit) { pointer-events: none; }
.hit { fill: transparent; }
.column[aria-current="true"] .hit { fill: #d9c29218; }
.column[aria-current="true"] rect:not(.hit) { stroke: #eee4c9; }
.column[aria-disabled="false"]:hover .hit, .column:focus-visible .hit { fill: #d9c29233; }
.column:focus-visible .hit { stroke: #d9c292; }
.neutral { stroke: #d4c49d; stroke-width: 2; }
.pending { stroke: #687562; stroke-dasharray: 2 2; }
.outcome, .step-label { fill: #98a58e; text-anchor: middle; font: 10px "Segoe UI", "Microsoft YaHei", sans-serif; }
.outcome { fill: #d9c292; }
.rating { fill: #f0bb82; text-anchor: middle; font: bold 11px "Segoe UI", sans-serif; }
.selection { fill: #d9c292; }
.chart-caption { display: grid; grid-template-columns: 1fr auto 1fr; align-items: center; flex-shrink: 0; gap: 5px; margin-top: 2px; color: #82917b; font-size: 10px; line-height: 14px; }
.return-home { grid-column: 2; display: inline-flex; align-items: center; gap: 5px; padding: 3px 9px; border: 1px solid #b8a17133; border-radius: 3px; background: transparent; color: #a3ab98; font-size: 12px; line-height: 14px; }
.return-home:hover { background: #d7bd8914; border-color: #b8a17166; color: #c5ccb9; }
.positive-key { color: #ca7068; }
.negative-key { justify-self: end; color: #70a882; }
</style>
