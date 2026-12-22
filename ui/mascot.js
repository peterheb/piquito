/* Piquito's animated About scene: a hand-drawn procedural garden in the
   line-art style of piquito.net's doodles (Flight.astro / EmptyBird).
   Pure 2D Canvas, zero external dependencies, with the entry point About
   calls, in the app (ui/app.js, loadMascot) and on piquito.net, which
   serves this same file (about.astro): drawMascot(stage, canvas, options)
   -> { show, hide }. options.onChirp is called for a chirp someone asked
   for, to give it a voice (the app's does; without one it is silent). The
   stage frames the garden; where the page lays the
   canvas out larger than its stage (piquito.net's About, across its whole
   head band), the meadow, its hill and its grass run on to the canvas's
   edges, while the sky, the bug and the bird keep to the stage's part.

   Uses Piquito's design tokens (tokens.json): night-navy ink, muted dashed
   trails, soft color-mix washes on surface, and warm beak orange. Adapts
   automatically to Light (daytime sun & bee) and Dark (crescent moon, stars
   & firefly) themes, any stage aspect ratio, and prefers-reduced-motion. */
"use strict";

function drawMascot(stage, canvas, options = {}) {
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;

  /* ---------------------------------------------------------------- helpers -- */

  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  const lerp = (a, b, t) => a + (b - a) * t;
  const smoothstep = (t) => {
    const c = clamp(t, 0, 1);
    return c * c * (3 - 2 * c);
  };
  const easeOutCubic = (t) => 1 - Math.pow(1 - clamp(t, 0, 1), 3);
  const easeInOutCubic = (t) => {
    const c = clamp(t, 0, 1);
    return c < 0.5 ? 4 * c * c * c : 1 - Math.pow(-2 * c + 2, 3) / 2;
  };
  const easeOutBack = (t) => {
    const c = clamp(t, 0, 1);
    const c1 = 1.70158;
    const c3 = c1 + 1;
    return 1 + c3 * Math.pow(c - 1, 3) + c1 * Math.pow(c - 1, 2);
  };

  // Deterministic PRNG (mulberry32)
  let rngState = (options.seed ?? Math.floor(Math.random() * 0xffffffff)) >>> 0;
  function rand() {
    rngState = (rngState + 0x6d2b79f5) >>> 0;
    let t = Math.imul(rngState ^ (rngState >>> 15), 1 | rngState);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  }
  const randRange = (a, b) => a + (b - a) * rand();
  const pick = (arr) => arr[Math.floor(rand() * arr.length)];

  /* --------------------------------------------------------- theme & colors -- */

  function hexToRgb(hex) {
    const h = hex.replace("#", "");
    return [
      parseInt(h.slice(0, 2), 16),
      parseInt(h.slice(2, 4), 16),
      parseInt(h.slice(4, 6), 16),
    ];
  }
  function mixHex(a, p, b) {
    const ca = hexToRgb(a);
    const cb = hexToRgb(b);
    const r = Math.round(ca[0] * p + cb[0] * (1 - p));
    const g = Math.round(ca[1] * p + cb[1] * (1 - p));
    const bl = Math.round(ca[2] * p + cb[2] * (1 - p));
    const hex = (n) => n.toString(16).padStart(2, "0");
    return `#${hex(r)}${hex(g)}${hex(bl)}`;
  }
  function rgbaHex(hex, a) {
    const [r, g, b] = hexToRgb(hex);
    return `rgba(${r}, ${g}, ${b}, ${a})`;
  }

  function buildPalette(isDark) {
    // Exact Piquito design tokens (design/tokens.json)
    const surface = isDark ? "#111a2b" : "#e8ecf2";
    const ground = isDark ? "#0b1220" : "#f4f6f9";
    const sunk = isDark ? "#182337" : "#dbe1ea";
    const inkToken = isDark ? "#e5ebf4" : "#101b33";
    const inkMuted = isDark ? "#9aa7bf" : "#4a5670";
    const wave = "#4f77b0";
    const plume = "#6cc4f5";
    const plumePress = "#4fb0ea";
    const beak = isDark ? "#f39a5c" : "#c85a1e";
    // The birdhouse's hole: --term in light. In dark, darker than --term
    // (#141e33), which is lighter than the dark --surface and would read as
    // a lid, not an opening.
    const hole = isDark ? "#080e1a" : "#101b33";
    const leaf = isDark ? "#71aa64" : "#5f9753"; // speaker-7
    const gold = isDark ? "#f3d47c" : "#e6b434"; // warm sun/moon harmony
    const rose = isDark ? "#f46f9e" : "#df5b8b"; // speaker-8

    // In dark mode, soften outlines from stark --ink into a cool twilight
    // slate-blue derived from --ink-muted + --wave (environment) and a brighter
    // moonlight tier derived from --ink + --plume for focal elements (bird,
    // chirp bubble, moon & stars). Light mode uses crisp --ink throughout.
    const ink = isDark ? mixHex(wave, 0.22, inkMuted) : inkToken;
    const heroInk = isDark
      ? mixHex(plume, 0.14, mixHex(inkToken, 0.62, inkMuted))
      : inkToken;

    return {
      isDark,
      surface,
      ground,
      sunk,
      ink,
      heroInk,
      inkMuted,
      plume,
      plumePress,
      beak,
      hole,
      // Exact piquito.net color-mix recipes on --surface
      birdBody: mixHex(plume, 0.38, surface),
      birdWing: mixHex(plume, 0.12, surface),
      houseWall: mixHex(beak, 0.1, surface),
      housePost: mixHex(beak, 0.14, surface),
      treeCanopy: mixHex(leaf, isDark ? 0.22 : 0.19, surface),
      treeTrunk: mixHex(beak, isDark ? 0.15 : 0.13, surface),
      meadowWash: mixHex(leaf, isDark ? 0.06 : 0.06, surface),
      hillLine: rgbaHex(inkMuted, isDark ? 0.22 : 0.2),
      cloudFill: isDark ? mixHex(inkToken, 0.08, surface) : ground,
      cloudStroke: rgbaHex(ink, isDark ? 0.54 : 0.62),
      cloudFine: rgbaHex(ink, isDark ? 0.28 : 0.32),
      sunFill: mixHex(gold, isDark ? 0.28 : 0.32, surface),
      sunRay: isDark ? rgbaHex(heroInk, 0.55) : rgbaHex(beak, 0.68),
      petalMain: isDark ? mixHex(inkToken, 0.18, surface) : ground,
      petalSmall: mixHex(rose, isDark ? 0.28 : 0.22, surface),
      flowerCenter: mixHex(beak, isDark ? 0.78 : 0.72, gold),
      leafFill: mixHex(leaf, isDark ? 0.26 : 0.22, surface),
      bugBody: isDark
        ? mixHex(inkToken, 0.24, surface)
        : mixHex(gold, 0.62, surface),
      bugWing: isDark ? rgbaHex(inkToken, 0.24) : rgbaHex(ground, 0.88),
      bubbleFill: isDark ? mixHex(inkToken, 0.07, surface) : ground,
      inkFine: rgbaHex(ink, 0.5),
      heroInkFine: rgbaHex(heroInk, 0.52),
      inkWood: rgbaHex(ink, 0.26),
      trail: rgbaHex(inkMuted, 0.58),
    };
  }

  const darkMedia = matchMedia("(prefers-color-scheme: dark)");
  const calmMedia = matchMedia("(prefers-reduced-motion: reduce)");
  let themeOverride = options.theme ?? null;
  let calmOverride =
    typeof options.reducedMotion === "boolean" ? options.reducedMotion : null;

  function isDarkNow() {
    if (themeOverride === "dark") return true;
    if (themeOverride === "light") return false;
    const attr = document.documentElement.getAttribute("data-theme");
    if (attr === "dark") return true;
    if (attr === "light") return false;
    return darkMedia.matches;
  }
  function isCalmNow() {
    return calmOverride !== null ? calmOverride : calmMedia.matches;
  }

  let P = buildPalette(isDarkNow());

  /* --------------------------------------------------------- world geometry -- */

  function groundY(x) {
    const y =
      212 + Math.sin((x - 170) * 0.0085) * 3.0 + Math.cos(x * 0.021) * 1.3;
    // Past the garden's left (where nothing stands: the first tuft is at
    // x = -72, the tree at 80), a canvas larger than its stage rolls the
    // meadow in low swells; x is tested first, so the calls made before S
    // exists, all at x >= 64, never read it.
    return x < -40 && S.cam.wide ? y - swell(x) : y;
  }
  // 11 units high, about 600 apart, eased in over the 180 left of x = -40
  function swell(x) {
    const t = clamp((-40 - x) / 180, 0, 1);
    return 11 * t * t * (3 - 2 * t) * (0.5 - 0.5 * Math.cos((x + 40) * 0.0105));
  }

  // The tree is drawn about x = 80 (TREE_X0); TREE.x and the points below are
  // where it stands now, which placeTree() moves right in a narrow stage.
  const TREE_X0 = 80;
  const TREE = {
    x: TREE_X0,
    baseY: groundY(TREE_X0),
    branchTip: { x: 133, y: 135 },
    perch: { x: 117, y: 138 },
  };

  // Roomier birdhouse matching piquito.net/privacy proportions, with clean clearance
  // between the dark round hole and the perch peg underneath
  const HOUSE = {
    x: 320,
    baseY: groundY(320),
    wallLeft: 285,
    wallRight: 355,
    wallTop: 100,
    wallBottom: 178,
    roofPeakY: 56,
    eaveLeft: 270,
    eaveRight: 370,
    eaveY: 105,
    holeX: 320,
    holeY: 123,
    holeR: 11.2,
    perchY: 162,
    perchLeft: 290,
    perchRight: 324,
  };

  const FLOWERS = [
    {
      x: 196,
      baseY: groundY(196),
      height: 34, // reaches right to Piquito's beak height for pecking!
      lean: -4,
      petals: 6,
      petalLen: 7.4,
      petalW: 4.4,
      centerR: 4.1,
      main: true,
      angle: 0,
      vel: 0,
      phase: 0.4,
    },
    {
      x: 222,
      baseY: groundY(222),
      height: 22,
      lean: 3.5,
      petals: 5,
      petalLen: 5.3,
      petalW: 3.3,
      centerR: 3.0,
      main: false,
      angle: 0,
      vel: 0,
      phase: 1.9,
    },
  ];

  // Bird perch coordinates (feet contact point + natural facing direction)
  const PERCHES = {
    perch: {
      x: 303,
      y: HOUSE.perchY - 0.5,
      facing: -1,
      kind: "house",
    },
    roof: {
      x: HOUSE.x,
      y: HOUSE.roofPeakY + 0.5,
      facing: -1,
      kind: "roof",
    },
    branch: {
      x: TREE.perch.x,
      y: TREE.perch.y,
      facing: 1,
      kind: "tree",
    },
    ground: {
      x: 150,
      y: groundY(150),
      facing: 1,
      kind: "ground",
    },
  };
  // Close-up spot beside the main daisy reached by a single hop before pecking
  const PECK_SPOT = { x: 172, y: groundY(172) };

  const GRASS_TUFTS = [
    { x: 64, scale: 0.9, blades: 3, phase: 0.1 },
    { x: 96, scale: 0.8, blades: 2, phase: 1.2 },
    { x: 130, scale: 0.72, blades: 2, phase: 2.3 },
    { x: 185, scale: 0.82, blades: 3, phase: 0.7 },
    { x: 236, scale: 0.75, blades: 2, phase: 1.8 },
    { x: 303, scale: 0.88, blades: 3, phase: 2.9 },
    { x: 337, scale: 0.82, blades: 2, phase: 0.5 },
    // Gentle wide-strip extensions
    { x: -72, scale: 0.78, blades: 2, phase: 0.8 },
    { x: -18, scale: 0.85, blades: 3, phase: 1.4 },
    { x: 24, scale: 0.7, blades: 2, phase: 2.6 },
    { x: 392, scale: 0.85, blades: 3, phase: 0.9 },
    { x: 448, scale: 0.75, blades: 2, phase: 2.0 },
    { x: 512, scale: 0.8, blades: 2, phase: 1.1 },
  ];

  const STARS = [
    { x: 148, y: 34, r: 4.0, phase: 0.3, speed: 1.2, sparkle: true },
    { x: 244, y: 27, r: 3.4, phase: 1.8, speed: 1.5, sparkle: true },
    { x: 268, y: 54, r: 1.4, phase: 3.1, speed: 1.1, sparkle: false },
    { x: 46, y: 36, r: 3.3, phase: 4.5, speed: 1.3, sparkle: true },
    { x: 386, y: 38, r: 3.1, phase: 2.4, speed: 1.2, sparkle: true },
    { x: 112, y: 21, r: 1.3, phase: 5.2, speed: 1.7, sparkle: false },
    { x: -24, y: 42, r: 3.0, phase: 1.1, speed: 1.4, sparkle: true },
    { x: -82, y: 28, r: 1.4, phase: 3.8, speed: 1.3, sparkle: false },
    { x: 454, y: 32, r: 3.2, phase: 2.9, speed: 1.5, sparkle: true },
    { x: 506, y: 52, r: 1.3, phase: 0.9, speed: 1.2, sparkle: false },
  ];

  /* ---------------------------------------------------------- scene state -- */

  const BIRD_SCALE = 0.79;

  const S = {
    t: 0,
    cam: {
      scale: 1,
      ox: 0,
      oy: 0,
      visLeft: 0,
      visRight: 420,
      visTop: 0,
      visBottom: 250,
      actLeft: 0,
      actRight: 420,
      wide: false,
      skyLift: 0,
    },
    // The stage's box within the canvas, in canvas pixels (resize())
    frame: null,

    // Environment physics
    breeze: 0,
    breezeTimer: randRange(11, 18),
    breezeActive: 0,
    breezeDur: 2.6,
    treeSway: 0,
    treeVel: 0,
    houseWiggle: 0,
    houseVel: 0,
    sunPulse: 0,

    // Drifting clouds (third gentle distant cloud for ultra-wide rectangles)
    clouds: [
      { x: 252, y: 49, scale: 0.92, speed: 4.2, variant: 0 },
      { x: 48, y: 34, scale: 0.7, speed: 2.9, variant: 1 },
      { x: 432, y: 42, scale: 0.78, speed: 3.4, variant: 1 },
    ],

    // Particles & transient story marks
    leaves: [],
    pollen: [],
    ripples: [],
    chirpBubble: null,

    // Live flight trails: array of independent strokes [[{ x, y, born }, ...]]
    trails: [],
    staticTrail: true,

    pointer: { active: false, x: 210, y: 120 },

    // The Bug (bee in light, firefly in dark)
    bug: {
      x: 212,
      y: 156,
      vx: 14,
      vy: -6,
      targetX: 204,
      targetY: 164,
      holdTimer: 1.2,
      scaredTimer: 0,
      wingPhase: 0,
      glowPhase: randRange(0, Math.PI * 2),
      history: [],
    },

    // Piquito (starts visibly perched beside the flower, then launches into a
    // signature piquito.net loop-de-loop up to the birdhouse!)
    bird: {
      perch: "ground",
      x: PERCHES.ground.x,
      y: PERCHES.ground.y,
      facing: 1,
      pitch: 0,
      squashX: 1,
      squashY: 1,
      hopY: 0,
      wingFlap: 0,
      wingFlutter: 0,
      beakOpen: 0,
      headTilt: 0,
      targetHeadTilt: 0,
      gazeX: 0,
      gazeY: 0,
      tailWag: 0,
      blinkTimer: randRange(2.0, 4.2),
      blinkDur: 0,
      doubleBlink: false,

      state: "idle",
      stateAge: 0,
      stateDur: 0.75,
      nextActionTimer: 0.75,
      actionsDone: 0,
      lastAction: "",
      introDone: false,
      queuedAction: null,

      flight: null,
      hop: null,
      peckCount: 0,
      peckTotal: 3,
      peckHitDone: false,
      peckTicks: [],
      peekLook: -1,
      peekTargetLook: -1,
      peekChirpDone: false,
      peekDepth: 0,
    },
  };

  /* --------------------------------------------------- Bezier flight paths -- */

  function sampleFlightPath(f, u) {
    const t = clamp(u, 0, 1);
    const mt = 1 - t;
    let x =
      mt * mt * mt * f.p0.x +
      3 * mt * mt * t * f.p1.x +
      3 * mt * t * t * f.p2.x +
      t * t * t * f.p3.x;
    let y =
      mt * mt * mt * f.p0.y +
      3 * mt * mt * t * f.p1.y +
      3 * mt * t * t * f.p2.y +
      t * t * t * f.p3.y;

    if (f.loop) {
      // Crisp, airy piquito.net loop-de-loop!
      const lu = (t - f.loopStart) / (f.loopEnd - f.loopStart);
      if (lu > 0 && lu < 1) {
        const env = Math.sin(Math.PI * lu);
        const theta = lu * Math.PI * 2;
        // +sin(theta) moves forward on entry/exit and curls backward across the top,
        // tracing an authentic self-crossing piquito.net loop-de-loop!
        const r = f.loopR * Math.pow(env, 0.78);
        x += Math.sin(theta) * r * f.loopDir * 1.15;
        y += (Math.cos(theta) - 1) * r * 0.96;
      }
    }
    return { x, y };
  }

  function startFlightTo(destKey, { forceLoop = null, fromLeft = false } = {}) {
    const b = S.bird;
    const dest = PERCHES[destKey];
    if (!dest) return;

    const startX = fromLeft ? Math.max(S.cam.actLeft + 18, 22) : b.x;
    const startY = fromLeft ? 158 : b.y - 12;
    const endX = dest.x;
    const endY = dest.y - 11;
    const dx = endX - startX;
    const dist = Math.hypot(dx, endY - startY);

    const doLoop =
      forceLoop !== null ? forceLoop : dist > 95 && (fromLeft || rand() < 0.52);

    const midX = (startX + endX) * 0.5;
    // Keep flight arc & loop cleanly below the sun (sun is at y ≈ 44)
    const sunClearY = 112 - S.cam.skyLift * 0.28;
    const baseArcY = doLoop
      ? clamp(Math.min(startY, endY) - 6, sunClearY + 18, 156)
      : clamp(
          Math.min(startY, endY) - clamp(36 + dist * 0.14, 40, 72),
          sunClearY - 10,
          146,
        );

    const p0 = { x: startX, y: startY };
    const p3 = { x: endX, y: endY };
    const p1 = {
      x: lerp(startX, midX, 0.7),
      y: baseArcY + (doLoop ? 12 : 0),
    };
    const p2 = {
      x: lerp(midX, endX, 0.34),
      y: baseArcY - (doLoop ? 2 : 6),
    };

    const dur = clamp(
      dist / 122 + (doLoop ? 0.72 : 0.25),
      fromLeft ? 1.95 : 1.15,
      2.45,
    );

    b.flight = {
      destKey,
      dest,
      p0,
      p1,
      p2,
      p3,
      dur,
      loop: doLoop,
      loopStart: 0.2,
      loopEnd: 0.72,
      loopR: clamp(dist * 0.19, 25, 32),
      loopDir: dx >= 0 ? 1 : -1,
      prevX: startX,
      prevY: startY,
      trailReady: false,
    };

    S.staticTrail = false;
    b.facing = dx >= 0 ? 1 : -1;
    b.peekDepth = 0;

    // Start an independent trail stroke for this flight
    const stroke = [];
    S.trails.push(stroke);
    if (S.trails.length > 3) S.trails.shift();
    b.flight.stroke = stroke;

    if (fromLeft) {
      b.state = "fly";
      b.stateAge = 0;
      b.x = startX;
      b.y = startY;
      stroke.push({ x: startX - 18, y: startY + 8, born: S.t });
    } else {
      b.state = "crouch";
      b.stateAge = 0;
      b.stateDur = 0.2;
    }
  }

  // true if it chirped: in the air, or on its way through the door, it can't
  function triggerChirp() {
    const b = S.bird;
    if (
      b.state === "fly" ||
      b.state === "peek_enter" ||
      b.state === "peek_exit"
    ) {
      return false;
    }
    if (b.state === "peek_in" || b.state === "peek_out") {
      S.chirpBubble = {
        x: HOUSE.holeX - 30,
        y: HOUSE.holeY - 16,
        dir: -1,
        age: 0,
        dur: 1.55,
        seed: rand() * 10,
      };
      b.beakOpen = 1;
      S.houseVel += 2.2;
      return true;
    }
    b.state = "chirp";
    b.stateAge = 0;
    b.stateDur = 1.45;
    b.lastAction = "chirp";
    S.chirpBubble = {
      x: b.x + b.facing * 31,
      y: b.y - 38,
      dir: b.facing,
      age: 0,
      dur: 1.55,
      seed: rand() * 10,
    };
    return true;
  }

  // a chirp someone asked for, by a click or a key: heard, where the page
  // gives it a voice. The bird's own chirps are silent.
  function chirpAsked() {
    if (triggerChirp() && options.onChirp) options.onChirp();
  }

  function triggerHop(
    targetX,
    targetY,
    newFacing,
    { height = 14, dur = 0.36, onDone = null } = {},
  ) {
    const b = S.bird;
    b.state = "hop";
    b.stateAge = 0;
    b.stateDur = dur;
    b.hop = {
      sx: b.x,
      sy: b.y,
      ex: targetX,
      ey: targetY,
      height,
      facing: newFacing ?? b.facing,
      onDone,
    };
    b.facing = newFacing ?? b.facing;
  }

  function beginPeckStrokes() {
    const b = S.bird;
    b.facing = 1;
    b.x = PECK_SPOT.x;
    b.y = PECK_SPOT.y;
    b.state = "peck";
    b.stateAge = 0;
    b.peckCount = 0;
    b.peckTotal = 2 + Math.floor(rand() * 2);
    b.peckHitDone = false;
    b.lastAction = "peck";
  }

  function startPeckFlower() {
    const b = S.bird;
    if (b.perch !== "ground") {
      startFlightTo("ground", { forceLoop: rand() < 0.4 });
      b.queuedAction = "peck";
      return;
    }
    b.lastAction = "peck";
    if (Math.abs(b.x - PECK_SPOT.x) > 4) {
      // Hop forward from the meadow resting spot up to the daisy
      triggerHop(PECK_SPOT.x, PECK_SPOT.y, 1, {
        height: 11,
        dur: 0.3,
        onDone: "peck",
      });
    } else {
      beginPeckStrokes();
    }
  }

  function startPeekHouse() {
    const b = S.bird;
    if (b.perch !== "perch") {
      startFlightTo("perch", { forceLoop: rand() < 0.45 });
      b.queuedAction = "peek";
      return;
    }
    b.facing = 1;
    b.state = "peek_enter";
    b.stateAge = 0;
    b.stateDur = 0.4;
    b.peekDepth = 0;
    b.peekChirpDone = false;
    b.lastAction = "peek";
  }

  function spawnLeaves(count, originX, originY) {
    for (let i = 0; i < count; i++) {
      S.leaves.push({
        x: originX + randRange(-24, 20),
        y: originY + randRange(-14, 10),
        vx: randRange(-6, 12),
        vy: randRange(12, 20),
        rot: randRange(-0.8, 0.8),
        swayPhase: randRange(0, Math.PI * 2),
        swayAmp: randRange(12, 22),
        size: randRange(4.4, 6.2),
        age: 0,
        dur: randRange(2.8, 4.4),
      });
    }
  }

  function spawnPollen(x, y, count) {
    for (let i = 0; i < count; i++) {
      const a = randRange(-Math.PI * 0.9, -Math.PI * 0.1);
      const sp = randRange(11, 26);
      S.pollen.push({
        x: x + randRange(-3, 3),
        y: y + randRange(-3, 3),
        vx: Math.cos(a) * sp,
        vy: Math.sin(a) * sp - 4,
        r: randRange(1.2, 1.9),
        age: 0,
        dur: randRange(0.9, 1.5),
      });
    }
  }

  function spawnRipple(x, y) {
    S.ripples.push({ x, y, age: 0, dur: 0.65 });
  }

  function triggerBreeze() {
    S.breezeActive = 0.001;
    S.breezeDur = randRange(2.2, 3.2);
    S.treeVel += 0.36;
    for (const fl of FLOWERS) fl.vel += randRange(0.7, 1.15);
    if (rand() < 0.7) spawnLeaves(1 + Math.floor(rand() * 2), TREE.x + 12, 92);
  }

  function spookBug(fromX, fromY) {
    const bug = S.bug;
    const ang = Math.atan2(bug.y - fromY, bug.x - fromX) + randRange(-0.6, 0.6);
    bug.vx = Math.cos(ang) * 95;
    bug.vy = Math.sin(ang) * 75 - 25;
    bug.scaredTimer = 1.4;
    bug.holdTimer = 0;
    bug.targetX = clamp(
      bug.x + Math.cos(ang) * 110,
      S.cam.actLeft + 44,
      S.cam.actRight - 44,
    );
    bug.targetY = clamp(
      bug.y + Math.sin(ang) * 65 - 20,
      S.cam.visTop + 34,
      162,
    );
  }

  /* --------------------------------------------------- autonomous director -- */

  // Lively for the first 2-3 moments after opening About, then settles into a
  // calm, unhurried cadence when the window stays open.
  function nextIdleDelay() {
    const n = S.bird.actionsDone;
    if (n <= 2) return randRange(3.8, 5.6);
    if (n === 3) return randRange(6.5, 9.5);
    return randRange(9.5, 16.5);
  }

  function availablePerches() {
    const keys = [];
    for (const [k, p] of Object.entries(PERCHES)) {
      if (p.x >= S.cam.actLeft + 26 && p.x <= S.cam.actRight - 26) {
        keys.push(k);
      }
    }
    return keys.length ? keys : ["perch", "ground"];
  }

  function chooseNextAction() {
    const b = S.bird;
    b.actionsDone += 1;

    // Opening story: right after opening About, Piquito takes off from the meadow
    // and flies a signature piquito.net loop-de-loop home to the birdhouse!
    if (!b.introDone) {
      b.introDone = true;
      b.lastAction = "fly";
      startFlightTo("perch", { forceLoop: true });
      return;
    }

    const perches = availablePerches();
    const otherPerches = perches.filter((k) => k !== b.perch);
    const bugDist = Math.hypot(S.bug.x - b.x, S.bug.y - (b.y - 16));

    // Playful reaction whenever the bug buzzes right up to Piquito!
    if (bugDist < 58 && b.lastAction !== "bug") {
      b.lastAction = "bug";
      b.facing = S.bug.x >= b.x ? 1 : -1;
      triggerHop(b.x, b.y, b.facing);
      spookBug(b.x, b.y - 18);
      return;
    }

    const actions = [];
    if (otherPerches.length) actions.push("fly", "fly", "fly");
    actions.push("chirp", "hop");
    if (b.perch === "perch") {
      actions.push("peek", "peek");
    } else if (rand() < 0.35) {
      actions.push("peek");
    }
    if (b.perch === "ground") {
      actions.push("peck", "peck", "peck");
    } else if (perches.includes("ground") && rand() < 0.45) {
      actions.push("peck");
    }

    const filtered = actions.filter((a) => a !== b.lastAction || a === "fly");
    const chosen = pick(filtered.length ? filtered : actions);

    if (chosen === "fly") {
      b.lastAction = "fly";
      startFlightTo(pick(otherPerches));
    } else if (chosen === "peek") {
      startPeekHouse();
    } else if (chosen === "peck") {
      startPeckFlower();
    } else if (chosen === "chirp") {
      triggerChirp();
    } else if (chosen === "hop") {
      b.lastAction = "hop";
      const base = PERCHES[b.perch];
      const flip = rand() < 0.6 ? -b.facing : b.facing;
      let tx = b.x;
      let ty = b.y;
      if (b.perch === "ground") {
        // Stay comfortably parked back from the daisy while idling on the meadow
        tx = clamp(base.x + randRange(-12, 6), 136, 156);
        ty = groundY(tx);
      } else if (b.perch === "branch") {
        tx = clamp(base.x + randRange(-6, 7), base.x - 9, base.x + 9);
        ty = base.y + (tx - base.x) * -0.1;
      } else if (b.perch === "perch") {
        tx = clamp(
          base.x + randRange(-5, 9),
          HOUSE.perchLeft + 6,
          HOUSE.perchRight - 6,
        );
        ty = HOUSE.perchY - 0.5;
      }
      triggerHop(tx, ty, flip);
    }
  }

  /* ---------------------------------------------------------- simulation -- */

  function update(dt) {
    S.t += dt;
    const b = S.bird;

    // 1. Breeze & plant spring physics
    S.breezeTimer -= dt;
    if (S.breezeTimer <= 0) {
      triggerBreeze();
      S.breezeTimer = randRange(12, 20);
    }
    if (S.breezeActive > 0) {
      S.breezeActive += dt;
      if (S.breezeActive >= S.breezeDur) {
        S.breezeActive = 0;
        S.breeze = 0;
      } else {
        S.breeze = Math.sin(Math.PI * (S.breezeActive / S.breezeDur));
      }
    }

    const treeTarget = S.breeze * 0.045 + Math.sin(S.t * 0.75) * 0.006;
    S.treeVel += ((treeTarget - S.treeSway) * 28 - S.treeVel * 4.5) * dt;
    S.treeSway += S.treeVel * dt;

    S.houseVel += ((0 - S.houseWiggle) * 75 - S.houseVel * 7.5) * dt;
    S.houseWiggle += S.houseVel * dt;

    for (const fl of FLOWERS) {
      const target = S.breeze * 0.13 + Math.sin(S.t * 1.15 + fl.phase) * 0.025;
      fl.vel += ((target - fl.angle) * 34 - fl.vel * 4.2) * dt;
      fl.angle += fl.vel * dt;
    }

    if (S.sunPulse > 0) S.sunPulse = Math.max(0, S.sunPulse - dt * 1.4);

    // 2. Drifting clouds
    const wrapMargin = 84;
    const spanLeft = S.cam.actLeft - wrapMargin;
    const spanRight = S.cam.actRight + wrapMargin;
    for (const c of S.clouds) {
      c.x += (c.speed + S.breeze * 7) * dt;
      if (c.x > spanRight) c.x = spanLeft;
    }

    // 3. The Bug (organic buzzing steering)
    const bug = S.bug;
    bug.wingPhase += dt * (bug.scaredTimer > 0 ? 78 : 48);
    bug.glowPhase += dt * 2.4;
    if (bug.scaredTimer > 0)
      bug.scaredTimer = Math.max(0, bug.scaredTimer - dt);

    const dxBug = bug.targetX - bug.x;
    const dyBug = bug.targetY - bug.y;
    const dBug = Math.hypot(dxBug, dyBug);

    if (dBug < 10) {
      bug.holdTimer -= dt;
      if (bug.holdTimer <= 0) {
        const r = rand();
        const left = S.cam.actLeft + 36;
        const right = S.cam.actRight - 36;
        const top = S.cam.visTop + 34;
        if (r < 0.36) {
          const fl = FLOWERS[rand() < 0.7 ? 0 : 1];
          bug.targetX = fl.x + fl.lean + randRange(-8, 8);
          bug.targetY = fl.baseY - fl.height - randRange(9, 18);
          bug.holdTimer = randRange(2.2, 4.6);
        } else if (r < 0.58 && b.state === "idle") {
          bug.targetX = clamp(b.x + b.facing * randRange(24, 46), left, right);
          bug.targetY = clamp(b.y - randRange(14, 32), top, 182);
          bug.holdTimer = randRange(1.6, 3.0);
        } else if (r < 0.78 && TREE.branchTip.x > left) {
          bug.targetX = TREE.branchTip.x + randRange(-14, 18);
          bug.targetY = TREE.branchTip.y + randRange(-26, 12);
          bug.holdTimer = randRange(1.8, 3.4);
        } else {
          bug.targetX = randRange(Math.max(left, 110), Math.min(right, 340));
          bug.targetY = randRange(Math.max(top, 58), 165);
          bug.holdTimer = randRange(0.9, 1.9);
        }
      }
    }

    const steer = bug.scaredTimer > 0 ? 5.2 : 2.1;
    const wobbleX = Math.sin(S.t * 3.8) * 12 + Math.cos(S.t * 1.9) * 8;
    const wobbleY = Math.cos(S.t * 4.6) * 10 + Math.sin(S.t * 2.5) * 6;
    bug.vx += (dxBug * steer + wobbleX - bug.vx) * Math.min(1, dt * 3.2);
    bug.vy += (dyBug * steer + wobbleY - bug.vy) * Math.min(1, dt * 3.2);
    const maxSp = bug.scaredTimer > 0 ? 115 : 34;
    const sp = Math.hypot(bug.vx, bug.vy);
    if (sp > maxSp) {
      bug.vx = (bug.vx / sp) * maxSp;
      bug.vy = (bug.vy / sp) * maxSp;
    }
    bug.x += bug.vx * dt;
    bug.y += bug.vy * dt;

    for (const fl of FLOWERS) {
      const fx = fl.x + fl.lean;
      const fy = fl.baseY - fl.height;
      if (Math.hypot(bug.x - fx, bug.y - fy) < 15) {
        fl.vel += Math.sin(S.t * 9) * 0.4 * dt;
      }
    }

    const lastBh = bug.history[bug.history.length - 1];
    if (!lastBh || Math.hypot(bug.x - lastBh.x, bug.y - lastBh.y) > 7.5) {
      bug.history.push({ x: bug.x, y: bug.y, born: S.t });
      if (bug.history.length > 9) bug.history.shift();
    }
    bug.history = bug.history.filter((p) => S.t - p.born < 0.85);

    // 4. Bird blinks, squash/stretch & gaze
    b.blinkTimer -= dt;
    if (b.blinkDur > 0) {
      b.blinkDur = Math.max(0, b.blinkDur - dt);
    } else if (b.blinkTimer <= 0) {
      b.blinkDur = 0.115;
      if (b.doubleBlink) {
        b.doubleBlink = false;
        b.blinkTimer = randRange(2.8, 5.6);
      } else if (rand() < 0.22) {
        b.doubleBlink = true;
        b.blinkTimer = 0.23;
      } else {
        b.blinkTimer = randRange(2.6, 5.4);
      }
    }

    const sqK = 1 - Math.exp(-dt * 14);
    b.squashX += (1 - b.squashX) * sqK;
    b.squashY += (1 - b.squashY) * sqK;
    b.wingFlutter = Math.max(0, b.wingFlutter - dt * 3.5);
    b.beakOpen = Math.max(0, b.beakOpen - dt * 5.2);

    let lookTarget = null;
    if (b.state === "idle") {
      const bd = Math.hypot(bug.x - b.x, bug.y - (b.y - 16));
      if (S.pointer.active) {
        lookTarget = { x: S.pointer.x, y: S.pointer.y };
      } else if (bd < 115) {
        lookTarget = { x: bug.x, y: bug.y };
      }
    }
    if (lookTarget) {
      const lx = (lookTarget.x - b.x) * b.facing;
      const ly = lookTarget.y - (b.y - 18);
      const ang = clamp(
        Math.atan2(ly, Math.max(18, Math.abs(lx))),
        -0.42,
        0.32,
      );
      b.targetHeadTilt = ang * 0.38;
      b.gazeX +=
        (clamp((lookTarget.x - b.x) / 90, -1, 1) * b.facing - b.gazeX) *
        Math.min(1, dt * 8);
      b.gazeY += (clamp(ly / 90, -1, 1) - b.gazeY) * Math.min(1, dt * 8);
    } else {
      b.targetHeadTilt = Math.sin(S.t * 0.6) * 0.04;
      b.gazeX *= Math.exp(-dt * 6);
      b.gazeY *= Math.exp(-dt * 6);
    }
    b.headTilt += (b.targetHeadTilt - b.headTilt) * Math.min(1, dt * 9);

    // 5. Bird behavior state machine
    b.stateAge += dt;

    if (b.state === "idle") {
      b.hopY = 0;
      b.pitch += (0 - b.pitch) * Math.min(1, dt * 10);
      b.tailWag = Math.sin(S.t * 1.6) * 0.04;
      b.nextActionTimer -= dt;
      if (b.nextActionTimer <= 0) {
        chooseNextAction();
        b.nextActionTimer = nextIdleDelay();
      }
    } else if (b.state === "crouch") {
      const u = clamp(b.stateAge / b.stateDur, 0, 1);
      b.squashX = lerp(1, 1.13, u);
      b.squashY = lerp(1, 0.85, u);
      b.pitch = lerp(0, 0.14, u);
      if (b.stateAge >= b.stateDur) {
        b.state = "fly";
        b.stateAge = 0;
        b.squashX = 0.92;
        b.squashY = 1.1;
        if (b.perch === "branch") S.treeVel -= 0.42;
        if (b.perch === "perch" || b.perch === "roof")
          S.houseVel += b.facing * 1.4;
      }
    } else if (b.state === "fly") {
      const f = b.flight;
      const u = clamp(b.stateAge / f.dur, 0, 1);
      const e =
        u < 0.82
          ? (u / 0.82) * 0.86
          : 0.86 + easeOutCubic((u - 0.82) / 0.18) * 0.14;
      const pos = sampleFlightPath(f, e);
      const ahead = sampleFlightPath(f, Math.min(1, e + 0.01));
      const vx = ahead.x - pos.x;
      const vy = ahead.y - pos.y;

      b.x = pos.x;
      b.y = pos.y;

      // Keep bird facing its overall flight direction so it never snaps mid-loop
      b.facing = f.loopDir;
      const vLen = Math.hypot(vx, vy) + 0.001;
      const rawAng = Math.atan2(vy, Math.max(0.25, vx * f.loopDir));
      const targetPitch = clamp(rawAng, -0.68, 0.62);
      b.pitch += (targetPitch - b.pitch) * Math.min(1, dt * 14);

      const flapFreq = u > 0.84 ? 19 : 13.5;
      b.wingFlap = Math.sin(b.stateAge * flapFreq * Math.PI * 2 * 0.28 + 0.6);

      // Record continuous smooth trail directly behind the bird along the path tangent
      const trailPos = sampleFlightPath(f, Math.max(0, e - 0.045));
      const tx = trailPos.x;
      const ty = trailPos.y + 4;
      const moved = Math.hypot(tx - f.prevX, ty - f.prevY);
      if (!f.trailReady) {
        if (e > 0.045) {
          f.prevX = tx;
          f.prevY = ty;
          f.trailReady = true;
          f.stroke.push({ x: tx, y: ty, born: S.t });
        }
      } else if (moved > 3.0) {
        f.stroke.push({ x: tx, y: ty, born: S.t });
        f.prevX = tx;
        f.prevY = ty;
      }

      if (u >= 1) {
        b.perch = f.destKey;
        b.x = f.dest.x;
        b.y = f.dest.y;
        b.facing = f.dest.facing;
        b.pitch = 0;
        b.squashX = 1.14;
        b.squashY = 0.86;
        b.wingFlutter = 0.5;
        b.flight = null;

        if (f.dest.kind === "tree") {
          S.treeVel += 0.62;
          spawnLeaves(2, TREE.x + 18, 98);
        } else if (f.dest.kind === "house" || f.dest.kind === "roof") {
          S.houseVel += 2.6;
        } else if (f.dest.kind === "ground") {
          FLOWERS[0].vel += 0.32;
        }

        const q = b.queuedAction;
        b.queuedAction = null;
        if (q === "peck") {
          startPeckFlower();
        } else if (q === "peek") {
          startPeekHouse();
        } else {
          b.state = "idle";
          b.stateAge = 0;
          b.nextActionTimer = nextIdleDelay();
        }
      }
    } else if (b.state === "hop") {
      const h = b.hop;
      const u = clamp(b.stateAge / b.stateDur, 0, 1);
      b.x = lerp(h.sx, h.ex, u);
      b.y = lerp(h.sy, h.ey, u);
      b.hopY = -Math.sin(Math.PI * u) * h.height;
      b.pitch = Math.sin(Math.PI * u * 2) * -0.08;
      b.wingFlutter = Math.sin(Math.PI * u) * 0.45;
      if (u >= 1) {
        b.x = h.ex;
        b.y = h.ey;
        b.hopY = 0;
        b.pitch = 0;
        b.squashX = 1.12;
        b.squashY = 0.88;
        const done = h.onDone;
        b.hop = null;
        if (done === "peck") {
          beginPeckStrokes();
        } else {
          b.state = "idle";
          b.stateAge = 0;
          b.nextActionTimer = nextIdleDelay();
        }
      }
    } else if (b.state === "chirp") {
      const u = clamp(b.stateAge / b.stateDur, 0, 1);
      const c1 = u < 0.34 ? Math.sin((u / 0.34) * Math.PI) : 0;
      const c2 =
        u > 0.42 && u < 0.78 ? Math.sin(((u - 0.42) / 0.36) * Math.PI) : 0;
      const pulse = Math.max(c1, c2);
      b.beakOpen = pulse;
      b.hopY = -c1 * 7.5 - c2 * 4.5;
      b.pitch = -pulse * 0.13;
      b.headTilt = -pulse * 0.15;
      b.wingFlutter = pulse * 0.4;
      b.tailWag = Math.sin(b.stateAge * 18) * 0.12 * pulse;
      if (u >= 1) {
        b.hopY = 0;
        b.pitch = 0;
        b.state = "idle";
        b.stateAge = 0;
        b.nextActionTimer = nextIdleDelay();
      }
    } else if (b.state === "peck") {
      const peckCycle = 0.44;
      const u = (b.stateAge % peckCycle) / peckCycle;
      const count = Math.floor(b.stateAge / peckCycle);
      if (count >= b.peckTotal) {
        b.pitch = 0;
        b.hopY = 0;
        // One tidy springy hop back to the resting meadow spot away from the daisy!
        triggerHop(PERCHES.ground.x, PERCHES.ground.y, 1, {
          height: 11,
          dur: 0.32,
        });
      } else {
        if (count !== b.peckCount) {
          b.peckCount = count;
          b.peckHitDone = false;
        }
        const strike =
          u < 0.38
            ? easeInOutCubic(u / 0.38)
            : 1 - easeOutCubic((u - 0.38) / 0.62);
        b.pitch = strike * 0.44;
        b.beakOpen = u > 0.24 && u < 0.46 ? 0.55 : 0;
        b.hopY = -Math.sin(Math.PI * strike) * 2.5;
        if (u >= 0.36 && !b.peckHitDone) {
          b.peckHitDone = true;
          const fl = FLOWERS[0];
          fl.vel += 2.4;
          const hitX = fl.x + fl.lean - 4;
          const hitY = fl.baseY - fl.height;
          spawnPollen(hitX, hitY - 2, 3);
          b.peckTicks.push({ x: hitX - 4, y: hitY - 1, age: 0 });
        }
      }
    } else if (b.state === "peek_enter") {
      const u = clamp(b.stateAge / b.stateDur, 0, 1);
      b.x = lerp(PERCHES.perch.x, HOUSE.holeX, easeInOutCubic(u));
      b.y = lerp(PERCHES.perch.y, HOUSE.holeY + 12, easeInOutCubic(u));
      b.hopY = -Math.sin(Math.PI * u) * 7;
      if (u >= 1) {
        b.state = "peek_in";
        b.stateAge = 0;
        b.stateDur = randRange(0.85, 1.3);
        b.hopY = 0;
        S.houseVel += 3.0;
      }
    } else if (b.state === "peek_in") {
      b.peekDepth = 0;
      if (b.stateAge >= b.stateDur) {
        b.state = "peek_out";
        b.stateAge = 0;
        b.stateDur = randRange(2.2, 3.0);
        b.peekLook = -1;
        b.peekTargetLook = -1;
        S.houseVel -= 1.6;
      }
    } else if (b.state === "peek_out") {
      const popIn = easeOutBack(clamp(b.stateAge / 0.36, 0, 1));
      const popOut =
        b.stateAge > b.stateDur - 0.3
          ? 1 - smoothstep((b.stateAge - (b.stateDur - 0.3)) / 0.3)
          : 1;
      b.peekDepth = popIn * popOut;
      b.peekTargetLook = b.stateAge > 0.78 && b.stateAge < 1.55 ? 1 : -1;
      b.peekLook += (b.peekTargetLook - b.peekLook) * Math.min(1, dt * 8);
      if (b.stateAge > 1.15 && !b.peekChirpDone) {
        b.peekChirpDone = true;
        b.beakOpen = 0.9;
        S.chirpBubble = {
          x: HOUSE.holeX - 32,
          y: HOUSE.holeY - 16,
          dir: -1,
          age: 0,
          dur: 1.35,
          seed: rand() * 10,
        };
      }
      if (b.stateAge >= b.stateDur) {
        b.state = "peek_exit";
        b.stateAge = 0;
        b.stateDur = 0.36;
        b.peekDepth = 0;
        S.houseVel += 2.2;
      }
    } else if (b.state === "peek_exit") {
      const u = clamp(b.stateAge / b.stateDur, 0, 1);
      b.x = lerp(HOUSE.holeX, PERCHES.perch.x, easeOutCubic(u));
      b.y = lerp(HOUSE.holeY + 12, PERCHES.perch.y, easeOutCubic(u));
      b.hopY = -Math.sin(Math.PI * u) * 8;
      b.facing = -1;
      if (u >= 1) {
        b.x = PERCHES.perch.x;
        b.y = PERCHES.perch.y;
        b.hopY = 0;
        b.squashX = 1.14;
        b.squashY = 0.86;
        b.state = "idle";
        b.stateAge = 0;
        b.nextActionTimer = nextIdleDelay();
      }
    }

    // 6. Trails & particles expiry (mutate each stroke in-place so active flight references stay valid)
    for (let i = S.trails.length - 1; i >= 0; i--) {
      const st = S.trails[i];
      while (st.length && S.t - st[0].born >= 3.4) st.shift();
      if (st.length === 0 && (!b.flight || b.flight.stroke !== st)) {
        S.trails.splice(i, 1);
      }
    }
    if (S.chirpBubble) {
      S.chirpBubble.age += dt;
      if (S.chirpBubble.age >= S.chirpBubble.dur) S.chirpBubble = null;
    }
    for (const lf of S.leaves) {
      lf.age += dt;
      lf.x +=
        (lf.vx +
          S.breeze * 22 +
          Math.sin(lf.age * 3.2 + lf.swayPhase) * lf.swayAmp) *
        dt;
      lf.y += lf.vy * dt;
      lf.rot += Math.cos(lf.age * 3.2 + lf.swayPhase) * 1.4 * dt;
      const gy = groundY(lf.x);
      if (lf.y > gy - 1) {
        lf.y = gy - 1;
        lf.vx *= 0.8;
        lf.vy = 0;
      }
    }
    S.leaves = S.leaves.filter((lf) => lf.age < lf.dur);

    for (const pl of S.pollen) {
      pl.age += dt;
      pl.x += (pl.vx + S.breeze * 16) * dt;
      pl.y += pl.vy * dt;
      pl.vy += 18 * dt;
    }
    S.pollen = S.pollen.filter((pl) => pl.age < pl.dur);

    for (const rp of S.ripples) rp.age += dt;
    S.ripples = S.ripples.filter((rp) => rp.age < rp.dur);

    for (const tk of b.peckTicks) tk.age += dt;
    b.peckTicks = b.peckTicks.filter((tk) => tk.age < 0.28);
  }

  /* --------------------------------------------------- responsive framing -- */

  // The tree's world position for the stage's shape: the drawing, its hit
  // area, the branch perch and the bug's branch target move together, and a
  // bird resting on the branch moves with it.
  function placeTree(dx) {
    const x = TREE_X0 + dx;
    const step = x - TREE.x;
    if (step === 0) return;
    TREE.x = x;
    TREE.baseY = groundY(x);
    TREE.branchTip.x += step;
    TREE.perch.x += step;
    PERCHES.branch.x = TREE.perch.x;
    const b = S.bird;
    if (b && b.perch === "branch" && b.state !== "fly") b.x += step;
  }

  function computeCamera(cw, ch) {
    // The view is chosen for the stage's box (f); the canvas around it, if
    // the page made it larger, only shows more of the world.
    const f = S.frame || { x: 0, y: 0, w: cw, h: ch };
    const w = f.w;
    const h = f.h;
    const aspect = w / Math.max(1, h);
    let scale, cx, groundScreenY;
    let treeDx = 0;

    if (aspect >= 1.55) {
      scale = h / 238;
      cx = 205;
      groundScreenY = h * 0.875;
    } else if (aspect >= 1.15) {
      scale = Math.min(w / 374, h / 242);
      cx = 204;
      groundScreenY = h * 0.85;
    } else {
      // Narrow: the house keeps its right margin (the view's right edge at
      // 379..391, as before), and the view reaches left to 55..17 rather
      // than 85..17, while the tree steps right by up to 26, so the canopy
      // (its left edge at 39 + dx) keeps 10 units clear of the edge down to
      // aspect 0.65 and below (the view only scales from there), at a scale
      // 9% smaller at most.
      const t = clamp((aspect - 0.65) / 0.5, 0, 1);
      const targetW = lerp(324, 374, t);
      scale = w / targetW;
      cx = lerp(379, 391, t) - targetW / 2;
      groundScreenY = h * lerp(0.76, 0.85, t);
      treeDx = lerp(26, 0, t);
    }
    placeTree(treeDx);

    const ox = f.x + w * 0.5 - cx * scale;
    const oy = f.y + groundScreenY - 212 * scale;
    const visLeft = -ox / scale;
    const visRight = (cw - ox) / scale;
    const visTop = -oy / scale;
    const visBottom = (ch - oy) / scale;
    // the stage's part of the world, all of it unless the canvas is larger
    const actLeft = (f.x - ox) / scale;
    const actRight = (f.x + w - ox) / scale;
    const skyLift = clamp(((oy - f.y) / scale) * 0.42, 0, 56);
    const wide = f.w < cw - 1 || f.h < ch - 1;

    S.cam = {
      scale,
      ox,
      oy,
      visLeft,
      visRight,
      visTop,
      visBottom,
      actLeft,
      actRight,
      wide,
      skyLift,
    };
  }

  function screenToWorld(clientX, clientY) {
    const r = canvas.getBoundingClientRect();
    const dpr = canvas.width / Math.max(1, r.width);
    const px = (clientX - r.left) * dpr;
    const py = (clientY - r.top) * dpr;
    return {
      x: (px - S.cam.ox) / S.cam.scale,
      y: (py - S.cam.oy) / S.cam.scale,
    };
  }

  /* ----------------------------------------------------- drawing helpers -- */

  function strokeStyle(color, width = 1.5) {
    ctx.strokeStyle = color;
    ctx.lineWidth = width;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
  }

  /* ------------------------------------------------ drawing: sky & ground -- */

  function drawSkyElements() {
    const skyY = 44 - S.cam.skyLift;
    const sunX = 196;

    ctx.save();
    if (!P.isDark) {
      // Hand-drawn sun with warm honey wash and gently breathing organic rays
      const pulse = 1 + S.sunPulse * 0.14;
      ctx.translate(sunX, skyY);
      ctx.scale(pulse, pulse);

      ctx.beginPath();
      ctx.arc(0, 0, 14.2, 0, Math.PI * 2);
      ctx.fillStyle = P.sunFill;
      ctx.fill();
      strokeStyle(P.ink, 1.38);
      ctx.stroke();

      const rot = S.t * 0.04;
      strokeStyle(P.sunRay, 1.35);
      const rayLengths = [8.2, 5.2, 7.6, 5.8, 8.6, 5.0, 7.8, 5.5, 7.2];
      for (let i = 0; i < 9; i++) {
        const a = rot + (i / 9) * Math.PI * 2 + (i % 2 === 0 ? 0.04 : -0.03);
        const r0 = 18.8;
        const breathe = Math.sin(S.t * 1.35 + i * 1.15) * 1.05;
        const r1 = r0 + rayLengths[i] + breathe + S.sunPulse * 3.5;
        ctx.beginPath();
        ctx.moveTo(Math.cos(a) * r0, Math.sin(a) * r0);
        ctx.lineTo(Math.cos(a) * r1, Math.sin(a) * r1);
        ctx.stroke();
      }
    } else {
      // Dark mode: storybook 4-point sparkle stars & tiny night dots
      for (const st of STARS) {
        const sx = st.x;
        const sy = st.y - S.cam.skyLift * 0.85;
        if (sx < S.cam.actLeft - 12 || sx > S.cam.actRight + 12) continue;
        const tw =
          0.45 + 0.55 * (0.5 + 0.5 * Math.sin(S.t * st.speed + st.phase));
        ctx.save();
        ctx.translate(sx, sy);
        ctx.globalAlpha = 0.38 + 0.58 * tw;
        if (st.sparkle) {
          const r = st.r * (0.85 + 0.25 * tw);
          const q = r * 0.24;
          ctx.beginPath();
          ctx.moveTo(0, -r);
          ctx.quadraticCurveTo(q * 0.6, -q * 0.6, r, 0);
          ctx.quadraticCurveTo(q * 0.6, q * 0.6, 0, r);
          ctx.quadraticCurveTo(-q * 0.6, q * 0.6, -r, 0);
          ctx.quadraticCurveTo(-q * 0.6, -q * 0.6, 0, -r);
          ctx.closePath();
          ctx.fillStyle = P.sunFill;
          ctx.fill();
          strokeStyle(P.heroInk, 0.9);
          ctx.stroke();
        } else {
          ctx.beginPath();
          ctx.arc(0, 0, st.r * (0.85 + 0.2 * tw), 0, Math.PI * 2);
          ctx.fillStyle = P.heroInk;
          ctx.fill();
        }
        ctx.restore();
      }

      // True geometric storybook crescent moon!
      const pulse = 1 + S.sunPulse * 0.14;
      ctx.translate(sunX, skyY);
      ctx.scale(pulse, pulse);
      ctx.rotate(-0.18 + Math.sin(S.t * 0.48) * 0.03);
      // Two intersecting circles: outer (0, 0, R=14.5), inner (6.2, -2.6, r=12.4)
      // Intersection angles computed exactly for a crisp graceful crescent
      const R = 14.5;
      const cx = 6.2;
      const cy = -2.6;
      const r = 12.2;
      const d = Math.hypot(cx, cy);
      const baseAng = Math.atan2(cy, cx);
      const cosA = clamp((R * R + d * d - r * r) / (2 * R * d), -1, 1);
      const alpha = Math.acos(cosA);
      const p1x = Math.cos(baseAng + alpha) * R;
      const p1y = Math.sin(baseAng + alpha) * R;
      const p2x = Math.cos(baseAng - alpha) * R;
      const p2y = Math.sin(baseAng - alpha) * R;
      const innerA1 = Math.atan2(p1y - cy, p1x - cx);
      const innerA2 = Math.atan2(p2y - cy, p2x - cx);

      ctx.beginPath();
      ctx.arc(0, 0, R, baseAng + alpha, baseAng - alpha + Math.PI * 2, false);
      ctx.arc(cx, cy, r, innerA2, innerA1, true);
      ctx.closePath();
      ctx.fillStyle = P.sunFill;
      ctx.fill();
      strokeStyle(P.heroInk, 1.38);
      ctx.stroke();
    }
    ctx.restore();

    // Drifting hand-drawn clouds
    for (const c of S.clouds) {
      const cy = c.y - S.cam.skyLift * (c.variant === 0 ? 0.55 : 0.8);
      ctx.save();
      // On a canvas larger than its stage, the clouds' span ends in view,
      // so a cloud fades in at its left end and out at its right.
      if (S.cam.wide) {
        const span = 84;
        ctx.globalAlpha = Math.min(
          clamp((c.x - (S.cam.actLeft - span)) / 70, 0, 1),
          clamp((S.cam.actRight + span - c.x) / 70, 0, 1),
        );
      }
      drawCloud(c.x, cy, c.scale, c.variant);
      ctx.restore();
    }
  }

  function drawCloud(x, y, s, variant) {
    ctx.save();
    ctx.translate(x, y);
    ctx.scale(s, s);
    ctx.beginPath();
    if (variant === 0) {
      ctx.moveTo(-22, 8);
      ctx.bezierCurveTo(-30, 8, -31, -3, -22, -4);
      ctx.bezierCurveTo(-22, -14, -8, -18, -1, -10);
      ctx.bezierCurveTo(6, -16, 20, -12, 20, -2);
      ctx.bezierCurveTo(29, -1, 29, 8, 20, 8);
      ctx.quadraticCurveTo(0, 9.5, -22, 8);
    } else {
      ctx.moveTo(-17, 6);
      ctx.bezierCurveTo(-24, 6, -24, -3, -15, -4);
      ctx.bezierCurveTo(-13, -13, 1, -14, 5, -5);
      ctx.bezierCurveTo(15, -7, 22, -1, 18, 6);
      ctx.quadraticCurveTo(0, 7.2, -17, 6);
    }
    ctx.closePath();
    ctx.fillStyle = P.cloudFill;
    ctx.fill();
    strokeStyle(P.cloudStroke, 1.25);
    ctx.stroke();

    // Subtle soft inner puff accent line
    ctx.beginPath();
    if (variant === 0) {
      ctx.moveTo(-14, 4.5);
      ctx.quadraticCurveTo(0, 5.8, 13, 4.2);
    } else {
      ctx.moveTo(-9, 3);
      ctx.quadraticCurveTo(1, 4, 10, 2.8);
    }
    strokeStyle(P.cloudFine, 0.85);
    ctx.stroke();
    ctx.restore();
  }

  function drawMeadow() {
    const left = S.cam.visLeft - 24;
    const right = S.cam.visRight + 24;
    const bottom = S.cam.visBottom + 24;

    // Subtle distant rolling hill contour
    ctx.save();
    ctx.beginPath();
    for (let x = left; x <= right; x += 14) {
      const y = 198 + Math.sin(x * 0.0065 + 1.4) * 7 + Math.cos(x * 0.013) * 3;
      if (x === left) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    strokeStyle(P.hillLine, 1.05);
    ctx.stroke();
    ctx.restore();

    // Soft meadow wash below foreground ground line
    ctx.save();
    ctx.beginPath();
    ctx.moveTo(left, bottom);
    for (let x = left; x <= right; x += 10) {
      ctx.lineTo(x, groundY(x));
    }
    ctx.lineTo(right, groundY(right));
    ctx.lineTo(right, bottom);
    ctx.closePath();
    ctx.fillStyle = P.meadowWash;
    ctx.fill();

    // Main hand-drawn ground line
    ctx.beginPath();
    for (let x = left; x <= right; x += 10) {
      const y = groundY(x);
      if (x === left) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.lineTo(right, groundY(right));
    strokeStyle(P.ink, 1.45);
    ctx.stroke();
    ctx.restore();

    // Crisp grass wisps along the ground
    strokeStyle(P.ink, 1.12);
    for (const g of GRASS_TUFTS) {
      if (g.x < left || g.x > right) continue;
      const gy = groundY(g.x);
      const sway = S.breeze * 3.2 + Math.sin(S.t * 1.4 + g.phase) * 0.8;
      ctx.save();
      ctx.translate(g.x, gy + 0.5);
      ctx.scale(g.scale, g.scale);
      ctx.beginPath();
      ctx.moveTo(0, 0);
      ctx.quadraticCurveTo(-2 + sway * 0.5, -5, -4.5 + sway, -9.2);
      ctx.moveTo(1.5, 0);
      ctx.quadraticCurveTo(2 + sway * 0.6, -6, 3.5 + sway, -10.5);
      if (g.blades === 3) {
        ctx.moveTo(3, 0);
        ctx.quadraticCurveTo(5 + sway * 0.5, -4, 7.2 + sway * 0.8, -7.2);
      }
      ctx.stroke();
      ctx.restore();
    }

    if (S.cam.wide) drawLongMeadow(left, right);
  }

  // A canvas larger than its stage shows the meadow far past the garden:
  // tufts on as GRASS_TUFTS leave off, spaced by a fixed hash of their
  // number (the seeded rand() would shift every later draw of the scene),
  // and now and then a small flower, smaller than the garden's daisies.
  function hash01(k) {
    const v = Math.sin(k * 127.1 + 311.7) * 43758.5453;
    return v - Math.floor(v);
  }
  function drawLongMeadow(left, right) {
    const sway = S.breeze * 3.2;
    for (const dir of [-1, 1]) {
      let x = dir < 0 ? -108 : 548;
      for (let k = 1; dir < 0 ? x > left : x < right; k++) {
        const h = hash01(k * dir);
        const gy = groundY(x);
        const wave = sway + Math.sin(S.t * 1.4 + h * 6.3) * 0.8;
        if (k % 5 === 3) {
          drawSmallFlower(x, gy, h, wave);
        } else {
          const sc = 0.68 + 0.22 * hash01(k * dir + 0.5);
          ctx.save();
          ctx.translate(x, gy + 0.5);
          ctx.scale(sc, sc);
          strokeStyle(P.ink, 1.12);
          ctx.beginPath();
          ctx.moveTo(0, 0);
          ctx.quadraticCurveTo(-2 + wave * 0.5, -5, -4.5 + wave, -9.2);
          ctx.moveTo(1.5, 0);
          ctx.quadraticCurveTo(2 + wave * 0.6, -6, 3.5 + wave, -10.5);
          if (h > 0.45) {
            ctx.moveTo(3, 0);
            ctx.quadraticCurveTo(5 + wave * 0.5, -4, 7.2 + wave * 0.8, -7.2);
          }
          ctx.stroke();
          ctx.restore();
        }
        x += dir * (40 + 46 * h);
      }
    }
  }
  function drawSmallFlower(x, gy, h, wave) {
    const height = 13 + 7 * h;
    const tipX = wave * 0.9 + (h - 0.5) * 4;
    const tipY = -height;
    ctx.save();
    ctx.translate(x, gy + 0.5);
    strokeStyle(P.ink, 1.1);
    ctx.beginPath();
    ctx.moveTo(0, 0);
    ctx.quadraticCurveTo(tipX * 0.2, tipY * 0.55, tipX, tipY);
    ctx.stroke();
    drawLeaf(tipX * 0.12, tipY * 0.4, h > 0.5 ? -0.5 : Math.PI + 0.5, 0.55);
    ctx.translate(tipX, tipY);
    ctx.fillStyle = h > 0.5 ? P.petalSmall : P.petalMain;
    strokeStyle(P.ink, 1.0);
    for (let i = 0; i < 5; i++) {
      ctx.save();
      ctx.rotate((i / 5) * Math.PI * 2 - Math.PI / 2 + h);
      ctx.beginPath();
      ctx.ellipse(4.1, 0, 2.6, 1.8, 0, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
      ctx.restore();
    }
    ctx.beginPath();
    ctx.arc(0, 0, 2.1, 0, Math.PI * 2);
    ctx.fillStyle = P.flowerCenter;
    ctx.fill();
    ctx.stroke();
    ctx.restore();
  }

  /* ------------------------------------------------- drawing: storybook tree -- */

  function drawTree() {
    if (TREE.branchTip.x + 14 < S.cam.visLeft) return;

    // drawn about TREE_X0, standing at TREE.x
    ctx.save();
    ctx.translate(TREE.x, TREE.baseY);
    ctx.rotate(S.treeSway);
    ctx.translate(-TREE_X0, -TREE.baseY);

    // 1. Trunk & organic curved perching branch
    ctx.beginPath();
    ctx.moveTo(71.5, TREE.baseY + 1);
    ctx.quadraticCurveTo(77, 178, 78, 128);
    ctx.lineTo(88, 128);
    ctx.quadraticCurveTo(88, 141, 90, 146);
    ctx.quadraticCurveTo(108, 141.5, 132.5, 134.5);
    ctx.quadraticCurveTo(134, 136, 132, 138.2);
    ctx.quadraticCurveTo(109, 146, 90, 154);
    ctx.quadraticCurveTo(90, 182, 95.5, TREE.baseY + 1);
    ctx.closePath();
    ctx.fillStyle = P.treeTrunk;
    ctx.fill();

    // Trunk & branch outline
    ctx.beginPath();
    ctx.moveTo(71.5, TREE.baseY);
    ctx.quadraticCurveTo(77, 178, 78, 128);
    ctx.moveTo(88, 128);
    ctx.quadraticCurveTo(88, 141, 90, 146);
    ctx.quadraticCurveTo(108, 141.5, 132.5, 134.5);
    ctx.moveTo(132, 138.2);
    ctx.quadraticCurveTo(109, 146, 90, 154);
    ctx.quadraticCurveTo(90, 182, 95.5, TREE.baseY);
    strokeStyle(P.ink, 1.5);
    ctx.stroke();

    // Tiny subtle twig fork + fine bark lines + little tree knot
    ctx.beginPath();
    ctx.moveTo(123, 138.2);
    ctx.quadraticCurveTo(125.5, 133, 129, 130.5);
    strokeStyle(P.ink, 1.15);
    ctx.stroke();

    ctx.beginPath();
    ctx.moveTo(82.5, 197);
    ctx.quadraticCurveTo(82, 178, 83.5, 162);
    strokeStyle(P.inkFine, 0.85);
    ctx.stroke();

    ctx.beginPath();
    ctx.ellipse(84.2, 173, 1.8, 3.0, 0.08, 0, Math.PI * 2);
    strokeStyle(P.inkFine, 0.85);
    ctx.stroke();

    // Two little leaves at branch tip
    drawLeaf(132.5, 135, -0.45, 0.95);
    drawLeaf(128.5, 130.8, -1.05, 0.78);

    // 2. Fluffy scalloped storybook canopy
    ctx.beginPath();
    ctx.moveTo(54, 130);
    ctx.bezierCurveTo(36, 128, 34, 104, 48, 97);
    ctx.bezierCurveTo(42, 81, 56, 65, 72, 68);
    ctx.bezierCurveTo(78, 55, 102, 56, 106, 71);
    ctx.bezierCurveTo(123, 71, 130, 89, 118, 102);
    ctx.bezierCurveTo(126, 116, 114, 133, 96, 130);
    ctx.bezierCurveTo(85, 135, 66, 135, 54, 130);
    ctx.closePath();
    ctx.fillStyle = P.treeCanopy;
    ctx.fill();
    strokeStyle(P.ink, 1.5);
    ctx.stroke();

    // Gentle interior hand-drawn foliage curls
    ctx.beginPath();
    ctx.moveTo(64, 91);
    ctx.quadraticCurveTo(72, 84, 81, 89);
    ctx.moveTo(88, 109);
    ctx.quadraticCurveTo(97, 103, 104, 109);
    ctx.moveTo(73, 114);
    ctx.quadraticCurveTo(64, 112, 60, 118);
    strokeStyle(P.inkFine, 0.92);
    ctx.stroke();

    ctx.restore();
  }

  function drawLeaf(x, y, angle, scale = 1) {
    ctx.save();
    ctx.translate(x, y);
    ctx.rotate(angle);
    ctx.scale(scale, scale);
    ctx.beginPath();
    ctx.moveTo(0, 0);
    ctx.quadraticCurveTo(4.5, -4, 9.5, 0);
    ctx.quadraticCurveTo(4.5, 4, 0, 0);
    ctx.closePath();
    ctx.fillStyle = P.leafFill;
    ctx.fill();
    strokeStyle(P.ink, 1.1);
    ctx.stroke();
    ctx.restore();
  }

  /* --------------------------------------------------- drawing: flowers -- */

  function drawFlowers() {
    for (const fl of FLOWERS) {
      ctx.save();
      ctx.translate(fl.x, fl.baseY);

      const bend = fl.angle * fl.height;
      const tipX = fl.lean + bend;
      const tipY = -fl.height + Math.abs(bend) * 0.14;
      const cpX = fl.lean * 0.35 + bend * 0.45;
      const cpY = -fl.height * 0.52;

      ctx.beginPath();
      ctx.moveTo(0, 0.5);
      ctx.quadraticCurveTo(cpX, cpY, tipX, tipY);
      strokeStyle(P.ink, 1.35);
      ctx.stroke();

      const lx1 = lerp(0, cpX, 0.62);
      const ly1 = lerp(0, cpY, 0.62);
      drawLeaf(lx1, ly1, -0.45 + fl.angle * 0.5, fl.main ? 0.9 : 0.7);
      if (fl.main) {
        const lx2 = lerp(0, cpX, 0.9);
        const ly2 = lerp(0, cpY, 0.9);
        drawLeaf(lx2, ly2, Math.PI + 0.5 + fl.angle * 0.5, 0.82);
      }

      ctx.translate(tipX, tipY);
      ctx.rotate(fl.angle * 0.9);

      ctx.fillStyle = fl.main ? P.petalMain : P.petalSmall;
      strokeStyle(P.ink, 1.2);
      for (let i = 0; i < fl.petals; i++) {
        const a = (i / fl.petals) * Math.PI * 2 - Math.PI / 2;
        ctx.save();
        ctx.rotate(a);
        ctx.beginPath();
        ctx.ellipse(
          fl.centerR + fl.petalLen * 0.44,
          0,
          fl.petalLen * 0.54,
          fl.petalW * 0.52,
          0,
          0,
          Math.PI * 2,
        );
        ctx.fill();
        ctx.stroke();
        ctx.restore();
      }

      ctx.beginPath();
      ctx.arc(0, 0, fl.centerR, 0, Math.PI * 2);
      ctx.fillStyle = P.flowerCenter;
      ctx.fill();
      strokeStyle(P.ink, 1.2);
      ctx.stroke();

      ctx.restore();
    }
  }

  /* -------------------------------------------------- drawing: birdhouse -- */

  function drawBirdhouse() {
    ctx.save();
    ctx.translate(HOUSE.x, HOUSE.baseY);
    ctx.rotate(S.houseWiggle * 0.022);
    ctx.translate(-HOUSE.x, -HOUSE.baseY);

    // 1. Post (matching piquito.net/privacy)
    ctx.beginPath();
    ctx.rect(
      HOUSE.x - 6,
      HOUSE.wallBottom,
      12,
      HOUSE.baseY - HOUSE.wallBottom + 1,
    );
    ctx.fillStyle = P.housePost;
    ctx.fill();
    ctx.beginPath();
    ctx.moveTo(HOUSE.x - 6, HOUSE.wallBottom);
    ctx.lineTo(HOUSE.x - 6, HOUSE.baseY);
    ctx.moveTo(HOUSE.x + 6, HOUSE.wallBottom);
    ctx.lineTo(HOUSE.x + 6, HOUSE.baseY);
    strokeStyle(P.ink, 1.5);
    ctx.stroke();

    // 2. Walls + clean gable wash
    ctx.beginPath();
    ctx.moveTo(HOUSE.wallLeft, HOUSE.wallTop);
    ctx.lineTo(HOUSE.x, HOUSE.roofPeakY + 4);
    ctx.lineTo(HOUSE.wallRight, HOUSE.wallTop);
    ctx.lineTo(HOUSE.wallRight, HOUSE.wallBottom);
    ctx.lineTo(HOUSE.wallLeft, HOUSE.wallBottom);
    ctx.closePath();
    ctx.fillStyle = P.houseWall;
    ctx.fill();

    // Open-top walls (exact piquito.net/privacy gesture)
    ctx.beginPath();
    ctx.moveTo(HOUSE.wallLeft, HOUSE.wallTop);
    ctx.lineTo(HOUSE.wallLeft, HOUSE.wallBottom);
    ctx.lineTo(HOUSE.wallRight, HOUSE.wallBottom);
    ctx.lineTo(HOUSE.wallRight, HOUSE.wallTop);
    strokeStyle(P.ink, 1.5);
    ctx.stroke();

    // Whisper-subtle board lines
    ctx.beginPath();
    ctx.moveTo(HOUSE.wallLeft + 15, HOUSE.wallTop + 14);
    ctx.lineTo(HOUSE.wallLeft + 15, HOUSE.wallBottom - 6);
    ctx.moveTo(HOUSE.wallRight - 15, HOUSE.wallTop + 14);
    ctx.lineTo(HOUSE.wallRight - 15, HOUSE.wallBottom - 6);
    strokeStyle(P.inkWood, 0.8);
    ctx.stroke();

    // 3. Overhanging gabled V-roof
    ctx.beginPath();
    ctx.moveTo(HOUSE.eaveLeft, HOUSE.eaveY);
    ctx.lineTo(HOUSE.x, HOUSE.roofPeakY);
    ctx.lineTo(HOUSE.eaveRight, HOUSE.eaveY);
    strokeStyle(P.ink, 1.65);
    ctx.stroke();

    // 4. Round dark entrance hole
    ctx.beginPath();
    ctx.arc(HOUSE.holeX, HOUSE.holeY, HOUSE.holeR, 0, Math.PI * 2);
    ctx.fillStyle = P.hole;
    ctx.fill();
    strokeStyle(P.ink, 1.5);
    ctx.stroke();

    // 5. Peeking budgie head poking right out of the round doorway!
    if (S.bird.state === "peek_out" && S.bird.peekDepth > 0.02) {
      drawPeekingBird(S.bird.peekDepth, S.bird.peekLook);
    }

    // 6. Perch peg positioned cleanly below the hole with clear headroom
    ctx.beginPath();
    ctx.moveTo(HOUSE.perchLeft, HOUSE.perchY);
    ctx.lineTo(HOUSE.perchRight, HOUSE.perchY);
    strokeStyle(P.ink, 2.2);
    ctx.stroke();

    ctx.restore();
  }

  function drawPeekingBird(depth, lookDir) {
    const b = S.bird;
    const face = lookDir >= 0 ? 1 : -1;
    ctx.save();
    // Clip lower rim cleanly to the inside of the entrance circle, open above/front
    ctx.beginPath();
    ctx.arc(HOUSE.holeX, HOUSE.holeY, HOUSE.holeR - 0.5, 0, Math.PI, false);
    ctx.lineTo(HOUSE.holeX - HOUSE.holeR - 18, HOUSE.holeY);
    ctx.lineTo(HOUSE.holeX - HOUSE.holeR - 18, HOUSE.holeY - 28);
    ctx.lineTo(HOUSE.holeX + HOUSE.holeR + 18, HOUSE.holeY - 28);
    ctx.lineTo(HOUSE.holeX + HOUSE.holeR + 18, HOUSE.holeY);
    ctx.closePath();
    ctx.clip();

    const rise = lerp(13, -1.6, depth);
    ctx.translate(HOUSE.holeX + face * 2.2, HOUSE.holeY + 2 + rise);
    ctx.scale(face * 0.92, 0.92);

    // Plump budgie head poking out
    ctx.beginPath();
    ctx.arc(0, 2, 10.2, 0, Math.PI * 2);
    ctx.fillStyle = P.birdBody;
    ctx.fill();
    strokeStyle(P.heroInk, 1.38);
    ctx.stroke();

    // Orange beak poking proudly past the rim!
    drawBeakAt(9.4, -0.4, b.beakOpen);

    // Bright blinking eye
    if (b.blinkDur > 0) {
      ctx.beginPath();
      ctx.arc(3.8, -1.2, 1.9, 0.15 * Math.PI, 0.85 * Math.PI);
      strokeStyle(P.heroInk, 1.3);
      ctx.stroke();
    } else {
      ctx.beginPath();
      ctx.arc(3.8, -1.2, 1.85, 0, Math.PI * 2);
      ctx.fillStyle = P.heroInk;
      ctx.fill();
      ctx.beginPath();
      ctx.arc(4.35, -1.8, 0.55, 0, Math.PI * 2);
      ctx.fillStyle = P.surface;
      ctx.fill();
    }

    // Cheek spot
    ctx.beginPath();
    ctx.ellipse(6.2, 5.2, 1.75, 1.4, 0, 0, Math.PI * 2);
    ctx.fillStyle = P.plumePress;
    ctx.fill();

    ctx.restore();
  }

  /* -------------------------------------------------- drawing: flight trail -- */

  function drawFlightTrail() {
    if (S.staticTrail && isCalmNow()) {
      // from under the branch tip, wherever placeTree() has the tree
      const d = TREE.x - TREE_X0;
      ctx.save();
      ctx.beginPath();
      ctx.moveTo(126 + d, 174);
      ctx.bezierCurveTo(164 + d * 0.6, 174, 198, 152, 212, 128);
      ctx.bezierCurveTo(226, 104, 214, 78, 194, 82);
      ctx.bezierCurveTo(175, 86, 176, 114, 200, 124);
      ctx.bezierCurveTo(228, 136, 258, 138, 280, 136);
      strokeStyle(P.trail, 1.45);
      ctx.setLineDash([5, 7]);
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.restore();
      return;
    }

    if (!S.trails.length) return;

    // Render crisp piquito.net [5, 7] dashed curves per independent flight stroke
    ctx.save();
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.lineWidth = 1.45;
    ctx.setLineDash([5, 7]);

    for (const stroke of S.trails) {
      const n = stroke.length;
      if (n < 3) continue;
      const bands = 4;
      for (let b = 0; b < bands; b++) {
        const i0 = Math.floor((b / bands) * (n - 1));
        const i1 = Math.min(n - 1, Math.ceil(((b + 1) / bands) * (n - 1)));
        if (i1 <= i0) continue;
        const midPt = stroke[Math.floor((i0 + i1) * 0.5)];
        const age = S.t - midPt.born;
        const alpha = clamp(1 - age / 3.2, 0, 1) * 0.6;
        if (alpha <= 0.02) continue;

        ctx.strokeStyle = rgbaHex(P.inkMuted, alpha);
        ctx.beginPath();
        ctx.moveTo(stroke[i0].x, stroke[i0].y);
        for (let i = i0 + 1; i <= i1; i++) {
          ctx.lineTo(stroke[i].x, stroke[i].y);
        }
        ctx.stroke();
      }
    }
    ctx.setLineDash([]);
    ctx.restore();
  }

  /* ------------------------------------------------------ drawing: the bug -- */

  function drawBug() {
    const bug = S.bug;

    for (let i = 0; i < bug.history.length; i++) {
      const pt = bug.history[i];
      const alpha = clamp(1 - (S.t - pt.born) / 0.85, 0, 1) * 0.36;
      if (alpha <= 0.01) continue;
      ctx.beginPath();
      ctx.arc(pt.x, pt.y, 0.95, 0, Math.PI * 2);
      ctx.fillStyle = rgbaHex(P.inkMuted, alpha);
      ctx.fill();
    }

    const dir = bug.vx >= 0 ? 1 : -1;
    const tilt = clamp(bug.vy * 0.008, -0.35, 0.35);
    const wFlap = Math.sin(bug.wingPhase);

    ctx.save();
    ctx.translate(bug.x, bug.y);
    ctx.scale(dir, 1);
    ctx.rotate(tilt);

    if (P.isDark) {
      // Soft pulsing warm firefly aura behind tail
      const gPulse = 0.62 + 0.38 * Math.sin(bug.glowPhase);
      const grad = ctx.createRadialGradient(
        -3.5,
        0.5,
        0.5,
        -3.5,
        0.5,
        13 * gPulse,
      );
      grad.addColorStop(0, rgbaHex(P.beak, 0.65 * gPulse));
      grad.addColorStop(1, rgbaHex(P.beak, 0));
      ctx.beginPath();
      ctx.arc(-3.5, 0.5, 13 * gPulse, 0, Math.PI * 2);
      ctx.fillStyle = grad;
      ctx.fill();
    }

    // Back fluttering wing
    ctx.save();
    ctx.translate(-0.5, -2.5);
    ctx.rotate(-0.4 + wFlap * 0.55);
    ctx.beginPath();
    ctx.ellipse(0, -3.2, 2.2, 3.6, 0, 0, Math.PI * 2);
    ctx.fillStyle = P.bugWing;
    ctx.fill();
    strokeStyle(P.ink, 0.95);
    ctx.stroke();
    ctx.restore();

    // Little oval body
    ctx.beginPath();
    ctx.ellipse(0, 0, 4.6, 3.2, 0, 0, Math.PI * 2);
    ctx.fillStyle = P.bugBody;
    ctx.fill();
    strokeStyle(P.ink, 1.15);
    ctx.stroke();

    if (!P.isDark) {
      ctx.beginPath();
      ctx.moveTo(-1.3, -2.8);
      ctx.lineTo(-1.3, 2.8);
      ctx.moveTo(1.2, -2.7);
      ctx.lineTo(1.2, 2.7);
      strokeStyle(P.ink, 1.0);
      ctx.stroke();
    } else {
      const gPulse = 0.72 + 0.28 * Math.sin(bug.glowPhase);
      ctx.beginPath();
      ctx.arc(-3.0, 0.3, 1.85, 0, Math.PI * 2);
      ctx.fillStyle = rgbaHex(P.beak, gPulse);
      ctx.fill();
    }

    // Front fluttering wing
    ctx.save();
    ctx.translate(0.8, -2.4);
    ctx.rotate(0.25 - wFlap * 0.62);
    ctx.beginPath();
    ctx.ellipse(0, -3.4, 2.1, 3.7, 0, 0, Math.PI * 2);
    ctx.fillStyle = P.bugWing;
    ctx.fill();
    strokeStyle(P.ink, 0.95);
    ctx.stroke();
    ctx.restore();

    // Tiny antenna
    ctx.beginPath();
    ctx.moveTo(3.8, -1.6);
    ctx.quadraticCurveTo(5.6, -4.4, 6.8, -3.6);
    strokeStyle(P.ink, 0.9);
    ctx.stroke();

    ctx.restore();
  }

  /* --------------------------------------------------- drawing: Piquito! -- */

  function drawBeakAt(x, y, openAmt) {
    ctx.save();
    ctx.translate(x, y);
    if (openAmt > 0.04) {
      ctx.save();
      ctx.rotate(openAmt * 0.36);
      ctx.beginPath();
      ctx.moveTo(0, 3.2);
      ctx.quadraticCurveTo(2.8, 3.6, 3.4, 5.2);
      ctx.quadraticCurveTo(1.6, 5.8, 0, 5.1);
      ctx.closePath();
      ctx.fillStyle = P.beak;
      ctx.fill();
      strokeStyle(P.heroInk, 1.05);
      ctx.stroke();
      ctx.restore();
    }
    ctx.rotate(-openAmt * 0.24);
    ctx.beginPath();
    ctx.moveTo(0, 0);
    ctx.bezierCurveTo(4, 0, 5.6, 3, 4.2, 6.6);
    ctx.bezierCurveTo(3.2, 5.6, 1.6, 5, 0.2, 5.4);
    ctx.closePath();
    ctx.fillStyle = P.beak;
    ctx.fill();
    strokeStyle(P.heroInk, 1.15);
    ctx.stroke();
    ctx.restore();
  }

  function drawBird() {
    const b = S.bird;
    if (b.state === "peek_in" || b.state === "peek_out") return;

    const flying = b.state === "fly";
    const breathe = flying ? 0 : Math.sin(S.t * 1.9) * 0.55;

    ctx.save();

    let houseScale = 1;
    if (b.state === "peek_enter") {
      houseScale = lerp(1, 0.45, smoothstep(b.stateAge / b.stateDur));
    } else if (b.state === "peek_exit") {
      houseScale = lerp(0.45, 1, smoothstep(b.stateAge / b.stateDur));
    }

    if ((b.perch === "perch" || b.perch === "roof") && !flying) {
      ctx.translate(HOUSE.x, HOUSE.baseY);
      ctx.rotate(S.houseWiggle * 0.022);
      ctx.translate(-HOUSE.x, -HOUSE.baseY);
    } else if (b.perch === "branch" && !flying) {
      ctx.translate(TREE.x, TREE.baseY);
      ctx.rotate(S.treeSway);
      ctx.translate(-TREE.x, -TREE.baseY);
    }

    ctx.translate(b.x, b.y + b.hopY);
    ctx.scale(b.facing * BIRD_SCALE * houseScale, BIRD_SCALE * houseScale);

    if (flying) {
      ctx.rotate(b.pitch);
      ctx.translate(-57, -36);
      drawBirdGeometry({ flying: true, flap: b.wingFlap });
    } else {
      ctx.scale(b.squashX, b.squashY);

      // Standing legs & dainty 2-toe perch feet (clearly legible)
      const legLift = b.hopY < -2 ? clamp(-b.hopY * 0.25, 0, 3.2) : 0;
      strokeStyle(P.heroInk, 1.3);
      ctx.beginPath();
      // Back leg
      ctx.moveTo(-2.8, -11.5);
      ctx.lineTo(-4.0, -legLift);
      ctx.moveTo(-6.5, -legLift);
      ctx.lineTo(-0.8, -legLift);
      // Front leg
      ctx.moveTo(3.0, -11.0);
      ctx.lineTo(3.4, -legLift);
      ctx.moveTo(0.8, -legLift);
      ctx.lineTo(6.8, -legLift);
      ctx.stroke();

      // Perky upright budgie posture pivoting cleanly over feet
      ctx.translate(0, -10.5 + breathe);
      ctx.rotate(-0.34 + b.pitch);
      ctx.translate(-57, -47);
      drawBirdGeometry({ flying: false, flap: 0 });
    }

    ctx.restore();

    // Peck impact motion ticks
    for (const tk of b.peckTicks) {
      const alpha = clamp(1 - tk.age / 0.28, 0, 1);
      const spread = 2 + tk.age * 24;
      ctx.save();
      ctx.translate(tk.x, tk.y);
      strokeStyle(rgbaHex(P.heroInk, alpha * 0.78), 1.15);
      for (const ang of [-2.4, -1.7, -1.0]) {
        ctx.beginPath();
        ctx.moveTo(
          Math.cos(ang) * (spread * 0.6),
          Math.sin(ang) * (spread * 0.6),
        );
        ctx.lineTo(
          Math.cos(ang) * (spread + 4.2),
          Math.sin(ang) * (spread + 4.2),
        );
        ctx.stroke();
      }
      ctx.restore();
    }
  }

  function drawBirdGeometry({ flying, flap }) {
    const b = S.bird;

    // 1. Long budgie tail (exact piquito.net silhouette; tilted cleanly above the
    //    ground/perch when resting)
    ctx.save();
    ctx.translate(39, 42);
    ctx.rotate(flying ? -0.02 : 0.28 + b.tailWag);
    ctx.translate(-39, -42);
    ctx.beginPath();
    ctx.moveTo(39, 40);
    ctx.lineTo(12, 50.5);
    ctx.bezierCurveTo(12.5, 53, 14.5, 54.5, 17, 54);
    ctx.lineTo(40, 45);
    ctx.closePath();
    ctx.fillStyle = P.birdBody;
    ctx.fill();
    strokeStyle(P.heroInk, 1.35);
    ctx.stroke();

    ctx.beginPath();
    ctx.moveTo(38.5, 42.8);
    ctx.lineTo(15, 52.2);
    strokeStyle(P.heroInkFine, 0.95);
    ctx.stroke();
    ctx.restore();

    // 2. Tucked flight feet
    if (flying) {
      ctx.beginPath();
      ctx.moveTo(55.5, 49);
      ctx.lineTo(53.5, 52.6);
      ctx.moveTo(60, 49.4);
      ctx.lineTo(59, 53);
      strokeStyle(P.heroInk, 1.15);
      ctx.stroke();
    }

    // 3. Plump body & round head (exact piquito.net paths)
    ctx.beginPath();
    ctx.moveTo(76, 27);
    ctx.bezierCurveTo(76, 20.5, 71.5, 16, 66, 16);
    ctx.bezierCurveTo(60.5, 16, 56.5, 19.5, 56, 24.5);
    ctx.bezierCurveTo(50, 27, 43, 32, 37.5, 38);
    ctx.bezierCurveTo(36, 41, 37, 44, 40, 45.5);
    ctx.bezierCurveTo(48, 50.5, 62, 50.5, 69, 43.5);
    ctx.bezierCurveTo(74, 39, 76, 33.5, 76, 27);
    ctx.closePath();
    ctx.fillStyle = P.birdBody;
    ctx.fill();
    strokeStyle(P.heroInk, 1.35);
    ctx.stroke();

    // 4. Scalloped wing
    if (flying) {
      const f = clamp(flap, -1, 1);
      const k = (f + 1) * 0.5;
      const tipX = lerp(47, 40.5, k);
      const tipY = lerp(55.5, 4.5, k);
      const c1x = lerp(58, 58.5, k);
      const c1y = lerp(42, 16, k);
      const c2x = lerp(52, 51, k);
      const c2y = lerp(52, 8.5, k);

      const s1x = 44;
      const s1y = lerp(50.5, 11.5, k);
      const s2x = lerp(48.5, 48, k);
      const s2y = lerp(44.5, 18, k);
      const s3x = lerp(52.5, 52, k);
      const s3y = lerp(38, 24, k);
      const endX = 55;
      const endY = lerp(32.5, 29.5, k);
      const scOff = f >= 0 ? -2.2 : 2.2;

      ctx.beginPath();
      ctx.moveTo(61.5, 25);
      ctx.bezierCurveTo(c1x, c1y, c2x, c2y, tipX, tipY);
      ctx.quadraticCurveTo(
        tipX - 0.5,
        (tipY + s1y) * 0.5 - scOff * 0.5,
        s1x,
        s1y,
      );
      ctx.quadraticCurveTo(s1x, (s1y + s2y) * 0.5 - scOff * 0.4, s2x, s2y);
      ctx.quadraticCurveTo(
        s2x + 0.5,
        (s2y + s3y) * 0.5 - scOff * 0.3,
        s3x,
        s3y,
      );
      ctx.quadraticCurveTo(s3x + 0.5, (s3y + endY) * 0.5, endX, endY);
      ctx.fillStyle = P.birdWing;
      ctx.fill();
      strokeStyle(P.heroInk, 1.35);
      ctx.stroke();

      ctx.beginPath();
      ctx.moveTo(lerp(50, 46, k), lerp(48, 9, k));
      ctx.bezierCurveTo(
        lerp(53, 50, k),
        lerp(42, 11.5, k),
        lerp(55.5, 54, k),
        lerp(36, 15, k),
        lerp(57, 56.5, k),
        lerp(31, 19, k),
      );
      strokeStyle(P.heroInkFine, 0.95);
      ctx.stroke();
    } else {
      const flutter = Math.sin(S.t * 36) * b.wingFlutter * 0.28;
      ctx.save();
      ctx.translate(60, 29);
      ctx.rotate(-flutter);
      ctx.translate(-60, -29);
      ctx.beginPath();
      ctx.moveTo(61.5, 29);
      ctx.bezierCurveTo(54, 29.5, 45.5, 34, 41, 41);
      ctx.quadraticCurveTo(44.5, 43.2, 47.5, 41.2);
      ctx.quadraticCurveTo(51, 43.4, 54, 40.4);
      ctx.quadraticCurveTo(57.8, 41.6, 60.5, 37.5);
      ctx.fillStyle = P.birdWing;
      ctx.fill();
      strokeStyle(P.heroInk, 1.3);
      ctx.stroke();

      ctx.beginPath();
      ctx.moveTo(45.5, 38.6);
      ctx.quadraticCurveTo(51, 35.5, 57, 33.2);
      strokeStyle(P.heroInkFine, 0.9);
      ctx.stroke();
      ctx.restore();
    }

    // 5. Head expression (counter-rotates slightly in perched posture so head stays level!)
    ctx.save();
    ctx.translate(66, 26);
    ctx.rotate(flying ? 0 : 0.16 + b.headTilt);
    ctx.translate(-66, -26);

    drawBeakAt(76, 26, b.beakOpen);

    const ex = 69.8 + (flying ? 0 : b.gazeX * 1.1);
    const ey = 24.6 + (flying ? 0 : b.gazeY * 0.9);
    if (b.blinkDur > 0) {
      ctx.beginPath();
      ctx.arc(ex, ey + 0.4, 1.9, 0.12 * Math.PI, 0.88 * Math.PI);
      strokeStyle(P.heroInk, 1.25);
      ctx.stroke();
    } else {
      ctx.beginPath();
      ctx.arc(ex, ey, 1.8, 0, Math.PI * 2);
      ctx.fillStyle = P.heroInk;
      ctx.fill();
      ctx.beginPath();
      ctx.arc(ex + 0.5, ey - 0.6, 0.52, 0, Math.PI * 2);
      ctx.fillStyle = P.surface;
      ctx.fill();
    }

    ctx.beginPath();
    ctx.ellipse(72.6, 33.4, 1.75, 1.4, 0, 0, Math.PI * 2);
    ctx.fillStyle = P.plumePress;
    ctx.fill();

    ctx.restore();
  }

  /* -------------------------------------------- drawing: chirp waveform & FX -- */

  function drawChirpBubble() {
    const cb = S.chirpBubble;
    if (!cb) return;
    const u = clamp(cb.age / cb.dur, 0, 1);
    const pop = easeOutBack(clamp(u / 0.16, 0, 1));
    const fade = u > 0.72 ? 1 - smoothstep((u - 0.72) / 0.28) : 1;
    const rise = u * 9;

    const bx = clamp(cb.x, S.cam.actLeft + 26, S.cam.actRight - 26);
    const by = clamp(cb.y - rise, S.cam.visTop + 20, 178);

    ctx.save();
    ctx.globalAlpha = fade;
    ctx.translate(bx, by);
    ctx.scale(pop, pop);

    const bw = 29;
    const bh = 18;
    const r = 7;
    ctx.beginPath();
    ctx.moveTo(-bw * 0.5 + r, -bh * 0.5);
    ctx.lineTo(bw * 0.5 - r, -bh * 0.5);
    ctx.quadraticCurveTo(bw * 0.5, -bh * 0.5, bw * 0.5, -bh * 0.5 + r);
    ctx.lineTo(bw * 0.5, bh * 0.5 - r);
    ctx.quadraticCurveTo(bw * 0.5, bh * 0.5, bw * 0.5 - r, bh * 0.5);
    if (cb.dir < 0) {
      ctx.lineTo(7, bh * 0.5);
      ctx.lineTo(10, bh * 0.5 + 4.2);
      ctx.lineTo(3, bh * 0.5);
    } else {
      ctx.lineTo(-3, bh * 0.5);
      ctx.lineTo(-10, bh * 0.5 + 4.2);
      ctx.lineTo(-7, bh * 0.5);
    }
    ctx.lineTo(-bw * 0.5 + r, bh * 0.5);
    ctx.quadraticCurveTo(-bw * 0.5, bh * 0.5, -bw * 0.5, bh * 0.5 - r);
    ctx.lineTo(-bw * 0.5, -bh * 0.5 + r);
    ctx.quadraticCurveTo(-bw * 0.5, -bh * 0.5, -bw * 0.5 + r, -bh * 0.5);
    ctx.closePath();
    ctx.fillStyle = P.bubbleFill;
    ctx.fill();
    strokeStyle(P.heroInk, 1.25);
    ctx.stroke();

    // Piquito's iconic 4 waveform bars + orange beak dot dancing inside!
    const baseH = [4.2, 7.6, 10.2, 6.2];
    for (let i = 0; i < 4; i++) {
      const wave =
        0.55 + 0.45 * Math.abs(Math.sin(cb.age * 11 + i * 1.35 + cb.seed));
      const h = baseH[i] * wave;
      const x = -8.5 + i * 4.4;
      ctx.beginPath();
      ctx.moveTo(x, -h * 0.5);
      ctx.lineTo(x, h * 0.5);
      strokeStyle(P.heroInk, 1.9);
      ctx.stroke();
    }
    ctx.fillStyle = P.beak;
    ctx.fillRect(8.1, -1.4, 2.8, 2.8);

    ctx.restore();
  }

  function drawParticles() {
    for (const lf of S.leaves) {
      const alpha =
        lf.age > lf.dur - 0.8 ? clamp((lf.dur - lf.age) / 0.8, 0, 1) : 1;
      ctx.save();
      ctx.globalAlpha = alpha;
      drawLeaf(lf.x, lf.y, lf.rot, lf.size / 7.5);
      ctx.restore();
    }

    for (const pl of S.pollen) {
      const alpha = clamp(1 - pl.age / pl.dur, 0, 1) * 0.85;
      ctx.beginPath();
      ctx.arc(pl.x, pl.y, pl.r, 0, Math.PI * 2);
      ctx.fillStyle = rgbaHex(P.beak, alpha);
      ctx.fill();
    }

    for (const rp of S.ripples) {
      const u = clamp(rp.age / rp.dur, 0, 1);
      const alpha = (1 - u) * 0.45;
      ctx.beginPath();
      ctx.arc(rp.x, rp.y, 6 + easeOutCubic(u) * 20, 0, Math.PI * 2);
      strokeStyle(rgbaHex(P.inkMuted, alpha), 1.15);
      ctx.stroke();
    }
  }

  /* --------------------------------------------------------------- render -- */

  function draw() {
    const w = canvas.width;
    const h = canvas.height;
    if (w < 2 || h < 2) return;

    computeCamera(w, h);

    ctx.save();
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.fillStyle = P.surface;
    ctx.fillRect(0, 0, w, h);

    ctx.translate(S.cam.ox, S.cam.oy);
    ctx.scale(S.cam.scale, S.cam.scale);

    drawSkyElements();
    drawMeadow();
    drawTree();
    drawFlightTrail();
    drawFlowers();
    drawBirdhouse();
    drawBird();
    drawBug();
    drawParticles();
    drawChirpBubble();

    ctx.restore();
  }

  /* ------------------------------------------------------------ animation -- */

  let shown = false;
  let running = false;
  let rafId = 0;
  let lastNow = 0;

  function tick(now) {
    if (!shown) {
      running = false;
      return;
    }
    const dt = Math.min(0.05, Math.max(0.001, (now - lastNow) / 1000));
    lastNow = now;

    if (!isCalmNow()) update(dt);
    draw();

    if (!isCalmNow()) {
      rafId = requestAnimationFrame(tick);
    } else {
      running = false;
    }
  }

  function wake() {
    if (!shown) return;
    if (isCalmNow()) {
      draw();
      return;
    }
    if (running) return;
    running = true;
    lastNow = performance.now();
    rafId = requestAnimationFrame(tick);
  }

  function resize() {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    // The canvas's own box: its stage's in the app, which lays it over the
    // stage, and the head band's on piquito.net's About
    const w = Math.max(1, Math.round(canvas.clientWidth * dpr));
    const h = Math.max(1, Math.round(canvas.clientHeight * dpr));
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    const c = canvas.getBoundingClientRect();
    const st = stage.getBoundingClientRect();
    S.frame =
      st.width < c.width - 1 || st.height < c.height - 1
        ? {
            x: (st.left - c.left) * dpr,
            y: (st.top - c.top) * dpr,
            w: st.width * dpr,
            h: st.height * dpr,
          }
        : null;
    draw();
  }

  const ro = new ResizeObserver(resize);

  function refreshTheme() {
    P = buildPalette(isDarkNow());
    draw();
  }
  const themeObs = new MutationObserver(refreshTheme);
  themeObs.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ["data-theme"],
  });
  darkMedia.addEventListener("change", refreshTheme);
  calmMedia.addEventListener("change", () => {
    if (isCalmNow()) {
      settleRestingScene();
      draw();
    } else {
      wake();
    }
  });

  function settleRestingScene() {
    const b = S.bird;
    b.perch = "perch";
    b.x = PERCHES.perch.x;
    b.y = PERCHES.perch.y;
    b.facing = PERCHES.perch.facing;
    b.pitch = 0;
    b.hopY = 0;
    b.squashX = 1;
    b.squashY = 1;
    b.beakOpen = 0;
    b.state = "idle";
    b.stateAge = 0;
    b.actionsDone = 1;
    b.nextActionTimer = randRange(3.2, 4.8);
    b.flight = null;
    b.hop = null;
    b.queuedAction = null;
    b.peekDepth = 0;
    S.chirpBubble = null;
    S.trails = [];
    S.staticTrail = true;
    S.bug.x = 212;
    S.bug.y = 156;
    S.bug.history = [];
  }

  /* ---------------------------------------------------------- interaction -- */

  function handleTap(worldX, worldY) {
    if (isCalmNow()) return;
    const b = S.bird;
    b.introDone = true;
    // Give the user's interaction room to breathe before the next autonomous beat
    b.nextActionTimer = Math.max(b.nextActionTimer, randRange(5.5, 8.5));
    spawnRipple(worldX, worldY);

    const birdDist = Math.hypot(worldX - b.x, worldY - (b.y - 16));
    if (birdDist < 34 && b.state !== "peek_in") {
      chirpAsked();
      return;
    }

    if (Math.hypot(worldX - S.bug.x, worldY - S.bug.y) < 24) {
      spookBug(worldX, worldY);
      return;
    }

    if (
      worldX >= HOUSE.eaveLeft &&
      worldX <= HOUSE.eaveRight &&
      worldY >= HOUSE.roofPeakY - 6 &&
      worldY <= HOUSE.wallBottom + 10
    ) {
      S.houseVel += 4.2;
      if (b.state === "peek_in") {
        b.stateAge = b.stateDur;
      } else if (b.perch === "perch" && b.state === "idle") {
        startPeekHouse();
      } else if (b.state !== "fly") {
        startFlightTo(worldY < HOUSE.wallTop ? "roof" : "perch", {
          forceLoop: true,
        });
      }
      return;
    }

    for (const fl of FLOWERS) {
      const fx = fl.x + fl.lean;
      const fy = fl.baseY - fl.height;
      if (Math.hypot(worldX - fx, worldY - fy) < 28) {
        fl.vel += 3.0;
        spawnPollen(fx, fy, 4);
        S.bug.targetX = fx;
        S.bug.targetY = fy - 12;
        S.bug.holdTimer = 2.0;
        if (b.state === "idle") startPeckFlower();
        return;
      }
    }

    if (
      worldX >= TREE.x - 44 &&
      worldX <= TREE.x + 58 &&
      worldY >= 54 &&
      worldY <= TREE.baseY
    ) {
      S.treeVel += 0.9;
      spawnLeaves(3, TREE.x + 12, 92);
      if (
        b.state === "idle" &&
        b.perch !== "branch" &&
        availablePerches().includes("branch")
      ) {
        startFlightTo("branch", { forceLoop: rand() < 0.5 });
      }
      return;
    }

    const skyY = 44 - S.cam.skyLift;
    if (Math.hypot(worldX - 196, worldY - skyY) < 28) {
      S.sunPulse = 1;
      triggerBreeze();
      return;
    }

    if (b.state === "idle" || b.state === "chirp") {
      const perches = availablePerches();
      let best = perches[0];
      let bestD = Infinity;
      for (const k of perches) {
        const d = Math.hypot(PERCHES[k].x - worldX, PERCHES[k].y - worldY);
        if (d < bestD) {
          bestD = d;
          best = k;
        }
      }
      if (best === b.perch) {
        chirpAsked();
      } else {
        startFlightTo(best, { forceLoop: rand() < 0.55 });
      }
    }
  }

  function onPointerMove(e) {
    if (e.pointerType !== "mouse" || isCalmNow()) return;
    S.pointer.active = true;
    const pt = screenToWorld(e.clientX, e.clientY);
    S.pointer.x = pt.x;
    S.pointer.y = pt.y;
  }
  function onPointerLeave() {
    S.pointer.active = false;
  }
  function onPointerDown(e) {
    if (e.button !== 0) return;
    const pt = screenToWorld(e.clientX, e.clientY);
    handleTap(pt.x, pt.y);
    wake();
  }
  function onKeyDown(e) {
    if (isCalmNow()) return;
    const perches = availablePerches();
    let used = true;
    if (e.key === "Enter" || e.key === " ") {
      chirpAsked();
    } else if (e.key === "ArrowLeft" && perches.includes("branch")) {
      startFlightTo("branch");
    } else if (e.key === "ArrowRight") {
      startFlightTo("perch");
    } else if (e.key === "ArrowUp") {
      startFlightTo("roof", { forceLoop: true });
    } else if (e.key === "ArrowDown" && perches.includes("ground")) {
      startFlightTo("ground");
    } else if (e.key === "Home") {
      startFlightTo("perch", { forceLoop: true });
    } else {
      used = false;
    }
    if (used) {
      e.preventDefault();
      S.bird.introDone = true;
      wake();
    }
  }

  canvas.addEventListener("pointerdown", onPointerDown);
  canvas.addEventListener("keydown", onKeyDown);

  /* ------------------------------------------------------------ public API -- */

  return {
    show() {
      shown = true;
      ro.observe(stage);
      ro.observe(canvas);
      addEventListener("pointermove", onPointerMove, { passive: true });
      document.documentElement.addEventListener("pointerleave", onPointerLeave);
      resize();
      if (isCalmNow()) {
        settleRestingScene();
      }
      draw();
      wake();
    },

    hide() {
      shown = false;
      running = false;
      cancelAnimationFrame(rafId);
      ro.disconnect();
      removeEventListener("pointermove", onPointerMove);
      document.documentElement.removeEventListener(
        "pointerleave",
        onPointerLeave,
      );
      settleRestingScene();
      draw();
    },

    /* Workbench / testing helpers */
    setTheme(mode) {
      themeOverride = mode;
      refreshTheme();
    },
    setReducedMotion(val) {
      calmOverride = val;
      if (isCalmNow()) {
        running = false;
        cancelAnimationFrame(rafId);
        settleRestingScene();
        draw();
      } else {
        wake();
      }
    },
    trigger(action) {
      if (isCalmNow()) return;
      S.bird.introDone = true;
      if (action === "intro") {
        S.trails = [];
        startFlightTo("perch", { forceLoop: true, fromLeft: true });
      } else if (action === "fly_branch") {
        startFlightTo("branch", { forceLoop: true });
      } else if (action === "fly_roof") {
        startFlightTo("roof", { forceLoop: true });
      } else if (action === "fly_ground") {
        startFlightTo("ground", { forceLoop: false });
      } else if (action === "fly_perch") {
        startFlightTo("perch", { forceLoop: true });
      } else if (action === "peek") {
        startPeekHouse();
      } else if (action === "peck") {
        startPeckFlower();
      } else if (action === "chirp") {
        triggerChirp();
      } else if (action === "breeze") {
        triggerBreeze();
      } else if (action === "bug") {
        S.bug.targetX = S.bird.x + S.bird.facing * 26;
        S.bug.targetY = S.bird.y - 20;
        S.bug.holdTimer = 0.4;
      }
      wake();
    },
    step(seconds, stepDt = 1 / 60) {
      let rem = seconds;
      while (rem > 0) {
        const dt = Math.min(stepDt, rem);
        update(dt);
        rem -= dt;
      }
      draw();
    },
    getState() {
      return {
        birdState: S.bird.state,
        perch: S.bird.perch,
        t: S.t,
      };
    },
  };
}
