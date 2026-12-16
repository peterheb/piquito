#!/usr/bin/env node
/* The desktop's About scene (ui/mascot.js) run in Chromium at GardenTest's
   seeds, stage sizes, taps and times: each job's states as JSON, for
   app/src/test/resources/garden.json, which GardenTest holds the Android
   port (app/.../ui/Mascot.kt, Garden) to; and, given a folder, each job's
   last frame there as a PNG, to set beside the port's (GardenTest writes
   them to app/build/shots/garden-*.png). Run again after a change to
   mascot.js:

     NODE_PATH=/path/to/node_modules node android/garden.js > android/app/src/test/resources/garden.json
     NODE_PATH=/path/to/node_modules node android/garden.js /tmp/garden > /dev/null

   Needs playwright-core and its Chromium. A job's ops, in order: ["step",
   seconds] (mascot.js's step(), in its steps of 1/60 s), ["tap", x, y] (a
   click at the canvas's pixel x, y), ["calm"] (Reduce Motion on) and
   ["state"] (getState(), with the bird's place and the random numbers'
   state, which the port's getState() has too). */
"use strict";
const fs = require("fs");
const path = require("path");
const { chromium } = require("playwright-core");

const root = path.dirname(__dirname);
const frames = process.argv[2];

// 1080 x 1200 is About's stage over the words on a phone, its aspect 0.9
// (the narrow camera, the tree stepped right); 1600 x 900 one beside them
// on a phone on its side, 1.78 (the wide camera). The taps' pixels are
// where the scene puts, at 1080 x 1200: the birdhouse's roof (340, 80), the
// bird home (303, 145.5) and on the meadow (150, 194.2), the tree's canopy
// (93, 100), the sun (196, 1.9) and the daisy (192, 178).
const each = (n, dt) =>
  Array.from({ length: n }, () => [["step", dt], ["state"]]).flat();
const jobs = [];
for (const seed of [1, 7, 99])
  for (const [w, h] of [
    [1080, 1200],
    [1600, 900],
  ])
    jobs.push({
      name: `story-${seed}-${w}x${h}`,
      seed,
      w,
      h,
      ops: each(60, 1),
    });
jobs.push({
  name: "taps-7",
  seed: 7,
  w: 1080,
  h: 1200,
  ops: [
    ["step", 3.5],
    ["tap", 940.7, 557.5],
    ...each(8, 0.5),
    ["step", 6],
    ["tap", 352.8, 910.9],
    ...each(4, 0.25),
    ["tap", 176.4, 619.4],
    ...each(4, 0.5),
    ["tap", 495.1, 315.8],
    ...each(4, 0.5),
    ["tap", 482.8, 860.8],
    ...each(8, 0.5),
  ],
});
for (const dark of [false, true]) {
  const theme = dark ? "dark" : "light";
  const frame = (name, w, h, ops) =>
    jobs.push({
      name: `${name}-${theme}`,
      seed: 7,
      w,
      h,
      dark,
      ops: [...ops, ["state"]],
    });
  frame("start", 1080, 1200, []);
  frame("flight", 1080, 1200, [["step", 1.8]]);
  frame("peck", 1080, 1200, [["step", 10.8]]);
  frame("peek", 1080, 1200, [
    ["step", 3.5],
    ["tap", 940.7, 557.5],
    ["step", 2.6],
  ]);
  frame("chirp", 1080, 1200, [
    ["step", 12],
    ["tap", 352.8, 910.9],
    ["step", 0.35],
  ]);
  frame("still", 1080, 1200, [["calm"]]);
  frame("flight-land", 1600, 900, [["step", 1.8]]);
  frame("still-land", 1600, 900, [["calm"]]);
}

