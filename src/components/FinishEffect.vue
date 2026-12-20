<script setup lang="ts">
import { onMounted, onUnmounted, useId } from "vue";
import { playFinishSound } from "../audio/feedback";
import type { FinishReason } from "../chess/board";

const props = defineProps<{ reason: FinishReason }>();
const id = useId();
const emit = defineEmits<{ done: [] }>();
let stop: (() => void) | undefined;
onMounted(() => { stop = playFinishSound(props.reason); });
onUnmounted(() => stop?.());
</script>

<template>
  <g class="finish" role="img" :aria-label="reason === 'stalemate' ? '困毙' : '将军，绝杀'" pointer-events="none" @animationend.self="emit('done')">
    <defs>
      <linearGradient :id="id + 'mate-gold'" x2=".18" y2="1">
        <stop stop-color="#fffce1" /><stop offset=".33" stop-color="#ffe79c" />
        <stop offset=".54" stop-color="#ffcb59" /><stop offset=".76" stop-color="#d97b16" />
        <stop offset="1" stop-color="#ffdb76" />
      </linearGradient>
      <radialGradient :id="id + 'mate-ember'">
        <stop stop-color="#fa4b0b" /><stop offset=".46" stop-color="#821303" /><stop offset="1" stop-color="#190904" />
      </radialGradient>
      <radialGradient :id="id + 'mate-shade'">
        <stop stop-color="#261107" stop-opacity=".6" /><stop offset="1" stop-color="#1c1007" stop-opacity=".12" />
      </radialGradient>
    </defs>
    <rect x="3" y="3" width="534" height="594" rx="11" :fill="`url(#${id}mate-shade)`" />
    <g v-if="reason === 'stalemate'" class="trap">
      <g class="seal" :fill="`url(#${id}mate-ember)`">
        <path d="M66 223L105 225L91 215L442 205L424 214L474 213L467 285L478 256L468 384L419 382L444 392L68 386L75 346L61 368Z" />
        <path v-for="n in 4" :key="n" :transform="`translate(${n % 2 ? 0 : 540} ${n > 2 ? 600 : 0}) scale(${n % 2 ? 1 : -1} ${n > 2 ? -1 : 1})`"
          fill="#f2bd62" d="M81 300L76 226L218 223L86 235Z M93 270V241H136L99 247Z" />
      </g>
      <g class="verdict">
        <g class="letters" :fill="`url(#${id}mate-gold)`" transform="translate(128 229) skewX(-7) scale(1.46)">
          <!-- 困 -->
          <path fill-rule="evenodd" d="M4 6L16 10L83 3L97 11L91 87L83 99L76 90L18 95L13 99L6 88L8 26ZM19 18L18 85L79 80L83 13Z" />
          <path d="M39 21L55 23L53 35L70 31L78 38L56 43L79 67L69 66L53 53L50 79L43 81L41 55Q33 68 18 73L37 46L24 49L18 40L42 37Z" />
          <!-- 毙 -->
          <g transform="translate(107 -2)">
            <path d="M12 3L26 6L24 15L39 10L46 17L24 23L23 32L47 24L17 45L9 38L13 32Z M49 2L62 5L60 16L78 3L88 11L60 22Q56 34 81 26L87 14L94 31Q85 40 58 38Q46 38 49 23Z" />
            <path d="M2 50L84 39L96 47L37 54L32 60L45 57L51 64Q34 95 1 100L24 82L18 75L3 82L25 55L10 58Z M24 70L30 76L36 65Z" fill-rule="evenodd" />
            <path d="M51 55L64 56L62 68L83 52L94 61L62 75Q54 94 86 84L92 69L100 91Q90 100 61 98Q48 98 51 81Z" />
          </g>
        </g>
      </g>
    </g>
    <g v-else>
      <g class="stamp">
        <path fill="#200d06" d="M153 292Q147 217 215 192L191 208Q265 156 335 198L317 185Q404 224 384 312L389 293Q379 377 291 390L310 384Q220 406 176 340L187 364Q146 323 153 292Z" />
        <path fill="none" stroke="#2c1207" stroke-width="5" stroke-dasharray="209 11 47 16 128 7" d="M151 320C96 127 454 130 384 328C342 422 195 419 151 320Z" />
        <path fill="none" stroke="#da9f45" stroke-width="2" stroke-dasharray="70 12 146 35" d="M161 301C139 155 419 161 368 318C339 406 170 396 161 301Z" />
        <g class="letters" :fill="`url(#${id}mate-gold)`" transform="translate(154 248) skewX(-10) rotate(-8) scale(1.19)">
          <!-- 将 -->
          <path d="M17 3Q37 6 32 16L30 77L26 99Q17 88 19 71L20 55L9 69Q3 72 0 58L20 44L21 17ZM1 19Q16 20 17 36Q12 43 6 33Z" />
          <path d="M54 0Q69 5 64 11L81 6L91 13Q71 39 35 44L53 32L48 24L33 30Q49 15 54 0ZM55 20L61 26L73 15Z" fill-rule="evenodd" />
          <path d="M33 52L69 45L66 34Q80 34 80 42L92 40L99 48L79 51L80 84Q80 93 70 99L50 79L67 83L68 52L40 60ZM39 64Q56 62 57 76Q46 81 39 64Z" />
          <!-- 军 -->
          <g transform="translate(99 7) rotate(6 50 50)">
            <path d="M12 8L19 14L80 5Q90 4 99 17L76 31L80 15L21 23Q17 38 8 38Q3 34 12 8Z" />
            <path d="M42 19Q54 20 53 26L69 24L77 30L48 36L34 52L51 48L49 39Q65 38 63 46L76 44L82 51L62 55L62 62L89 59L99 67L62 70L59 92L54 100L49 92L50 72L11 79L2 70L50 63L51 57L23 64L17 55L34 38L22 40L16 33L39 29Z" />
          </g>
        </g>
      </g>
      <g class="cut">
        <g transform="rotate(29 270 300)">
          <path :fill="`url(#${id}mate-ember)`" d="M14 275L84 267L51 260L202 237L184 229Q320 225 454 259L436 262L505 281L456 280L518 305L469 298L491 314L443 310L495 337L434 324L449 338L359 345L402 353L264 354L292 362Q141 355 50 310L84 317Z" />
          <path fill="#210a04" d="M23 263Q153 212 311 226Q144 221 23 263M127 351L274 375L213 361L333 370Q220 352 127 351M400 242L506 275L480 261L520 273Z" />
          <path fill="#ffb138" d="M30 278L302 290L489 323L270 300Z" />
          <path fill="#fff9cc" d="M3 269L509 325L303 295Z" />
          <g fill="#230c05">
            <circle cx="477" cy="348" r="7"/><circle cx="511" cy="333" r="4"/><circle cx="492" cy="365" r="3"/>
            <circle cx="442" cy="356" r="3"/><circle cx="465" cy="242" r="4"/><circle cx="86" cy="327" r="5"/>
          </g>
        </g>
      </g>
      <g class="kill">
        <g class="letters" :fill="`url(#${id}mate-gold)`" transform="translate(135 157) skewX(-12) scale(1.62)">
          <!-- 绝 -->
          <path d="M20 1Q38 4 30 15L13 35L25 32L33 20L40 29L15 58L36 51L8 73Q1 72 2 61L18 41L5 47L0 38Q14 21 20 1ZM1 82Q17 79 38 65L12 93Q4 96 1 82Z" />
          <path fill-rule="evenodd" d="M55 0Q68 2 65 10L80 5L91 12L73 30L88 26L98 33L88 61L80 58L51 63Q48 83 56 84L83 80L91 62L99 84Q103 93 81 95L54 97Q37 96 39 78L41 35L33 38Q51 16 55 0ZM47 33L61 31L73 15L59 20ZM52 41L51 54L62 51L62 39ZM72 38L71 50L81 48L84 35Z" />
          <!-- 杀 -->
          <g transform="translate(102 55) rotate(5 50 50)">
            <path d="M63 0Q83 4 78 11L59 25Q83 32 86 45L51 31Q30 44 5 44L41 25L16 11L50 19Q62 8 63 0Z" />
            <path d="M39 38Q59 35 57 48L82 44L98 53L56 57L54 88L48 100L31 80L42 83L43 59L12 66L2 56L43 50ZM27 65L38 69Q23 87 0 91ZM62 62Q88 67 98 85L85 82Z" />
          </g>
        </g>
      </g>
    </g>
    <g class="sparks" :class="{ early: reason === 'stalemate' }" fill="#ffe48a">
      <path v-for="n in 19" :key="n" :transform="`rotate(${n * 137} 270 300) translate(${n % 4 * 17} 0)`" d="M390 301l54-5 9 3-9 2Z" />
    </g>
  </g>
