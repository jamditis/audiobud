import { chromium } from "playwright";
import { mkdirSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const scriptDir = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(scriptDir, "..");
const outputDir = resolve(repoRoot, "screenshots/app-store");
const viewport = { width: 1440, height: 900 };

const assets = {
  background: imageDataUrl(resolve(outputDir, "background-v1.png")),
  icon: imageDataUrl(resolve(repoRoot, "src-tauri/icons/icon.png")),
  general: imageDataUrl(resolve(repoRoot, "screenshots/app-general.png")),
  models: imageDataUrl(resolve(repoRoot, "screenshots/models.png")),
  personalization: imageDataUrl(
    resolve(repoRoot, "screenshots/app-personalization.png"),
  ),
};

const screenshots = [
  {
    filename: "01-local-dictation.png",
    eyebrow: "Private dictation",
    title: "Speak once. Keep writing.",
    description:
      "Use one shortcut to record, transcribe on your Mac, and place the result where you are already working.",
    tags: ["Local speech-to-text", "Fast shortcut", "Private by default"],
    image: assets.general,
    imageSide: "right",
    imageClass: "compact",
  },
  {
    filename: "02-local-models.png",
    eyebrow: "Local model choice",
    title: "Choose the model that fits.",
    description:
      "Download the speech model that matches your language, accuracy, speed, and storage needs.",
    tags: ["Runs on your Mac", "Many languages", "No account"],
    image: assets.models,
    imageSide: "left",
    imageClass: "compact",
  },
  {
    filename: "03-personalization.png",
    eyebrow: "Your vocabulary",
    title: "Make every word sound like you.",
    description:
      "Add names and technical terms, define exact replacements, and enable on-device learning when you want it.",
    tags: ["Custom words", "Exact replacements", "On-device learning"],
    image: assets.personalization,
    imageSide: "right",
    imageClass: "tall",
  },
];

mkdirSync(outputDir, { recursive: true });

const browser = await chromium.launch({ headless: true });

try {
  const page = await browser.newPage({ viewport });

  for (const screenshot of screenshots) {
    await page.setContent(markup(screenshot), { waitUntil: "load" });
    await page.screenshot({
      path: resolve(outputDir, screenshot.filename),
      type: "png",
    });
  }
} finally {
  await browser.close();
}

function imageDataUrl(path) {
  return `data:image/png;base64,${readFileSync(path).toString("base64")}`;
}

function markup(screenshot) {
  const textBlock = `
    <section class="copy">
      <div class="eyebrow">${screenshot.eyebrow}</div>
      <h1>${screenshot.title}</h1>
      <p>${screenshot.description}</p>
      <div class="tags">
        ${screenshot.tags.map((tag) => `<span>${tag}</span>`).join("")}
      </div>
    </section>`;
  const imageBlock = `
    <section class="window ${screenshot.imageClass}">
      <div class="window-bar" aria-hidden="true">
        <i></i><i></i><i></i>
        <b>AudioBud</b>
      </div>
      <div class="screen">
        <img src="${screenshot.image}" alt="" />
      </div>
    </section>`;
  const body =
    screenshot.imageSide === "left"
      ? `${imageBlock}${textBlock}`
      : `${textBlock}${imageBlock}`;

  return `<!doctype html>
  <html lang="en">
    <head>
      <meta charset="utf-8" />
      <style>
        * { box-sizing: border-box; }
        html, body {
          margin: 0;
          width: 1440px;
          height: 900px;
          overflow: hidden;
        }
        body {
          background: #07100b url("${assets.background}") center / cover no-repeat;
          color: #f3f7ee;
          font-family: Inter, ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
        }
        body::before {
          content: "";
          position: fixed;
          inset: 0;
          background:
            radial-gradient(circle at 50% 45%, rgba(15, 35, 22, 0.2), rgba(4, 10, 7, 0.6)),
            linear-gradient(105deg, rgba(4, 10, 7, 0.44), rgba(4, 10, 7, 0.12));
        }
        .brand {
          position: absolute;
          z-index: 2;
          top: 50px;
          left: 66px;
          display: flex;
          align-items: center;
          gap: 14px;
          color: #f3f7ee;
          font-size: 25px;
          font-weight: 800;
          letter-spacing: 0.01em;
        }
        .brand img {
          width: 42px;
          height: 42px;
          border-radius: 10px;
          box-shadow: 0 0 0 1px rgba(132, 209, 80, 0.26);
        }
        main {
          position: relative;
          z-index: 1;
          display: grid;
          grid-template-columns: 520px 1fr;
          gap: 74px;
          align-items: center;
          width: 100%;
          height: 100%;
          padding: 128px 66px 70px;
        }
        .copy { align-self: center; }
        .eyebrow {
          color: #84d150;
          font-size: 22px;
          font-weight: 800;
          letter-spacing: 0.08em;
          margin-bottom: 20px;
          text-transform: uppercase;
        }
        h1 {
          max-width: 510px;
          margin: 0 0 24px;
          font-size: 70px;
          font-weight: 850;
          letter-spacing: -0.045em;
          line-height: 0.98;
          text-wrap: balance;
        }
        p {
          max-width: 500px;
          margin: 0;
          color: rgba(243, 247, 238, 0.78);
          font-size: 25px;
          line-height: 1.42;
        }
        .tags {
          display: flex;
          flex-wrap: wrap;
          gap: 10px;
          margin-top: 30px;
        }
        .tags span {
          border: 1px solid rgba(255, 178, 62, 0.44);
          border-radius: 999px;
          background: rgba(9, 21, 13, 0.66);
          color: #ffd080;
          font-size: 16px;
          font-weight: 750;
          padding: 9px 14px 10px;
        }
        .window {
          justify-self: end;
          width: 744px;
          overflow: hidden;
          border: 1px solid rgba(132, 209, 80, 0.34);
          border-radius: 20px;
          background: #0a160e;
          box-shadow:
            0 32px 92px rgba(0, 0, 0, 0.6),
            0 0 0 1px rgba(255, 255, 255, 0.035) inset;
        }
        .window-bar {
          position: relative;
          display: flex;
          align-items: center;
          gap: 9px;
          height: 44px;
          padding: 0 16px;
          background: rgba(17, 34, 22, 0.98);
          border-bottom: 1px solid rgba(132, 209, 80, 0.16);
        }
        .window-bar i {
          width: 12px;
          height: 12px;
          border-radius: 50%;
          background: #ff605c;
        }
        .window-bar i:nth-child(2) { background: #ffbd44; }
        .window-bar i:nth-child(3) { background: #00ca4e; }
        .window-bar b {
          position: absolute;
          left: 50%;
          transform: translateX(-50%);
          color: rgba(243, 247, 238, 0.7);
          font-size: 14px;
          font-weight: 650;
        }
        .screen {
          position: relative;
          overflow: hidden;
          width: 100%;
          background: #0b1c10;
        }
        .compact .screen { height: 578px; }
        .compact .screen img {
          width: 744px;
          height: auto;
          transform: translateY(-1px);
        }
        .image-left {
          grid-template-columns: 680px 1fr;
          gap: 56px;
        }
        .image-left .window {
          justify-self: start;
          width: 680px;
        }
        .image-left .compact .screen { height: 528px; }
        .image-left .compact .screen img { width: 680px; }
        .tall { width: 690px; }
        .tall .screen { height: 606px; }
        .tall .screen img {
          display: block;
          width: 690px;
          height: auto;
        }
      </style>
    </head>
    <body>
      <div class="brand"><img src="${assets.icon}" alt="" />AudioBud</div>
      <main class="${screenshot.imageSide === "left" ? "image-left" : ""}">${body}</main>
    </body>
  </html>`;
}