// A canvas larger than its stage, as About lays the stage beside the words
// (Mascot's reach), with the stage's box within it in the canvas's pixels:
// the Galaxy S24 on its side (2340 x 1080, the camera's cutout 96 at the
// left, the status bar 84 at the top, the navigation bar 135 at the right),
// the tablet emulator on its side (2560 x 1600 at 320 dpi, the status bar 48
// and the gesture bar 64), and a band far wider than its stage, as on
// piquito.net's About, which shows the long meadow's tufts, flowers and
// swells. These jobs come after the ones above, whose lines stay as they were.
const phone = { w: 1191, h: 1080, stage: { x: 96, y: 84, w: 1095, h: 996 } };
const tablet = { w: 1329, h: 1600, stage: { x: 0, y: 48, w: 1329, h: 1488 } };
const band = { w: 2400, h: 600, stage: { x: 750, y: 0, w: 900, h: 600 } };
for (const [name, seed, on] of [
  ["phone", 7, phone],
  ["tablet", 99, tablet],
])
  jobs.push({ name: `story-${seed}-${name}`, seed, ...on, ops: each(60, 1) });
for (const dark of [false, true])
  for (const [name, on] of [
    ["phone", phone],
    ["tablet", tablet],
    ["band", band],
  ])
    jobs.push({
      name: `rest-${name}-${dark ? "dark" : "light"}`,
      seed: 7,
      ...on,
      dark,
      ops: [["step", 6], ["state"]],
    });

(async () => {
  let src = fs.readFileSync(path.join(root, "ui", "mascot.js"), "utf8");
  // getState() with the bird's place and the random numbers' state
  const from = "birdState: S.bird.state,";
  if (!src.includes(from)) throw new Error("mascot.js: getState() has changed");
  src = src.replace(from, `${from} x: S.bird.x, y: S.bird.y, rng: rngState,`);
  const browser = await chromium.launch();
  const page = await browser.newPage({ deviceScaleFactor: 1 });
  await page.setContent(
    "<body style='margin:0'><div id=stage></div><canvas id=c></canvas></body>",
  );
  await page.addScriptTag({ content: src });
  if (frames) fs.mkdirSync(frames, { recursive: true });
  for (const job of jobs) {
    const r = await page.evaluate((job) => {
      const c = document.getElementById("c");
      const stage = document.getElementById("stage");
      c.width = job.w;
      c.height = job.h;
      c.style.width = `${job.w}px`;
      c.style.height = `${job.h}px`;
      if (job.stage) {
        // the stage's box over the canvas, which show() reads as the
        // page's resize does, with requestAnimationFrame held so that only
        // step() moves the scene
        window.requestAnimationFrame = () => 0;
        c.style.position = "absolute";
        c.style.left = c.style.top = "0";
        Object.assign(stage.style, {
          position: "absolute",
          left: `${job.stage.x}px`,
          top: `${job.stage.y}px`,
          width: `${job.stage.w}px`,
          height: `${job.stage.h}px`,
        });
      }
      const api = drawMascot(stage, c, {
        seed: job.seed,
        theme: job.dark ? "dark" : "light",
        reducedMotion: false,
      });
      if (job.stage) api.show();
      // a first frame, which sets the camera for the stage, as the port's
      api.step(0);
      const states = [];
      for (const [op, a, b] of job.ops) {
        if (op === "step") api.step(a);
        else if (op === "calm") api.setReducedMotion(true);
        else if (op === "state") states.push(api.getState());
        else if (op === "tap") {
          const r = c.getBoundingClientRect();
          c.dispatchEvent(
            new PointerEvent("pointerdown", {
              clientX: r.left + a,
              clientY: r.top + b,
              button: 0,
            }),
          );
        }
      }
      return { states, png: c.toDataURL("image/png") };
    }, job);
    job.states = r.states;
    if (frames)
      fs.writeFileSync(
        path.join(frames, `garden-${job.name}.png`),
        Buffer.from(r.png.split(",")[1], "base64"),
      );
  }
  await browser.close();
  // a job a line
  process.stdout.write(
    "[\n" + jobs.map((j) => JSON.stringify(j)).join(",\n") + "\n]\n",
  );
})();