</template>

<style scoped>
.finish { animation: finish 2.15s both; }
.letters { stroke: #411803; stroke-width: 4; stroke-linejoin: round; paint-order: stroke fill; filter: drop-shadow(0 1px 0 #ffe5a2) drop-shadow(1px 4px 1px #160602); }
.stamp, .kill, .cut, .sparks { transform-origin: 270px 300px; }
.stamp { animation: stamp 820ms both; }
.cut { animation: slash 260ms 730ms both; }
.kill { animation: impact 1.1s 770ms both; }
.sparks { animation: burst 470ms 900ms ease-out both; }
.seal, .verdict { transform-origin: 270px 300px; }
.seal { animation: close-in 420ms both; }
.verdict { animation: impact 1s 460ms both; }
.sparks.early { animation-delay: 580ms; }
@keyframes close-in {
  from { opacity: 0; transform: scale(1.35, 2); }
  57% { opacity: 1; transform: scale(.96, .85); }
  73% { transform: scale(1.01, 1.06); }
  to { transform: none; }
}
@keyframes finish {
  0%, 100% { opacity: 0; }
  6%, 83% { opacity: 1; }
}
@keyframes stamp {
  0% { transform: scale(1.9) rotate(-14deg); opacity: 0; }
  18% { transform: scale(.9); opacity: 1; }
  26% { transform: scale(1.06) rotate(2deg); }
  38%, 82% { transform: scale(1); opacity: 1; }
  100% { transform: scale(.72); opacity: 0; }
}
@keyframes slash {
  from { clip-path: inset(0 100% 0 0); }
  65%, to { clip-path: inset(0); }
}
@keyframes impact {
  0% { transform: translate(-38px,-25px) scale(1.55); opacity: 0; }
  12% { transform: scale(.91); opacity: 1; }
  15% { transform: translate(5px,6px) scale(1.06); }
  19% { transform: translate(-4px,-3px) scale(.99); }
  24% { transform: translate(2px,1px); }
  30% { transform: none; }
  100% { transform: scale(1.04); }
}
@keyframes burst {
  0% { opacity: 0; transform: scale(.38); }
  25% { opacity: 1; }
  100% { opacity: 0; transform: scale(1.25); }
}
@media (prefers-reduced-motion: reduce) {
  .stamp, .kill, .cut, .seal, .verdict { transform: none !important; clip-path: none !important; }
  .cut { animation: appear 180ms 750ms both; }
  .sparks { display: none; }
  @keyframes appear { from { opacity: 0; } }
}
</style>
