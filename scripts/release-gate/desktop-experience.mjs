#!/usr/bin/env node
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import { createHarness, pickPort, repoRoot, startDaemon, stopDaemon, waitForHealth, writeJson } from './_lib.mjs';
import { serveDesktop } from './plugin-browser-smoke.mjs';

const { chromium } = createRequire(path.join(repoRoot, 'apps/desktop-ui/package.json'))('playwright');
const output = path.resolve(process.env.RELEASE_GATE_OUTPUT_DIR || 'output/playwright', 'desktop-experience');
const sizes = [[390, 844], [800, 600], [960, 600], [1024, 768], [1280, 720], [1366, 768],
  [1440, 900], [1920, 1080], [2560, 1440], [3440, 1440], [3840, 2160]];
const report = { status: 'FAIL', environment: 'Chromium / isolated daemon', sizes, layouts: 0, errors: [], heap: [] };
await fs.mkdir(output, { recursive: true });
let browser, server, daemon, harness;

async function inspect(page, lang) {
  const start = performance.now();
  const healthy = page.waitForResponse(r => r.url() === daemon.baseUrl + '/health' && r.ok());
  await page.goto(server.baseUrl + '/?lang=' + lang);
  await healthy;
  await page.locator('#splash').waitFor({ state: 'hidden' });
  report[lang] = { startupMs: Math.round(performance.now() - start) };
  assert.equal(await page.locator('html').getAttribute('lang'), lang);
  const routes = await page.locator('.tab-bar [data-panel]').evaluateAll(tabs => tabs.map(t => t.dataset.panel));
  assert.deepEqual(routes, ['chat', 'discover', 'agent', 'workflows', 'engines', 'console', 'historico', 'memoria',
    'comparar', 'monitor', 'notes-tasks', 'research', 'hardware', 'plugins', 'presentations', 'settings']);
  assert.equal(await page.locator('#panel-ai-interaction, #ai-canvas, #ai-input, #ai-send-btn').count(), 0);
  const select = async name => {
    const button = page.locator('[data-panel="' + name + '"]');
    if (!await button.isVisible()) await page.locator('#sections-toggle').click();
    await button.click();
    await page.locator('#panel-' + name + '.active').waitFor();
  };
  const capture = name => page.screenshot({ path: path.join(output, lang + '-' + name + '.png') });
  const frames = async (name, selector) => {
    const moving = page.locator(selector);
    const samples = [];
    for (const progress of [0, .32, 1]) {
      samples.push(await moving.evaluate((el, ratio) => {
        const animation = el.getAnimations()[0];
        animation.pause();
        animation.currentTime = animation.effect.getTiming().duration * ratio;
        return getComputedStyle(el).transform;
      }, progress));
      await capture(name + '-' + progress);
    }
    assert.equal(new Set(samples).size, 3);
    await moving.evaluate(el => el.getAnimations().forEach(animation => animation.finish()));
    report[lang][name] = samples;
  };
  const sidebar = page.locator('#sidebar-resize');
  await sidebar.press('ArrowRight');
  await page.locator('.sessions-toggle').click();
  assert.equal(await sidebar.isVisible(), false);
  await page.locator('.sessions-toggle').click();
  await page.mouse.move(760, 300);
  await page.mouse.move(924, 371, { steps: 12 });
  await page.keyboard.press('Control+p');
  assert.doesNotMatch(await page.locator('#command-results').innerText(), /Visual AI|IA Visual/i);
  await page.locator('#command-search').fill(lang === 'pt-BR' ? 'configura' : 'settings');
  await page.keyboard.press('Enter');
  await page.locator('#panel-settings.active').waitFor();
  await page.selectOption('#desktop-theme', 'graphite');
  await page.selectOption('#visual-quality', 'performance');
  assert.equal(await page.locator('html').getAttribute('data-motion'), 'off');
  await page.reload();
  await page.locator('#splash').waitFor({ state: 'hidden' });
  assert.equal(await sidebar.getAttribute('aria-valuenow'), '264');
  assert.equal(await page.locator('html').getAttribute('data-theme'), 'graphite');
  assert.equal(await page.locator('html').getAttribute('data-quality'), 'performance');
  await capture('performance');
  await select('settings');
  await page.selectOption('#visual-quality', 'cinematic');
  await page.evaluate(() => {
    document.querySelector('[data-panel=chat]').click();
    document.querySelector('.panel.active').getAnimations().forEach(a => a.pause());
  });
  await frames('transition', '.panel.active');
  await capture('before-hover');
  await page.locator('.core-stage').hover({ position: { x: 65, y: 66 } });
  await page.locator('.core-stack').evaluate(el => Promise.all(el.getAnimations().map(a => a.finished)));
  await capture('after-hover');
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.waitForSelector('html[data-motion=off]');
  await select('agent');
  assert.equal(await page.locator('.panel.active').evaluate(el => el.getAnimations().length), 0);
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await select('settings');
  await page.selectOption('#visual-quality', 'adaptive');
  await page.selectOption('#desktop-theme', 'orbit');
  await page.check('#motion-off');
  assert.equal(await page.locator('html').getAttribute('data-motion'), 'off');
  await page.uncheck('#motion-off');
  await page.waitForSelector('html[data-motion=on]');
  await select('chat');
  await page.evaluate(() => document.getElementById('app').toggleAttribute('data-chat-busy', true));
  await page.waitForSelector('html[data-motion=off]');
  await page.evaluate(() => document.getElementById('app').removeAttribute('data-chat-busy'));
  await page.waitForSelector('html[data-motion=on]');
  const replay = await page.locator('#panel-chat').evaluate(el =>
    el.getAnimations({ subtree: true }).map(animation => animation.animationName)
  );
  assert.deepEqual(replay, [], 'Finishing a response must not replay the chat entrance');
  for (const name of routes) {
    console.log(lang, name);
    await page.setViewportSize({ width: 1440, height: 900 });
    await select(name);
    await page.evaluate(() => Promise.all(document.querySelector('.panel.active').getAnimations().map(a => a.finished)));
    await capture(name);
    for (const [width, height] of sizes) {
      await page.setViewportSize({ width, height });
      if (name === 'engines' && width === 390) {
        const button = page.locator('.tab-bar > [data-panel="engines"]');
        assert.equal(await button.getAttribute('aria-label'), await page.locator('#engines-title').innerText());
        assert.ok(await button.locator('.tab-icon').isVisible());
      }
      const issues = await page.evaluate(() => {
        const fails = [];
        for (const el of document.querySelectorAll('.topbar, .topbar > *, .tab-bar, .panel.active, .panel.active > *, .panel.active .panel-scroll, .panel.active .wave1-root, .panel.active .chat-input-actions, .panel.active .agent-thread, .panel.active .ps-shell')) {
          if (!el.clientWidth) continue;
          const rect = el.getBoundingClientRect();
          if (el.scrollWidth > el.clientWidth + 2 || rect.left < -1 || rect.right > innerWidth + 1) fails.push(el.id || el.className);
        }
        return fails;
      });
      if (issues.length) report.errors.push({ lang, name, width, height, issues });
      report.layouts++;
    }
  }
  await page.setViewportSize({ width: 1280, height: 720 });
  await select('chat');
  const cdp = await page.context().newCDPSession(page);
  for (let run = 0; run < 3; run++) {
    console.log(lang, 'navigation sample', run + 1);
    for (let round = 0; round < 15; round++) {
      await page.evaluate(() => {
        for (const name of ['agent', 'presentations', 'chat']) document.querySelector('[data-panel="' + name + '"]').click();
      });
    }
    await cdp.send('HeapProfiler.collectGarbage');
    const { usedSize } = await cdp.send('Runtime.getHeapUsage');
    report.heap.push({ lang, switches: (run + 1) * 45, usedSize });
  }
  await cdp.detach();
  const [first,, last] = report.heap.slice(-3);
  assert.ok(last.usedSize < first.usedSize * 1.25 + 2 ** 20, 'Retained heap grew across repeated navigation');
}

