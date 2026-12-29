// Ballpoint doodle, cut out of the notebook. The lines "boil": they are redrawn every few frames.
{
  const BLUE = "#2743b8";
  const RED = "#d62f35";
  const eye = (x, y, side) => `
    <g class="eye ${side}" style="transform-origin: ${x}px 112px">
      <path d="M${x - 1} 124v-11q4-10 0-20M${x + 3} 124v-11q3-9 0-20" />
      <g class="eyeball">
        <circle cx="${x}" cy="${y}" r="13" fill="#fff" />
        <path d="M${x - 11} ${y + 7}q9 9 20 1" stroke-width="1.2" />
        <g class="not-worried"><g class="pupil ${side}"><circle cx="${x + 4}" cy="${y + 1}" r="4.5" fill="${BLUE}" /></g></g>
        <path class="when-worried" d="M${x - 5} ${y}a5 5 0 1 0 5-5a8 8 0 1 0 6 3" stroke-width="1.6" />
        <g class="prop in-dizzy" transform="translate(${x} ${y})">
          <path class="swirl" d="M0 0a2 2 0 0 1 4 0a4 4 0 0 1-8 0a6 6 0 0 1 12 0a8 8 0 0 1-15 5" stroke-width="1.8" />
        </g>
        <g class="eyelids ${side}">
          <circle cx="${x}" cy="${y}" r="13" fill="#fff" />
          <path d="M${x - 10} ${y - 3}l8-8M${x - 11} ${y + 4}l16-15M${x - 7} ${y + 8}l17-16M${x} ${y + 10}l11-10" stroke-width="1.3" />
        </g>
      </g>
    </g>`;
  const slot = (y, extra = "") => `
    <g class="${extra}">
      <path d="M25 ${y}l62-2 1 19-62 2z" />
      <path d="M58 ${y + 14}l8-11M65 ${y + 14}l8-11M72 ${y + 14}l8-11" stroke-width="1.3" />
      <circle class="doodle-led led" cx="36" cy="${y + 9}" r="3.6" />
      <circle class="doodle-led led" cx="47" cy="${y + 8}" r="3.6" />
    </g>`;
  const bubble = (id) => `
    <g class="prop in-bubbles bubble ${id}">
      <path d="M1-10q10 0 9 11q-2 9-11 9q-10-1-9-11q1-9 11-9" />
      <path d="M-5-2q1-4 5-4" stroke-width="1.6" />
    </g>`;
  const note = (id) => `
    <g class="prop in-dance note ${id}"><g class="unflip">
      <path d="M-3 6V-8l10-2V4M-3-4l10-2" />
      <path d="M-3 6q-1 4-5 3q-3-3 0-5q4-1 5 2zM7 4q-1 4-5 3q-3-3 0-5q4-1 5 2z" fill="${BLUE}" />
    </g></g>`;
  const zed = (id) => `<g class="prop in-nap zed ${id}"><path class="unflip" d="M-6-6q6 1 12-1L-6 7q6-2 13-1" /></g>`;

  styles.push({
    id: "doodle",
    name: "Notebook doodle",
    html: `<svg viewBox="0 0 200 170" fill="none" stroke="${BLUE}" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round">
      <style>
        .doodle-led { --on: #4cae5c; --off: #fff; fill: var(--on); stroke: var(--on); }
        .doodle-led.lit { --on: #f2b90c; }
        [data-mood="worried"] .doodle-led { fill: ${RED}; stroke: ${RED}; }
        [data-mood="hiding"] .doodle-led { fill: #fff; stroke: ${BLUE}; }
        .doodle-arm { transform-origin: 160px 128px; transform: rotate(38deg); }
        [data-mood="news"] .doodle-arm, [data-mood="bird"] .doodle-arm { transform: none; }
      </style>
      <filter id="doodle-ink" x="-10%" y="-10%" width="120%" height="120%">
        <feTurbulence type="fractalNoise" baseFrequency="0.035" numOctaves="2">
          <animate attributeName="seed" values="1;5;9" dur="0.6s" calcMode="discrete" repeatCount="indefinite" />
        </feTurbulence>
        <feDisplacementMap in="SourceGraphic" scale="5" xChannelSelector="R" yChannelSelector="G" result="ink" />
        <feMorphology in="ink" operator="dilate" radius="4" />
        <feColorMatrix values="0 0 0 0 1  0 0 0 0 1  0 0 0 0 0.98  0 0 0 9 0" result="paper" />
        <feOffset in="paper" dx="1" dy="2" />
        <feColorMatrix values="0 0 0 0 0  0 0 0 0 0  0 0 0 0 0.1  0 0 0 0.4 0" result="shadow" />
        <feMerge><feMergeNode in="shadow" /><feMergeNode in="paper" /><feMergeNode in="ink" /></feMerge>
      </filter>
      <g filter="url(#doodle-ink)">
        <g class="legs" fill="#fff">
          <path class="leg" d="M58 140q-14 4-16 22q8-1 9-9q3-6 14-10" />
          <path class="leg" d="M82 140q-10 6-9 22q8-2 7-10q2-6 9-10" />
          <path class="leg" d="M116 142q4 5 2 20q9 0 9-8q0-6-4-12" />
          <path class="leg" d="M140 142q8 4 9 20q8-1 7-10q-2-7-9-11" />
        </g>
        <g class="home">
          <g class="rack">
            <path d="M17 41q48-5 97-2q4 50 1 107q-48 4-97 1q-4-54-1-106z" fill="#fff" />
            <path d="M20 33q3-7 10-9l78-1q6 5 6 16M17 41l12-17" fill="#fff" />
            <g class="hat" stroke="${RED}" fill="#fff">
              <path d="M42 28Q46 6 66 1Q88 0 101 17L88 16Q91 22 90 28Z" />
              <path d="M50 25l8-17M57 26l10-21M64 26l10-21M71 26l8-17M79 26l5-11" stroke-width="1.5" />
              <path d="M96 20q1-8 8-7q8 2 6 9q-3 7-10 4q-5-2-4-6z" />
              <path d="M36 29q2-5 9-3q7-4 13-1q8-3 14 0q8-3 13 1q9-1 9 5q0 6-8 5q-7 4-13 1q-8 3-14 0q-8 3-13 0q-10 1-10-8z" />
            </g>
            ${slot(54)}${slot(82, "loose")}${slot(110)}
            <path d="M94 56q12-4 20 2v80q-10 5-20 1z" fill="#fff" />
            <path d="M96 70l16-13M96 82l17-16M96 94l17-16M96 106l17-16M96 118l17-16M96 130l17-16M98 139l15-14M106 140l7-6M96 76l16-13M96 88l17-16M96 100l17-16M96 112l17-16M96 124l17-16" stroke-width="1.5" />
            <g class="when-hiding" fill="#fff">
              <circle cx="98" cy="110" r="6.5" /><circle cx="111" cy="109" r="6.5" />
              <path d="M99 111v.2M112 110v.2" stroke-width="5" />
            </g>
          </g>
          <clipPath id="doodle-door"><path d="M94 -40h160v210H94z" /></clipPath>
          <g class="doorway" clip-path="url(#doodle-door)">
            <g class="body"><g class="breathe">
              ${eye(125, 84, "back")}${eye(152, 81, "front")}
              <path d="M98 128q2-20 32-21q38 0 38 20q-2 22-36 23q-34-1-34-22z" fill="#fff" />
              <path d="M108 143l10-14M115 146l12-18M123 148l12-17M132 148l11-15M141 147l9-12M150 144l8-10" stroke-width="1.2" />
              <path class="not-worried smile" d="M132 121q8 8 15-1" />
              <path class="when-worried" d="M130 125l4-4 4 4 4-4 4 4 4-4" />
              <path class="prop in-dizzy" d="M130 123q2-4 5 0t5 0t5 0t5 0" />
              <path class="prop in-stretch in-bubbles in-snack mouth-o" d="M139 118q6 0 5 6q-1 5-6 5q-5-1-5-6q1-5 6-5z" fill="${BLUE}" />
              <g class="when-bird"><g class="scan" fill="#fff">
                <path d="M114 70q14-2 28 0l8-7q18-3 35-1q4 12 1 25q-18 2-36 0l-8-5q-14 1-28 0z" />
                <path d="M110 84q16-2 32 0l8-8q20-3 39-1q4 14 1 28q-20 3-39 0l-9-6q-16 1-32 0q-2-7 0-13z" />
                <path d="M116 84v13M151 77q3 12 0 25M157 77q3 12 0 25" />
                <path d="M190 75q-7 14 0 28q7-13 0-28z" />
                <path d="M163 98l10-18M169 99l10-18M176 99l7-13M122 96l6-11M129 96l6-11" stroke-width="1.3" />
              </g></g>
              <g class="arm doodle-arm">
                <path d="M160 130q14 0 13-20l8 0q4 26-20 30z" fill="#fff" />
                <g class="prop in-snack"><g class="cookie" fill="#fff">
                  <path d="M175 70q10 1 9 11q-2 9-11 8q-9-2-8-11q2-8 10-8z" />
                  <path d="M170 77v.1M177 76v.1M175 83v.1" stroke-width="3" />
                </g></g>
                <g class="prop in-coffee mug-in"><g class="mug" fill="#fff">
                  <path d="M184 63q10 0 9 7q-1 6-9 5" />
                  <path d="M163 57l22 1-1 19q-1 4-5 4h-11q-4 0-4-5z" />
                  <path d="M174 74q-7-5-4-8q3-1 4 2q2-4 5-1q1 3-5 7z" stroke="${RED}" stroke-width="1.6" />
                  <g class="steam-in"><path class="steam" d="M169 51q-3-4 0-8t0-8M179 51q-3-4 0-8t0-8" stroke-width="1.8" /></g>
                </g></g>
                <path d="M167 110q2-10 5-15q7 8 8 16z" fill="#fff" stroke="none" />
                <path class="finger back" d="M172 112q-17-8-9-34q4 4 8 15" fill="#fff" />
                <g class="finger front">
                  <path d="M171 93q4-10 13-17q13 27-6 37l-6-1" fill="#fff" />
                  <path d="M181 88q4 12-3 19M185 90q2 10-2 14" stroke-width="1.3" />
                </g>
                <path class="prop in-snap click" d="M174 68v-9M163 70l-6-7M186 69l6-7" stroke="${RED}" />
                <g class="when-news">
                  <path d="M152 50l42-4 3 28-43 3z" fill="#fff" />
                  <path d="M153 51l22 14 19-19" />
                  <path d="M187 32l-2 10M197 34l-6 9M178 33l2 9" stroke="${RED}" />
                </g>
              </g>
              <path class="prop in-snack crumbs" d="M134 128v.1M142 131v.1M149 127v.1" stroke-width="3.5" />
            </g></g>
          </g>
          <path class="prop in-repair knock" d="M42 90l-6-6M36 100h-8M54 86v-8" stroke="${RED}" />
        </g>
        <g class="prop in-snack found" fill="#fff">
          <path d="M201 148q10 1 9 11q-2 9-11 8q-9-2-8-11q2-8 10-8z" />
          <path d="M196 155v.1M203 154v.1M201 161v.1" stroke-width="3" />
        </g>
        <path class="prop in-wipe sparkle" d="M0-11Q1-1 11 0Q1 1 0 11Q-1 1-11 0Q-1-1 0-11z" stroke="${RED}" stroke-width="2" />
        ${bubble("a")}${bubble("b")}${bubble("c")}
        <path class="prop in-bubbles pop" d="M184 44v-7M200 52l6-5M168 52l-6-5M203 66h7M165 66h-7" />
        ${note("a")}${note("b")}
        ${zed("a")}${zed("b")}${zed("c")}
        <path class="prop in-snowflake flake" d="M0-11V11M-9-5L9 5M-9 5L9-5M-3-9l3 3 3-3M-3 9l3-3 3 3" />
        <path class="prop in-snowflake drop" d="M179 76q-6 9 0 11t0-11" />
        <g class="when-worried" stroke="${RED}" stroke-width="5">
          <path d="M178 24l2 27M181 62v.5M193 27l-3 24M189 62v.5" />
          <path d="M100 72l-7-6M103 64l-3-8" stroke-width="2.4" />
        </g>
      </g>
    </svg>`,
  });
}