try {
  harness = await createHarness('desktop-experience');
  await writeJson(harness.settingsPath, { agent: { workspace_root: harness.workspace } });
  daemon = startDaemon({ workspace: harness.workspace, settingsPath: harness.settingsPath, port: await pickPort() });
  await waitForHealth(daemon.baseUrl, daemon.proc);
  server = await serveDesktop();
  browser = await chromium.launch({ channel: process.env.RELEASE_GATE_BROWSER_CHANNEL || undefined });
  for (const lang of ['pt-BR', 'en-US']) {
    const context = await browser.newContext({ locale: lang, viewport: { width: 1280, height: 900 } });
    const page = await context.newPage();
    page.on('pageerror', error => report.errors.push(error.message));
    await page.addInitScript(url => { window.__MLX_PILOT_DAEMON_URL__ = url; }, daemon.baseUrl);
    const deadline = setTimeout(() => { void page.close(); }, 150000);
    try { await inspect(page, lang); } finally { clearTimeout(deadline); await context.close(); }
  }
  for (const deviceScaleFactor of [1, 1.25, 1.5, 2]) {
    const page = await browser.newPage({ viewport: { width: 1024, height: 768 }, deviceScaleFactor });
    await page.addInitScript(url => {
      window.__MLX_PILOT_DAEMON_URL__ = url;
      HTMLCanvasElement.prototype.getContext = () => null;
    }, daemon.baseUrl);
    page.on('pageerror', error => report.errors.push(error.message));
    await page.goto(server.baseUrl);
    await page.locator('#splash').waitFor({ state: 'hidden' });
    await page.locator('#topbar-brand').focus();
    await page.keyboard.press('1');
    await page.keyboard.press('5');
    assert.equal(await page.locator('.panel.active').getAttribute('id'), 'panel-chat');
    await page.keyboard.press('6');
    await page.locator('#panel-console.active').waitFor();
    await page.keyboard.press('1');
    await page.locator('#chat-input').fill('DPI');
    assert.equal(await page.evaluate(() => window.devicePixelRatio), deviceScaleFactor);
    await page.screenshot({ path: path.join(output, 'dpi-' + deviceScaleFactor + '.png') });
    await page.close();
  }
  assert.deepEqual(report.errors, []);
  report.status = 'PASS';
} catch (error) {
  report.errors.push(error.message);
  process.exitCode = 1;
} finally {
  await browser?.close();
  if (server) await stopDaemon(server);
  if (daemon) await stopDaemon(daemon);
  if (harness) {
    assert.equal(path.dirname(await fs.realpath(harness.root)), await fs.realpath(os.tmpdir()));
    await fs.rm(harness.root, { recursive: true, force: true });
  }
  await writeJson(path.join(output, 'report.json'), report);
  console.log(report.status, report.layouts, report.errors.slice(0, 4));
}
