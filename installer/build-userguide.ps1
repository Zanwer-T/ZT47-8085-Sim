# SPDX-License-Identifier: GPL-2.0-or-later
# Generates the Modern Dark-Emerald Glassmorphism Offline HTML User Guide & Interactive App Options Tour

param(
    [string]$RepoRoot = (Split-Path -Parent $PSScriptRoot),
    [string]$HelpDest = ''
)

$ErrorActionPreference = 'Stop'
if ([string]::IsNullOrWhiteSpace($HelpDest)) {
    $HelpDest = Join-Path $RepoRoot 'build\zt47-windows\share\doc\gnusim8085\help'
}

New-Item -ItemType Directory -Force -Path $HelpDest | Out-Null
$HelpSrc = Join-Path $RepoRoot 'doc\help'
if (Test-Path -LiteralPath $HelpSrc) {
    Copy-Item -Path (Join-Path $HelpSrc '*.png') -Destination $HelpDest -Force
}

$SvgPath = Join-Path $RepoRoot 'pixmaps\gnusim8085.svg'
$InlineSvg = ''
if (Test-Path -LiteralPath $SvgPath) {
    $rawSvg = Get-Content -LiteralPath $SvgPath -Raw -Encoding UTF8
    $rawSvg = $rawSvg -replace '<\?xml[^?]*\?>\s*', ''
    $rawSvg = $rawSvg -replace '<!--[\s\S]*?-->\s*', ''
    $rawSvg = $rawSvg -replace 'width="512"\s+height="512"', 'class="brand-svg"'
    $InlineSvg = $rawSvg.Trim()
}

$html = @'
<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <meta name="color-scheme" content="dark" />
  <meta name="darkreader-lock" />
  <title>ZT47-8085-Sim — Interactive User Guide, Tips &amp; Options Tour</title>
  <style>
    :root {
      color-scheme: dark;
      --bg-deep: #030a06;
      --bg-surface: rgba(14, 34, 23, 0.48);
      --glass-card: linear-gradient(135deg, rgba(255,255,255,0.085) 0%, rgba(255,255,255,0.025) 50%, rgba(16,185,129,0.075) 100%);
      --glass-card-hover: linear-gradient(135deg, rgba(255,255,255,0.125) 0%, rgba(255,255,255,0.04) 50%, rgba(52,211,153,0.13) 100%);
      --glass-border: rgba(255, 255, 255, 0.14);
      --glass-border-bright: rgba(110, 231, 183, 0.45);
      --emerald-core: #10b981;
      --emerald-bright: #34d399;
      --emerald-mint: #a7f3d0;
      --emerald-dark: #165b37;
      --gold-accent: #fbbf24;
      --text-main: #f0fdf4;
      --text-muted: rgba(209, 250, 229, 0.72);
      --text-dim: rgba(167, 243, 208, 0.50);
      --radius-xl: 22px;
      --radius-lg: 16px;
      --radius-md: 12px;
      --shadow-glass: 0 20px 50px rgba(0, 0, 0, 0.55), inset 0 1px 0 rgba(255, 255, 255, 0.22);
    }

    * { box-sizing: border-box; margin: 0; padding: 0; }
    html { scroll-behavior: smooth; }

    body {
      font-family: "Segoe UI Variable Display", "Segoe UI", system-ui, -apple-system, sans-serif;
      background-color: var(--bg-deep);
      color: var(--text-main);
      line-height: 1.6;
      min-height: 100vh;
      overflow-x: hidden;
      selection-background-color: var(--emerald-dark);
    }

    ::selection {
      background: #165b37;
      color: #ffffff;
    }

    /* Animated Ambient Aurora & Silicon Wafer Grid */
    .ambient-stage {
      position: fixed;
      inset: 0;
      z-index: -2;
      overflow: hidden;
      pointer-events: none;
      background:
        radial-gradient(circle at 15% 12%, rgba(16, 185, 129, 0.20), transparent 42%),
        radial-gradient(circle at 85% 24%, rgba(45, 212, 191, 0.14), transparent 40%),
        radial-gradient(circle at 52% 88%, rgba(22, 91, 55, 0.26), transparent 48%),
        #030a06;
    }

    .aurora-orb {
      position: absolute;
      border-radius: 50%;
      filter: blur(85px);
      opacity: 0.55;
      animation: drift 16s ease-in-out infinite alternate;
    }
    .orb-1 { width: 480px; height: 480px; background: rgba(16, 185, 129, 0.30); top: -140px; left: -100px; }
    .orb-2 { width: 420px; height: 420px; background: rgba(20, 184, 166, 0.22); top: 28%; right: -120px; animation-duration: 21s; }
    .orb-3 { width: 360px; height: 360px; background: rgba(245, 158, 11, 0.13); bottom: -90px; left: 22%; animation-duration: 18s; }

    .silicon-grid {
      position: fixed;
      inset: 0;
      z-index: -1;
      pointer-events: none;
      background-image:
        linear-gradient(rgba(110, 231, 183, 0.035) 1px, transparent 1px),
        linear-gradient(90deg, rgba(110, 231, 183, 0.035) 1px, transparent 1px);
      background-size: 44px 44px;
      mask-image: radial-gradient(ellipse at center, black 45%, transparent 95%);
    }

    @keyframes drift {
      0%   { transform: translate(0, 0) scale(1); }
      100% { transform: translate(45px, 35px) scale(1.12); }
    }

    /* Sticky Frosted Glass Top Navigation */
    .glass-nav {
      position: sticky;
      top: 14px;
      z-index: 100;
      max-width: 1180px;
      margin: 14px auto 0;
      padding: 10px 18px;
      border-radius: 18px;
      background: rgba(6, 20, 13, 0.62);
      backdrop-filter: blur(24px) saturate(180%);
      -webkit-backdrop-filter: blur(24px) saturate(180%);
      border: 1px solid rgba(255, 255, 255, 0.16);
      box-shadow: 0 14px 36px rgba(0, 0, 0, 0.45), inset 0 1px 0 rgba(255, 255, 255, 0.24);
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 16px;
      flex-wrap: wrap;
    }

    .nav-brand {
      display: flex;
      align-items: center;
      gap: 12px;
      text-decoration: none;
      color: var(--text-main);
    }
    .nav-brand .logo-wrap {
      width: 38px;
      height: 38px;
      border-radius: 10px;
      padding: 3px;
      background: rgba(255, 255, 255, 0.08);
      border: 1px solid rgba(110, 231, 183, 0.35);
      box-shadow: 0 0 18px rgba(16, 185, 129, 0.35);
      display: flex;
      align-items: center;
      justify-content: center;
    }
    .brand-svg { width: 100%; height: 100%; display: block; }
    .brand-title { font-weight: 700; font-size: 1.05rem; letter-spacing: -0.01em; }
    .brand-badge {
      font-family: "Cascadia Code", Consolas, monospace;
      font-size: 0.73rem;
      padding: 2px 8px;
      border-radius: 999px;
      background: rgba(16, 185, 129, 0.18);
      border: 1px solid rgba(52, 211, 153, 0.42);
      color: var(--emerald-mint);
    }

    .nav-links {
      display: flex;
      align-items: center;
      gap: 6px;
      flex-wrap: wrap;
    }
    .nav-pill {
      text-decoration: none;
      color: var(--text-muted);
      font-size: 0.86rem;
      font-weight: 600;
      padding: 7px 14px;
      border-radius: 11px;
      border: 1px solid transparent;
      transition: all 0.2s ease;
    }
    .nav-pill:hover {
      color: #fff;
      background: rgba(255, 255, 255, 0.08);
      border-color: rgba(255, 255, 255, 0.16);
    }
    .nav-pill.tour-cta {
      background: linear-gradient(135deg, rgba(16, 185, 129, 0.28), rgba(22, 91, 55, 0.48));
      border-color: rgba(110, 231, 183, 0.5);
      color: #ecfdf5;
      box-shadow: 0 0 20px rgba(16, 185, 129, 0.24);
    }
    .nav-pill.tour-cta:hover {
      background: linear-gradient(135deg, rgba(16, 185, 129, 0.45), rgba(22, 91, 55, 0.68));
      transform: translateY(-1px);
    }

    .container {
      max-width: 1180px;
      margin: 0 auto;
      padding: 28px 20px 84px;
    }

    /* Hero Glass Showcase */
    .hero-glass {
      position: relative;
      border-radius: var(--radius-xl);
      padding: 42px 40px;
      background: var(--glass-card);
      backdrop-filter: blur(26px) saturate(170%);
      -webkit-backdrop-filter: blur(26px) saturate(170%);
      border: 1px solid var(--glass-border);
      box-shadow: var(--shadow-glass);
      display: grid;
      grid-template-columns: 1fr auto;
      gap: 36px;
      align-items: center;
      overflow: hidden;
    }
    .hero-glass::before {
      content: "";
      position: absolute;
      top: 0; left: 8%; right: 8%; height: 1px;
      background: linear-gradient(90deg, transparent, rgba(255,255,255,0.65), transparent);
    }

    .eyebrow {
      display: inline-flex;
      align-items: center;
      gap: 8px;
      font-size: 0.76rem;
      font-weight: 700;
      text-transform: uppercase;
      letter-spacing: 0.12em;
      color: var(--emerald-bright);
      background: rgba(16, 185, 129, 0.14);
      border: 1px solid rgba(52, 211, 153, 0.34);
      padding: 5px 12px;
      border-radius: 999px;
      margin-bottom: 14px;
    }
    .hero-glass h1 {
      font-size: clamp(2rem, 3.6vw, 2.85rem);
      line-height: 1.15;
      letter-spacing: -0.025em;
      margin-bottom: 14px;
      color: #f0fdf4;
      text-shadow: 0 2px 18px rgba(0, 0, 0, 0.35);
    }
    .hero-glass h1 .hero-accent {
      color: #6ee7b7;
      text-shadow: 0 0 28px rgba(52, 211, 153, 0.34);
    }
    .hero-glass p {
      color: var(--text-muted);
      font-size: 1.04rem;
      max-width: 650px;
      margin-bottom: 22px;
    }

    .hero-logo-pedestal {
      width: 156px;
      height: 156px;
      border-radius: 36px;
      padding: 14px;
      background: linear-gradient(145deg, rgba(255,255,255,0.14), rgba(16,185,129,0.08));
      border: 1px solid rgba(167, 243, 208, 0.38);
      box-shadow: 0 20px 48px rgba(0,0,0,0.5), 0 0 44px rgba(16, 185, 129, 0.30), inset 0 1px 0 rgba(255,255,255,0.35);
      transition: transform 0.35s cubic-bezier(0.22, 1, 0.36, 1);
    }
    .hero-logo-pedestal:hover {
      transform: translateY(-4px) rotate(-2deg) scale(1.03);
    }

    .chip-row {
      display: flex;
      flex-wrap: wrap;
      gap: 10px;
    }
    .feature-chip {
      display: inline-flex;
      align-items: center;
      gap: 7px;
      padding: 7px 13px;
      border-radius: 11px;
      background: rgba(255, 255, 255, 0.06);
      border: 1px solid rgba(255, 255, 255, 0.14);
      font-size: 0.84rem;
      font-weight: 600;
      color: #ecfdf5;
    }

    /* Quick Keyboard Shortcuts Strip */
    .shortcut-strip {
      margin-top: 22px;
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(195px, 1fr));
      gap: 14px;
    }
    .key-card {
      padding: 15px 18px;
      border-radius: var(--radius-lg);
      background: rgba(10, 26, 17, 0.56);
      backdrop-filter: blur(18px);
      border: 1px solid rgba(255, 255, 255, 0.11);
      box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.15);
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 10px;
      transition: all 0.22s ease;
    }
    .key-card:hover {
      border-color: var(--glass-border-bright);
      background: rgba(16, 48, 31, 0.65);
      transform: translateY(-2px);
    }
    .key-card .key-desc { font-size: 0.85rem; color: var(--text-muted); font-weight: 600; }
    kbd {
      font-family: "Cascadia Code", Consolas, monospace;
      font-size: 0.78rem;
      font-weight: 700;
      color: #ecfdf5;
      background: linear-gradient(180deg, rgba(52,211,153,0.24), rgba(16,91,55,0.45));
      border: 1px solid rgba(110, 231, 183, 0.45);
      box-shadow: 0 2px 0 rgba(4, 24, 14, 0.9), inset 0 1px 0 rgba(255,255,255,0.3);
      padding: 4px 9px;
      border-radius: 8px;
      white-space: nowrap;
    }

    /* Section Headers & Search Bar */
    .section-head {
      margin: 52px 0 22px;
      display: flex;
      align-items: flex-end;
      justify-content: space-between;
      gap: 16px;
      flex-wrap: wrap;
    }
    .section-head h2 {
      font-size: 1.65rem;
      letter-spacing: -0.02em;
      color: #ffffff;
    }
    .section-head p {
      color: var(--text-muted);
      font-size: 0.95rem;
      margin-top: 4px;
    }

    .glass-search {
      padding: 10px 16px;
      width: 280px;
      border-radius: 12px;
      background: rgba(5, 16, 10, 0.68);
      border: 1px solid rgba(110, 231, 183, 0.30);
      color: #fff;
      font-family: inherit;
      font-size: 0.88rem;
      outline: none;
      transition: all 0.2s ease;
    }
    .glass-search:focus {
      border-color: var(--emerald-bright);
      box-shadow: 0 0 0 3px rgba(52, 211, 153, 0.20);
    }

    /* Illustrated Workbench Bento Grid */
    .bento-grid {
      display: grid;
      grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
      gap: 20px;
    }
    .bento-card {
      border-radius: var(--radius-lg);
      padding: 22px;
      background: var(--glass-card);
      backdrop-filter: blur(22px) saturate(165%);
      -webkit-backdrop-filter: blur(22px) saturate(165%);
      border: 1px solid var(--glass-border);
      box-shadow: var(--shadow-glass);
      display: flex;
      flex-direction: column;
      gap: 14px;
      transition: transform 0.25s ease, border-color 0.25s ease, background 0.25s ease;
    }
    .bento-card:hover {
      transform: translateY(-4px);
      border-color: var(--glass-border-bright);
      background: var(--glass-card-hover);
    }
    .bento-tag {
      align-self: flex-start;
      font-size: 0.72rem;
      font-weight: 700;
      text-transform: uppercase;
      letter-spacing: 0.08em;
      padding: 3px 10px;
      border-radius: 999px;
      background: rgba(22, 91, 55, 0.55);
      border: 1px solid rgba(110, 231, 183, 0.32);
      color: var(--emerald-mint);
    }
    .bento-card h3 { font-size: 1.14rem; color: #fff; }
    .bento-card p { font-size: 0.91rem; color: var(--text-muted); flex: 1; }

    .shot-frame {
      border-radius: 12px;
      overflow: hidden;
      background: rgba(3, 10, 6, 0.75);
      border: 1px solid rgba(255, 255, 255, 0.14);
      padding: 8px;
      cursor: zoom-in;
      position: relative;
    }
    .shot-frame img {
      width: 100%;
      max-height: 200px;
      object-fit: contain;
      display: block;
      border-radius: 7px;
      transition: transform 0.25s ease;
    }
    .shot-frame:hover img { transform: scale(1.025); }

    /* =====================================================================
       NASTY MODERN GLASSY INTERACTIVE APP OPTIONS & WORKBENCH TOUR
       ===================================================================== */
    .tour-shell {
      margin-top: 24px;
      border-radius: 26px;
      padding: 32px;
      background:
        radial-gradient(circle at 88% 12%, rgba(52, 211, 153, 0.18), transparent 45%),
        radial-gradient(circle at 12% 90%, rgba(22, 91, 55, 0.30), transparent 50%),
        rgba(7, 22, 14, 0.68);
      backdrop-filter: blur(30px) saturate(185%);
      -webkit-backdrop-filter: blur(30px) saturate(185%);
      border: 1px solid rgba(110, 231, 183, 0.36);
      box-shadow: 0 28px 70px rgba(0, 0, 0, 0.68), 0 0 45px rgba(16, 185, 129, 0.14), inset 0 1px 0 rgba(255, 255, 255, 0.30);
      position: relative;
      overflow: hidden;
    }

    .tour-top-bar {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 16px;
      flex-wrap: wrap;
      margin-bottom: 22px;
    }

    .tour-pills {
      display: flex;
      gap: 8px;
      flex-wrap: wrap;
    }
    .tour-step-btn {
      appearance: none;
      border: 1px solid rgba(255, 255, 255, 0.14);
      background: rgba(255, 255, 255, 0.05);
      color: var(--text-muted);
      padding: 8px 14px;
      border-radius: 12px;
      font-family: inherit;
      font-size: 0.83rem;
      font-weight: 600;
      cursor: pointer;
      transition: all 0.2s ease;
      display: inline-flex;
      align-items: center;
      gap: 7px;
    }
    .tour-step-btn:hover {
      background: rgba(255, 255, 255, 0.11);
      color: #fff;
    }
    .tour-step-btn.active {
      background: linear-gradient(135deg, #165b37, #10b981);
      border-color: #a7f3d0;
      color: #ffffff;
      box-shadow: 0 0 22px rgba(16, 185, 129, 0.45), inset 0 1px 0 rgba(255, 255, 255, 0.35);
    }
    .tour-step-num {
      font-family: "Cascadia Code", Consolas, monospace;
      font-size: 0.74rem;
      opacity: 0.85;
    }

    .tour-progress-track {
      height: 5px;
      border-radius: 999px;
      background: rgba(255, 255, 255, 0.09);
      overflow: hidden;
      margin-bottom: 26px;
    }
    .tour-progress-fill {
      height: 100%;
      width: 14.28%;
      border-radius: 999px;
      background: linear-gradient(90deg, #059669, #34d399, #a7f3d0);
      box-shadow: 0 0 14px rgba(52, 211, 153, 0.7);
      transition: width 0.35s cubic-bezier(0.22, 1, 0.36, 1);
    }

    .tour-stage {
      display: grid;
      grid-template-columns: 1.1fr 0.9fr;
      gap: 28px;
      align-items: stretch;
      animation: tourSlideIn 0.28s cubic-bezier(0.22, 1, 0.36, 1);
    }
    @keyframes tourSlideIn {
      from { opacity: 0; transform: translateX(14px); }
      to   { opacity: 1; transform: translateX(0); }
    }

    .tour-info {
      display: flex;
      flex-direction: column;
      justify-content: space-between;
      gap: 18px;
    }
    .tour-menu-path {
      display: inline-flex;
      align-items: center;
      gap: 8px;
      align-self: flex-start;
      font-family: "Cascadia Code", Consolas, monospace;
      font-size: 0.78rem;
      color: var(--emerald-mint);
      background: rgba(22, 91, 55, 0.52);
      border: 1px solid rgba(110, 231, 183, 0.38);
      padding: 5px 12px;
      border-radius: 9px;
    }
    .tour-info h3 {
      font-size: 1.62rem;
      line-height: 1.2;
      color: #ffffff;
      margin-top: 6px;
    }
    .tour-info .tour-lead {
      color: var(--text-muted);
      font-size: 0.98rem;
    }
    .tour-bullets {
      list-style: none;
      display: flex;
      flex-direction: column;
      gap: 10px;
    }
    .tour-bullets li {
      padding: 11px 14px;
      border-radius: 12px;
      background: rgba(255, 255, 255, 0.045);
      border: 1px solid rgba(255, 255, 255, 0.10);
      font-size: 0.89rem;
      color: #e6f9ef;
      display: flex;
      gap: 10px;
      align-items: flex-start;
    }
    .tour-bullets li span.dot {
      color: var(--emerald-bright);
      font-weight: 900;
    }

    /* Interactive Glass Mockup Preview Card on Right Side of Tour */
    .tour-preview-glass {
      border-radius: 18px;
      padding: 22px;
      background: rgba(3, 11, 7, 0.72);
      border: 1px solid rgba(110, 231, 183, 0.26);
      box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.16), 0 16px 40px rgba(0, 0, 0, 0.45);
      display: flex;
      flex-direction: column;
      justify-content: center;
      gap: 14px;
      font-family: "Cascadia Code", Consolas, monospace;
      font-size: 0.84rem;
    }
    .mock-window-bar {
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding-bottom: 10px;
      border-bottom: 1px solid rgba(255, 255, 255, 0.10);
      color: var(--text-dim);
      font-size: 0.76rem;
    }
    .mock-hl {
      background: #165b37;
      color: #ffffff;
      padding: 2px 7px;
      border-radius: 5px;
      font-weight: 700;
    }
    .mock-exec {
      background: #164a2e;
      border-left: 3px solid #4ade80;
      color: #ecfdf3;
      padding: 6px 10px;
      border-radius: 6px;
    }
    .mock-grid {
      display: grid;
      grid-template-columns: repeat(3, 1fr);
      gap: 8px;
    }
    .mock-reg {
      padding: 8px 10px;
      border-radius: 9px;
      background: rgba(255, 255, 255, 0.05);
      border: 1px solid rgba(255, 255, 255, 0.12);
      text-align: center;
    }
    .mock-reg.changed {
      background: #164a2e;
      border-color: #4ade80;
      color: #ecfdf3;
      box-shadow: 0 0 14px rgba(52, 211, 153, 0.25);
    }
    .mock-reg small { display: block; font-size: 0.68rem; color: var(--emerald-bright); }

    .tour-controls {
      margin-top: 24px;
      padding-top: 18px;
      border-top: 1px solid rgba(255, 255, 255, 0.10);
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 12px;
      flex-wrap: wrap;
    }
    .glass-btn {
      appearance: none;
      border: 1px solid rgba(255, 255, 255, 0.18);
      background: rgba(255, 255, 255, 0.07);
      color: #fff;
      font-family: inherit;
      font-size: 0.88rem;
      font-weight: 600;
      padding: 10px 18px;
      border-radius: 12px;
      cursor: pointer;
      transition: all 0.2s ease;
    }
    .glass-btn:hover {
      background: rgba(255, 255, 255, 0.15);
      border-color: rgba(255, 255, 255, 0.32);
    }
    .glass-btn.primary {
      background: linear-gradient(135deg, #10b981, #165b37);
      border-color: #a7f3d0;
      box-shadow: 0 0 22px rgba(16, 185, 129, 0.38);
    }
    .glass-btn.primary:hover {
      filter: brightness(1.1);
      transform: translateY(-1px);
    }

    /* Lightbox Modal */
    .lightbox {
      position: fixed;
      inset: 0;
      z-index: 999;
      background: rgba(2, 8, 5, 0.82);
      backdrop-filter: blur(18px);
      display: none;
      align-items: center;
      justify-content: center;
      padding: 28px;
      cursor: zoom-out;
    }
    .lightbox.open { display: flex; }
    .lightbox img {
      max-width: 92vw;
      max-height: 86vh;
      border-radius: 16px;
      border: 1px solid rgba(110, 231, 183, 0.45);
      box-shadow: 0 30px 80px rgba(0, 0, 0, 0.85);
    }

    footer {
      margin-top: 56px;
      text-align: center;
      color: var(--text-dim);
      font-size: 0.82rem;
    }
    footer a { color: var(--emerald-mint); }

    /* Guidelines, Tips & Tricks + 8085 Rules Sections */
    .filter-pills {
      display: flex;
      flex-wrap: wrap;
      gap: 8px;
    }
    .tip-filter-btn {
      cursor: pointer;
      padding: 7px 14px;
      border-radius: 999px;
      border: 1px solid rgba(255, 255, 255, 0.14);
      background: rgba(8, 24, 15, 0.55);
      color: var(--text-muted);
      font-size: 0.82rem;
      font-weight: 600;
      transition: all 0.2s ease;
    }
    .tip-filter-btn:hover {
      color: #fff;
      border-color: rgba(110, 231, 183, 0.4);
      background: rgba(16, 185, 129, 0.14);
    }
    .tip-filter-btn.active {
      background: linear-gradient(135deg, #165b37, #10b981);
      border-color: #a7f3d0;
      color: #ffffff;
      box-shadow: 0 0 18px rgba(16, 185, 129, 0.28);
    }
    .tips-grid {
      display: grid;
      grid-template-columns: repeat(auto-fill, minmax(335px, 1fr));
      gap: 18px;
    }
    .tip-card {
      padding: 20px 22px;
      border-radius: var(--radius-lg);
      background: var(--glass-card);
      backdrop-filter: blur(22px);
      -webkit-backdrop-filter: blur(22px);
      border: 1px solid var(--glass-border);
      box-shadow: 0 14px 34px rgba(0, 0, 0, 0.36), inset 0 1px 0 rgba(255, 255, 255, 0.18);
      display: flex;
      flex-direction: column;
      gap: 10px;
      transition: transform 0.22s ease, border-color 0.22s ease;
    }
    .tip-card:hover {
      transform: translateY(-3px);
      border-color: var(--glass-border-bright);
      background: var(--glass-card-hover);
    }
    .tip-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
    }
    .tip-badge {
      font-family: "Cascadia Code", Consolas, monospace;
      font-size: 0.72rem;
      font-weight: 700;
      text-transform: uppercase;
      letter-spacing: 0.07em;
      padding: 3px 9px;
      border-radius: 999px;
      background: rgba(16, 185, 129, 0.16);
      border: 1px solid rgba(52, 211, 153, 0.36);
      color: var(--emerald-mint);
    }
    .tip-badge.warn {
      background: rgba(251, 191, 36, 0.14);
      border-color: rgba(251, 191, 36, 0.42);
      color: #fde68a;
    }
    .tip-card h3 {
      font-size: 1.03rem;
      color: #ffffff;
      line-height: 1.3;
    }
    .tip-card p {
      font-size: 0.89rem;
      color: var(--text-muted);
      line-height: 1.55;
    }
    .tip-code {
      margin-top: auto;
      padding: 10px 12px;
      border-radius: 10px;
      background: rgba(2, 9, 5, 0.78);
      border: 1px solid rgba(52, 211, 153, 0.26);
      font-family: "Cascadia Code", Consolas, monospace;
      font-size: 0.8rem;
      color: #d1fae5;
      overflow-x: auto;
      white-space: pre;
    }
    .rules-two-col {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(440px, 1fr));
      gap: 20px;
    }
    .rule-panel {
      padding: 24px 26px;
      border-radius: var(--radius-xl);
      background: var(--glass-card);
      backdrop-filter: blur(22px);
      -webkit-backdrop-filter: blur(22px);
      border: 1px solid var(--glass-border);
      box-shadow: var(--shadow-glass);
    }
    .rule-panel h3 {
      font-size: 1.18rem;
      color: #ffffff;
      margin-bottom: 12px;
    }
    .rule-list {
      list-style: none;
      display: flex;
      flex-direction: column;
      gap: 11px;
    }
    .rule-list li {
      padding: 10px 13px;
      border-radius: 11px;
      background: rgba(4, 15, 9, 0.62);
      border: 1px solid rgba(255, 255, 255, 0.09);
      font-size: 0.88rem;
      color: var(--text-muted);
    }
    .rule-list li strong {
      color: #ecfdf5;
    }

    @media (max-width: 860px) {
      .hero-glass { grid-template-columns: 1fr; text-align: left; }
      .hero-logo-pedestal { width: 112px; height: 112px; }
      .tour-stage { grid-template-columns: 1fr; }
      .rules-two-col { grid-template-columns: 1fr; }
    }
  </style>
</head>
<body>
  <div class="ambient-stage">
    <div class="aurora-orb orb-1"></div>
    <div class="aurora-orb orb-2"></div>
    <div class="aurora-orb orb-3"></div>
  </div>
  <div class="silicon-grid"></div>

  <!-- Sticky Frosted Glass Nav -->
  <nav class="glass-nav">
    <a href="#top" class="nav-brand">
      <span class="logo-wrap">__INLINE_SVG__</span>
      <span class="brand-title">ZT47-8085-Sim</span>
      <span class="brand-badge">v1.4.1 • x64</span>
    </a>
    <div class="nav-links">
      <a href="#top" class="nav-pill">Overview</a>
      <a href="#shortcuts" class="nav-pill">Shortcuts</a>
      <a href="#workbench" class="nav-pill">Workbench</a>
      <a href="#guidelines" class="nav-pill">Tips &amp; Tricks</a>
      <a href="#asm-rules" class="nav-pill">8085 Rules</a>
      <a href="#options-tour" class="nav-pill tour-cta">Interactive Options Tour</a>
    </div>
  </nav>

  <main class="container" id="top">
    <!-- Hero Glass Showcase -->
    <section class="hero-glass">
      <div>
        <div class="eyebrow">✦ Intel 8085 Microprocessor Workbench</div>
        <h1>Assemble, Trace &amp; Debug in <span class="hero-accent">Crystal Clarity.</span></h1>
        <p>
          ZT47-8085-Sim combines a fast two-pass Intel 8085 macro assembler, Dark-Green highlighted source editor,
          live register &amp; flag watch cards, bounded instruction trace, and bulk memory/port tools in one native desktop studio.
        </p>
        <div class="chip-row">
          <span class="feature-chip">⚡ Two-Pass 8085 Assembler</span>
          <span class="feature-chip">🟢 Dark-Green Selection &amp; Trace Highlights</span>
          <span class="feature-chip">🔍 Live Bus &amp; Disassembly Inspector</span>
          <span class="feature-chip">🎨 25 Built-In Themes (Quick Switch + Settings)</span>
        </div>
      </div>
      <div class="hero-logo-pedestal" title="ZT47-8085-Sim Emerald Crystal IC">
        __INLINE_SVG__
      </div>
    </section>

    <!-- Quick Keyboard Shortcuts Strip -->
    <section id="shortcuts" class="shortcut-strip">
      <div class="key-card"><span class="key-desc">Assemble &amp; Run</span><kbd>Ctrl + X</kbd></div>
      <div class="key-card"><span class="key-desc">Start Live Debug</span><kbd>Ctrl + D</kbd></div>
      <div class="key-card"><span class="key-desc">Reset All CPU State</span><kbd>Ctrl + R</kbd></div>
      <div class="key-card"><span class="key-desc">Assemble Only</span><kbd>F8</kbd></div>
      <div class="key-card"><span class="key-desc">Step In / Over / Out</span><kbd>F5 / F6 / F7</kbd></div>
      <div class="key-card"><span class="key-desc">Run to Cursor</span><kbd>F4</kbd></div>
      <div class="key-card"><span class="key-desc">Toggle Breakpoint</span><kbd>Ctrl + B</kbd></div>
      <div class="key-card"><span class="key-desc">Hex Opcode Listing</span><kbd>Ctrl + L</kbd></div>
      <div class="key-card"><span class="key-desc">Zoom Editor Font</span><kbd>Ctrl + Scroll</kbd></div>
      <div class="key-card"><span class="key-desc">Offline User Guide</span><kbd>F1</kbd></div>
    </section>

    <!-- Illustrated Workbench Reference -->
    <div class="section-head" id="workbench">
      <div>
        <h2>Workbench Visual Reference</h2>
        <p>Click any screenshot card to inspect full-size details. Filter modules instantly on the right.</p>
      </div>
      <input type="search" id="moduleSearch" class="glass-search" placeholder="Search editor, memory, stack, I/O..." />
    </div>

    <section class="bento-grid" id="bentoGrid">
      <article class="bento-card" data-keywords="editor syntax highlighting load me at start address zoom font">
        <span class="bento-tag">Code Studio</span>
        <h3>8085 Program Editor</h3>
        <p>Write assembly with syntax highlighting, Dark-Green selection highlights, diagnostic gutter markers, and a <strong>Load me at</strong> hex origin box.</p>
        <div class="shot-frame"><img src="editor.png" alt="Program Editor" /></div>
      </article>

      <article class="bento-card" data-keywords="registers flags accumulator psw pc sp carry zero sign parity">
        <span class="bento-tag">CPU Core</span>
        <h3>Registers &amp; Flags Inspector</h3>
        <p>Live hex cards for <code>A B C D E H L</code>, <code>PC</code>, <code>SP</code>, <code>PSW</code>, and flags <code>S Z AC P CY</code>. Modified cells highlight automatically in dark green on every step.</p>
        <div class="shot-frame"><img src="registers_flag.png" alt="Registers and Flags" /></div>
      </article>

      <article class="bento-card" data-keywords="assembler messages errors warnings diagnostics line jump">
        <span class="bento-tag">Diagnostics</span>
        <h3>Assembler Messages</h3>
        <p>Displays validation statuses and syntax diagnostics. Click any error row to jump the editor cursor directly to the offending source line.</p>
        <div class="shot-frame"><img src="assembler_messages.png" alt="Assembler Messages" /></div>
      </article>

      <article class="bento-card" data-keywords="memory hex decimal table write data bulk utf8">
        <span class="bento-tag">64 KB Address Space</span>
        <h3>Memory Grid &amp; Bulk Writer</h3>
        <p>Browse and edit all 65,536 memory locations (<code>0000h–FFFFh</code>) in hex or decimal, or use <strong>Write Data</strong> to inject hex streams, decimal arrays, or UTF-8 text.</p>
        <div class="shot-frame"><img src="tab_memory.png" alt="Memory Table" /></div>
      </article>

      <article class="bento-card" data-keywords="io ports input output peripheral hex decimal">
        <span class="bento-tag">Peripherals</span>
        <h3>I/O Port Matrix</h3>
        <p>Inspect and modify all 256 I/O ports (<code>00h–FFh</code>) live during program execution. Enter hex values directly (e.g., <code>1B</code> without trailing <code>h</code>).</p>
        <div class="shot-frame"><img src="tab_io.png" alt="IO Ports" /></div>
      </article>

      <article class="bento-card" data-keywords="stack push pop call ret sp pointer">
        <span class="bento-tag">Call &amp; Push Trace</span>
        <h3>Stack Inspector</h3>
        <p>Watch stack frames, pushed register pairs, and subroutine return addresses update dynamically as <code>PUSH</code>, <code>POP</code>, <code>CALL</code>, and <code>RET</code> execute.</p>
        <div class="shot-frame"><img src="tab_stack.png" alt="Stack Details" /></div>
      </article>

      <article class="bento-card" data-keywords="variables data db ds equ symbols watch">
        <span class="bento-tag">Symbol Watch</span>
        <h3>Variables &amp; Data View</h3>
        <p>Automatically lists variables declared in your source file so you can monitor live memory values by symbolic name while stepping.</p>
        <div class="shot-frame"><img src="tab_data.png" alt="Data Details" /></div>
      </article>

      <article class="bento-card" data-keywords="keypad instructions insert opcode syntax wizard">
        <span class="bento-tag">Rapid Authoring</span>
        <h3>Interactive 8085 Keypad</h3>
        <p>Point-and-click instruction keypad for inserting valid Intel 8085 mnemonics and operands without memorizing every opcode format.</p>
        <div class="shot-frame"><img src="tab_keypad.png" alt="Instruction Keypad" /></div>
      </article>

      <article class="bento-card" data-keywords="decimal hex conversion port memory quick update">
        <span class="bento-tag">Quick Utilities</span>
        <h3>Hex / Decimal Converter &amp; Probe</h3>
        <p>Convert values bidirectionally between decimal and hexadecimal and read or poke single I/O ports and memory addresses on the fly.</p>
        <div class="shot-frame"><img src="io.png" alt="Data Conversion and Access" /></div>
      </article>

      <article class="bento-card" data-keywords="toolbar open save print assemble execute step breakpoints">
        <span class="bento-tag">Command Bar</span>
        <h3>Execution &amp; Debug Toolbar</h3>
        <p>One-click controls for file management, assembling, running, stepping in/over/out, toggling breakpoints, and resetting simulator state.</p>
        <div class="shot-frame"><img src="toolbar.png" alt="Toolbar" /></div>
      </article>

      <article class="bento-card" data-keywords="listing hex machine code opcodes address print hardware">
        <span class="bento-tag">Machine Code</span>
        <h3>Assembler Hex Listing</h3>
        <p>Open <strong>Assembler → Show Listing</strong> to generate complete address-by-address hexadecimal machine opcodes ready for real 8085 trainer hardware.</p>
        <div class="shot-frame"><img src="assembler_listing.png" alt="Assembler Listing" /></div>
      </article>
    </section>

    <!-- ===================================================================
         GUIDELINES, PRO TIPS & POWER TRICKS
         =================================================================== -->
    <div class="section-head" id="guidelines">
      <div>
        <div class="eyebrow">Practical Mastery</div>
        <h2>Guidelines, Pro Tips &amp; Power Tricks</h2>
        <p>Essential workflows, hidden debugger capabilities, and syntax guidelines to write and debug 8085 programs faster.</p>
      </div>
      <div class="filter-pills" id="tipFilters">
        <button type="button" class="tip-filter-btn active" data-cat="all">All Tips (9)</button>
        <button type="button" class="tip-filter-btn" data-cat="syntax">Assembler &amp; Hex</button>
        <button type="button" class="tip-filter-btn" data-cat="debug">Live Debugging</button>
        <button type="button" class="tip-filter-btn" data-cat="memory">Memory &amp; I/O</button>
        <button type="button" class="tip-filter-btn" data-cat="ui">Themes &amp; Editor</button>
      </div>
    </div>

    <section class="tips-grid" id="tipsGrid">
      <article class="tip-card" data-cat="syntax">
        <div class="tip-head"><span class="tip-badge warn">Crucial Guideline</span></div>
        <h3>Leading Zero on Hex Literals (A–F)</h3>
        <p>In 8085 assembly source, any hexadecimal number beginning with <code>A–F</code> <strong>must start with a leading <code>0</code></strong>. Without <code>0</code>, the assembler parses <code>FFh</code> as a symbol or label name.</p>
        <div class="tip-code">MVI A, 0FFh    ; Valid (0FFh = 255)
LXI H, 0A000h  ; Valid (leading 0 before A)</div>
      </article>

      <article class="tip-card" data-cat="memory">
        <div class="tip-head"><span class="tip-badge">Input Guideline</span></div>
        <h3>Load Origin vs. Memory &amp; I/O Poke Boxes</h3>
        <p>The <strong>Load address</strong> field above the editor accepts hex origins like <code>4200h</code>. In the <strong>Memory</strong> and <strong>I/O</strong> address/value boxes, type raw hex digits directly <strong>without</strong> a trailing <code>h</code>.</p>
        <div class="tip-code">Load address : 4200h
I/O &amp; Memory : 1B   or   2050  (no 'h')</div>
      </article>

      <article class="tip-card" data-cat="debug">
        <div class="tip-head"><span class="tip-badge">Debugger Trick</span></div>
        <h3>Pause Before Instruction 1 with Ctrl + D</h3>
        <p><strong>Run (<code>Ctrl + X</code>)</strong> executes straight until <code>HLT</code> or a breakpoint. Use <strong>Debug (<code>Ctrl + D</code>)</strong> to assemble and pause cleanly at your entry address <em>before</em> the first opcode runs.</p>
        <div class="tip-code">[Ctrl + D] -&gt; PC = 4200h (Paused at entry)
[F5] Step In   |  [F6] Step Over CALL</div>
      </article>

      <article class="tip-card" data-cat="debug">
        <div class="tip-head"><span class="tip-badge">Power Trick</span></div>
        <h3>Catch Wild RAM Writes with Watchpoints</h3>
        <p>Click <strong>Watchpoints</strong> on the toolbar to monitor critical RAM addresses. Execution pauses automatically the exact cycle an instruction (<code>STA</code>, <code>MOV M,r</code>, <code>SHLD</code>, <code>PUSH</code>) writes there.</p>
        <div class="tip-code">Toolbar -&gt; Watchpoints -&gt; Add 4250h
Pauses on: STA 4250h / MOV M, A (HL=4250h)</div>
      </article>

      <article class="tip-card" data-cat="debug">
        <div class="tip-head"><span class="tip-badge">Speed Trick</span></div>
        <h3>Skip Delay Loops with Step Over &amp; Run to Cursor</h3>
        <p>Don't step manually through 255-iteration delay subroutines! Press <strong><code>F6</code> (Step Over)</strong> on a <code>CALL</code> instruction, or place your caret below a loop and press <strong><code>F4</code> (To Cursor)</strong>.</p>
        <div class="tip-code">CALL DELAY_1MS  ; Press F6 to run in 1 step
MVI  A, 01h     ; Or click here &amp; press F4</div>
      </article>

      <article class="tip-card" data-cat="memory">
        <div class="tip-head"><span class="tip-badge">Bulk Workflow</span></div>
        <h3>Populate Arrays Fast via Write Data...</h3>
        <p>In the <strong>Memory</strong> tab, click <strong>Write Data...</strong> to inject multi-byte test payloads in <strong>Hex</strong>, <strong>Decimal</strong>, or <strong>UTF-8 Text</strong> format with automatic <code>FFFFh</code> 16-bit boundary validation.</p>
        <div class="tip-code">Hex     : 2A FF 10 00 7F
Decimal : 42, 255, 16, 0, 127
Text    : ZT47-8085 READY</div>
      </article>

      <article class="tip-card" data-cat="syntax">
        <div class="tip-head"><span class="tip-badge">Safe Editing</span></div>
        <h3>Save-Time Validation &amp; Click-to-Jump Errors</h3>
        <p>Pressing <strong><code>Ctrl + S</code></strong> validates syntax and highlights gutter markers without resetting a paused debug session. Click any row in the bottom <strong>Diagnostics</strong> panel to jump straight to that line.</p>
        <div class="tip-code">Diagnostics Row Click -&gt; Jumps cursor to line
Examples Button       -&gt; Opens editable copy</div>
      </article>

      <article class="tip-card" data-cat="debug">
        <div class="tip-head"><span class="tip-badge">Safety Net</span></div>
        <h3>Responsive UI Even During Infinite Loops</h3>
        <p>Forgot <code>HLT</code> or wrote <code>LOOP: JMP LOOP</code>? Execution runs in bounded time slices so the window never locks up—click <strong>Pause</strong>, <strong>Stop</strong>, or press <strong><code>Ctrl + R</code></strong> anytime.</p>
        <div class="tip-code">Pause  -&gt; Inspect stuck PC &amp; flags live
Ctrl+R -&gt; Stop &amp; reset registers/flags</div>
      </article>

      <article class="tip-card" data-cat="ui">
        <div class="tip-head"><span class="tip-badge">Personalization</span></div>
        <h3>ZT47 Theme, Adaptive Top Bar &amp; Smooth Zoom</h3>
        <p>Open <strong>View → Theme</strong> to quick-switch between <strong>System</strong>, <strong>Light</strong>, <strong>Dark</strong>, <strong>High Contrast</strong>, <strong>ZT47</strong>, and the <strong>Top 10 Famous Themes</strong> (One Dark Pro, Dracula, Tokyo Night, Catppuccin, GitHub Theme, Gruvbox, Nord, Monokai Pro, Solarized, Night Owl), or open <strong>All Themes in Settings…</strong> to browse all <strong>25 built-in themes</strong>. The Windows top titlebar matches your theme live, and <code>Ctrl + Scroll</code> zooms <code>6–72 pt</code>.</p>
        <div class="tip-code">%LOCALAPPDATA%\az47-8085-sim\preferences.ini
Stores: Theme, Editor Font &amp; Keybindings</div>
      </article>
    </section>

    <!-- ===================================================================
         INTEL 8085 ASSEMBLY QUICK GUIDELINES, DIRECTIVES & IDIOMS
         =================================================================== -->
    <div class="section-head" id="asm-rules">
      <div>
        <div class="eyebrow">Language Cheat-Sheet</div>
        <h2>Intel 8085 Assembly Directives &amp; Classic Idioms</h2>
        <p>Supported assembler directives, number suffixes, and essential hardware flag behaviors every 8085 programmer should know.</p>
      </div>
    </div>

    <section class="rules-two-col">
      <div class="rule-panel">
        <h3>Assembler Directives &amp; Constants</h3>
        <ul class="rule-list">
          <li><strong><code>ORG 2000h</code></strong> — Sets the assembly address counter (or set <strong>Load address</strong> above the editor to relocate the whole program).</li>
          <li><strong><code>MAX EQU 0Ah</code></strong> — Defines a compile-time constant symbol usable in immediate operands (<code>CPI MAX</code>).</li>
          <li><strong><code>DATA: DB 10h, 20h, 0FFh</code></strong> — Allocates initialized bytes in RAM and registers <code>DATA</code> in the live <strong>Data / Variables</strong> watch tab.</li>
          <li><strong><code>BUFFER: DS 16</code></strong> — Reserves 16 bytes of storage at label <code>BUFFER</code> for runtime results.</li>
          <li><strong>Number Bases</strong> — Append <code>h</code> for Hex (<code>0A5h</code>), <code>b</code> for Binary (<code>11001010b</code>), or write plain Decimal (<code>200</code>). Comments start with <code>;</code>.</li>
        </ul>
      </div>

      <div class="rule-panel">
        <h3>Classic 8085 Pitfalls &amp; Pro Idioms</h3>
        <ul class="rule-list">
          <li><strong><code>INX</code> &amp; <code>DCX</code> Do NOT Modify Flags!</strong> — Unlike 8-bit <code>INR</code>/<code>DCR</code>, 16-bit <code>DCX B</code> never sets the Zero (<code>Z</code>) flag. For 16-bit loops, follow <code>DCX B</code> with <code>MOV A, B</code> → <code>ORA C</code> → <code>JNZ LOOP</code>.</li>
          <li><strong>Clear Accumulator &amp; Carry in 1 Byte</strong> — Use <code>XRA A</code> (1 byte, 4 T-states) to set <code>A = 00h</code> and clear <code>CY = 0</code> simultaneously (<code>MVI A, 00h</code> takes 2 bytes and does not clear Carry).</li>
          <li><strong>No Direct Memory-to-Memory Move</strong> — Opcode <code>76h</code> (where <code>MOV M, M</code> sits in the encoding matrix) is actually <strong><code>HLT</code></strong>! Always route memory copies through a register such as <code>A</code>.</li>
          <li><strong>Always End Execution with <code>HLT</code></strong> — Without <code>HLT</code>, the Program Counter keeps executing <code>00h</code> (<code>NOP</code>) bytes past your program into empty RAM.</li>
          <li><strong> Trainer Board Hex Opcodes (<code>Ctrl + L</code>)</strong> — Open <strong>Assembler → Show Listing</strong> to copy or print exact addresses and hex opcodes for entering onto physical 8085 lab kits.</li>
        </ul>
      </div>
    </section>

    <!-- ===================================================================
         AT THE END: INTERACTIVE APP OPTIONS TOUR
         =================================================================== -->
    <div class="section-head" id="options-tour">
      <div>
        <div class="eyebrow">Guided Interactive Walkthrough</div>
        <h2>Complete App Options &amp; Controls Tour</h2>
        <p>Explore every customization, hidden power-feature, and debugging option inside ZT47-8085-Sim. Use the glass tabs, buttons, or <kbd>←</kbd> <kbd>→</kbd> arrow keys.</p>
      </div>
    </div>

    <section class="tour-shell" aria-label="Interactive App Options Tour">
      <div class="tour-top-bar">
        <div class="tour-pills" id="tourPills"></div>
        <button type="button" class="glass-btn" id="autoPlayBtn">Auto-Tour ▶</button>
      </div>

      <div class="tour-progress-track">
        <div class="tour-progress-fill" id="tourProgressFill"></div>
      </div>

      <div id="tourStageHost"></div>

      <div class="tour-controls">
        <span id="tourStepCounter" style="color: var(--text-dim); font-size: 0.85rem; font-family: Consolas, monospace;">Stop 1 of 7</span>
        <div style="display: flex; gap: 10px;">
          <button type="button" class="glass-btn" id="prevTourBtn">← Previous Option</button>
          <button type="button" class="glass-btn primary" id="nextTourBtn">Next Option →</button>
        </div>
      </div>
    </section>

    <footer>
      <p>
        ZT47-8085-Sim Documentation • Adapted from GNUSim8085 User Guide (Copyright 2018 Onkar Shinde,
        <a href="https://creativecommons.org/licenses/by-sa/3.0/">CC BY-SA 3.0</a>) • Application licensed under GNU GPL v2+.
      </p>
    </footer>
  </main>

  <!-- Fullscreen Glass Image Lightbox -->
  <div class="lightbox" id="lightbox">
    <img id="lightboxImg" src="" alt="Expanded preview" />
  </div>

  <script>
    (function () {
      var tourStops = [
        {
          shortTitle: "Themes & Settings",
          menu: "View → Theme (Quick Switch) + All 25 Themes in Settings",
          title: "25 Built-In Themes: ZT47, Top 10 Famous & Live Titlebar Sync",
          lead: "Quick-switch between ZT47 Emerald, Light, Dark, and the Top 10 most famous developer themes right from View → Theme, or open All Themes in Settings… to filter and preview all 25 themes.",
          bullets: [
            "View → Theme puts ZT47, Light, Dark, and the Top 10 Famous Themes (One Dark Pro, Dracula, Tokyo Night, Catppuccin, GitHub Theme, Gruvbox, Nord, Monokai Pro, Solarized, Night Owl) one click away.",
            "Open File/View → All Themes in Settings… for a searchable 25-theme catalog with color swatches, instant live preview, and Restore ZT47 Default.",
            "Both the native window titlebar and your chosen palette update live and save instantly to %LOCALAPPDATA%\\az47-8085-sim\\preferences.ini."
          ],
          previewHtml:
            '<div class="mock-window-bar"><span>zt47 / az47-dark / az47-light</span><span>Selection: #165B37</span></div>' +
            '<div><span style="color:#8d969e;">0001</span>  <span style="color:#56d98e;font-weight:700;">MVI</span> A, <span class="mock-hl">5Ah ; Dark-Green Text Selection</span></div>' +
            '<div class="mock-exec"><span style="color:#a7f3d0;">0002</span>  <strong>INX</strong> H   <span style="opacity:0.8;">← Active Execution Line</span></div>' +
            '<div><span style="color:#8d969e;">0003</span>  <span style="color:#56d98e;font-weight:700;">HLT</span></div>'
        },
        {
          shortTitle: "Font & Smooth Zoom",
          menu: "Editor • Ctrl+Plus / Ctrl+Minus / Ctrl+Scroll",
          title: "Typography & Instant Mouse-Wheel Font Zoom",
          lead: "Scale assembly code from compact 6 pt overview up to 72 pt classroom projection size with zero lag and automatic persistence.",
          bullets: [
            "Hold Ctrl and roll your mouse wheel (or trackpad two-finger scroll) anywhere over the editor to zoom smoothly.",
            "Press Ctrl + = / Ctrl + + to zoom in, or Ctrl + - to zoom out.",
            "Font family, weight, and size persist automatically across restarts."
          ],
          previewHtml:
            '<div class="mock-window-bar"><span>preferences.ini → [Editor]</span><span>Range: 6pt – 72pt</span></div>' +
            '<div style="font-size:0.78rem;color:var(--text-dim);">Font = Consolas Bold 16</div>' +
            '<div style="font-size:1.18rem;color:#fff;padding:8px 0;"><strong>LXI</strong> H, <span style="color:#f2be8f;">4200h</span></div>' +
            '<div style="display:flex;gap:8px;flex-wrap:wrap;"><kbd>Ctrl + Scroll ↑</kbd><kbd>Ctrl + +</kbd><kbd>Ctrl + -</kbd></div>'
        },
        {
          shortTitle: "Custom Keybinds",
          menu: "Settings → Keybindings",
          title: "Remappable Keyboard Shortcuts Studio",
          lead: "Tailor every simulator and debugger shortcut to match your muscle memory without conflicting with standard text-editing keys.",
          bullets: [
            "Smart defaults out of the box: Ctrl+X (Assemble & Execute), Ctrl+D (Start Debug paused at entry), Ctrl+R (Reset All CPU state).",
            "Click any action in Settings → Keybindings and press a new key chord to rebind instantly.",
            "Includes one-click Reset to Defaults if you ever want a clean slate."
          ],
          previewHtml:
            '<div class="mock-window-bar"><span>Keybindings Dialog</span><span>Live Persistence</span></div>' +
            '<div style="display:flex;justify-content:space-between;padding:5px 0;"><span>Execute Program</span><kbd>Ctrl + X</kbd></div>' +
            '<div style="display:flex;justify-content:space-between;padding:5px 0;"><span>Start / Pause Debug</span><kbd>Ctrl + D</kbd></div>' +
            '<div style="display:flex;justify-content:space-between;padding:5px 0;"><span>Reset All Registers &amp; RAM</span><kbd>Ctrl + R</kbd></div>'
        },
        {
          shortTitle: "Assembler & Listing",
          menu: "Assembler → Assemble / Show Listing",
          title: "Load Origin, Save Validation & Hardware Hex Opcodes",
          lead: "Control exact memory placement and generate lab-ready hexadecimal machine code listings for physical 8085 microprocessor kits.",
          bullets: [
            "Set the 'Load me at' box (e.g., 4200h or 2000h) before assembling to relocate your program's starting address.",
            "Save-time validation checks syntax safely without corrupting an already loaded debug session.",
            "Use Assembler → Show Listing to inspect, copy, or print line-by-line addresses and hex opcodes."
          ],
          previewHtml:
            '<div class="mock-window-bar"><span>Assembler Listing</span><span>Origin: 4200h</span></div>' +
            '<div style="color:#a7f3d0;">Addr   Opcodes     Mnemonic</div>' +
            '<div>4200   <span class="mock-hl">3E 5A</span>       MVI A, 5Ah</div>' +
            '<div>4202   <span class="mock-hl">32 50 42</span>    STA 4250h</div>' +
            '<div>4205   <span class="mock-hl">76</span>          HLT</div>'
        },
        {
          shortTitle: "Live CPU Debugger",
          menu: "Debug Toolbar & Right Inspector Pane",
          title: "Step Execution, Breakpoints & Live Bus Trace",
          lead: "Step instruction-by-instruction while observing register mutations, 16-bit address wrap-around, and live disassembly.",
          bullets: [
            "Click the left editor gutter (or toggle breakpoint) on any instruction line to pause execution automatically.",
            "Every register or flag modified by the last instruction lights up in dark green for instant visual feedback.",
            "Bounded sliced execution keeps the UI responsive even if your 8085 program enters an infinite loop."
          ],
          previewHtml:
            '<div class="mock-window-bar"><span>CPU Inspector</span><span>State: DEBUG PAUSED</span></div>' +
            '<div class="mock-grid">' +
              '<div class="mock-reg changed"><small>PC</small>4202h</div>' +
              '<div class="mock-reg"><small>SP</small>FFFFh</div>' +
              '<div class="mock-reg changed"><small>ACC (A)</small>5Ah</div>' +
              '<div class="mock-reg"><small>HL</small>4250h</div>' +
              '<div class="mock-reg changed"><small>ZERO (Z)</small>0</div>' +
              '<div class="mock-reg"><small>CARRY (CY)</small>0</div>' +
            '</div>'
        },
        {
          shortTitle: "Memory Bulk Writer",
          menu: "Memory Tab → Write Data to Memory",
          title: "64 KB Memory Grid & Multi-Format Bulk Data Injector",
          lead: "Populate test vectors, lookup tables, or ASCII/UTF-8 strings into 8085 RAM in seconds with real-time boundary validation.",
          bullets: [
            "Jump to any 16-bit start address in the Memory tab and edit cells directly in Hex or Decimal columns.",
            "Click 'Write Data' to batch-write Hex bytes (2A FF 10), Decimal lists (42, 255), or raw Text strings at any address.",
            "Automatic bounds checking prevents accidental writes past FFFFh before modifying memory."
          ],
          previewHtml:
            '<div class="mock-window-bar"><span>Write Data to Memory</span><span>Addr: 0120h</span></div>' +
            '<div>Format: <span class="mock-hl">Hexadecimal / Decimal / UTF-8 Text</span></div>' +
            '<div style="padding:7px 10px;background:rgba(255,255,255,0.04);border-radius:8px;color:#d1fae5;">0120h:  48 65 6C 6C 6F 20 38 30 38 35 00</div>' +
            '<div style="color:#4ade80;font-size:0.78rem;">✓ 11 bytes validated within 0000h–FFFFh</div>'
        },
        {
          shortTitle: "I/O, Stack & Examples",
          menu: "File → Examples • I/O, Stack, Data & Keypad Tabs",
          title: "Peripheral Ports, Stack Frames & Built-In .asm Labs",
          lead: "Test IN/OUT peripheral interfacing and learn from 10 bundled classic 8085 algorithms that open as safe editable copies.",
          bullets: [
            "Open File → Examples (N-Queens, Binary Search, BCD-to-Binary, Sorting, Division, 16-bit Add) as safe working copies.",
            "Monitor and edit all 256 I/O ports (00h–FFh) in real time during IN and OUT instructions.",
            "Switch between Data, Stack, and Keypad tabs to watch variables, inspect return addresses, or insert instructions."
          ],
          previewHtml:
            '<div class="mock-window-bar"><span>Bundled 8085 Examples</span><span>Read-Safe Copy</span></div>' +
            '<div style="display:flex;flex-wrap:wrap;gap:6px;">' +
              '<span class="mock-hl">nqueens.asm</span>' +
              '<span class="mock-hl">binarysearch.asm</span>' +
              '<span class="mock-hl">sorting.asm</span>' +
              '<span class="mock-hl">bcd2bin.asm</span>' +
              '<span class="mock-hl">division.asm</span>' +
            '</div>' +
            '<div style="color:var(--text-muted);font-size:0.8rem;">First Save prompts for your own file location so originals stay pristine.</div>'
        }
      ];

      var currentIdx = 0;
      var autoTimer = null;
      var pillsHost = document.getElementById("tourPills");
      var stageHost = document.getElementById("tourStageHost");
      var progressFill = document.getElementById("tourProgressFill");
      var counterEl = document.getElementById("tourStepCounter");
      var autoBtn = document.getElementById("autoPlayBtn");

      function renderPills() {
        pillsHost.innerHTML = "";
        for (var i = 0; i < tourStops.length; i++) {
          (function (idx) {
            var btn = document.createElement("button");
            btn.type = "button";
            btn.className = "tour-step-btn" + (idx === currentIdx ? " active" : "");
            btn.innerHTML = '<span class="tour-step-num">0' + (idx + 1) + '</span> ' + tourStops[idx].shortTitle;
            btn.onclick = function () { stopAuto(); goToStop(idx); };
            pillsHost.appendChild(btn);
          })(i);
        }
      }

      function goToStop(idx) {
        currentIdx = (idx + tourStops.length) % tourStops.length;
        var s = tourStops[currentIdx];
        renderPills();
        progressFill.style.width = (((currentIdx + 1) / tourStops.length) * 100).toFixed(2) + "%";
        counterEl.textContent = "Option Tour Stop " + (currentIdx + 1) + " of " + tourStops.length;

        var bulletsHtml = "";
        for (var b = 0; b < s.bullets.length; b++) {
          bulletsHtml += '<li><span class="dot">✦</span><span>' + s.bullets[b] + '</span></li>';
        }

        stageHost.innerHTML =
          '<div class="tour-stage">' +
            '<div class="tour-info">' +
              '<div>' +
                '<span class="tour-menu-path">' + s.menu + '</span>' +
                '<h3>' + s.title + '</h3>' +
                '<p class="tour-lead" style="margin-top:8px;">' + s.lead + '</p>' +
              '</div>' +
              '<ul class="tour-bullets">' + bulletsHtml + '</ul>' +
            '</div>' +
            '<div class="tour-preview-glass">' + s.previewHtml + '</div>' +
          '</div>';
      }

      function stopAuto() {
        if (autoTimer) {
          clearInterval(autoTimer);
          autoTimer = null;
          autoBtn.textContent = "Auto-Tour ▶";
        }
      }

      autoBtn.onclick = function () {
        if (autoTimer) {
          stopAuto();
        } else {
          autoBtn.textContent = "Pause Tour ❚❚";
          autoTimer = setInterval(function () { goToStop(currentIdx + 1); }, 4200);
        }
      };

      document.getElementById("prevTourBtn").onclick = function () { stopAuto(); goToStop(currentIdx - 1); };
      document.getElementById("nextTourBtn").onclick = function () { stopAuto(); goToStop(currentIdx + 1); };

      document.addEventListener("keydown", function (e) {
        if (document.activeElement && document.activeElement.tagName === "INPUT") return;
        if (e.key === "ArrowRight") { stopAuto(); goToStop(currentIdx + 1); }
        else if (e.key === "ArrowLeft") { stopAuto(); goToStop(currentIdx - 1); }
        else if (e.key === "Escape") { document.getElementById("lightbox").classList.remove("open"); }
      });

      goToStop(0);

      // Instant Search Filter for Workbench Cards
      var searchInput = document.getElementById("moduleSearch");
      var cards = document.querySelectorAll(".bento-card");
      searchInput.addEventListener("input", function () {
        var q = searchInput.value.toLowerCase().trim();
        for (var i = 0; i < cards.length; i++) {
          var hay = (cards[i].textContent + " " + (cards[i].getAttribute("data-keywords") || "")).toLowerCase();
          cards[i].style.display = (!q || hay.indexOf(q) !== -1) ? "" : "none";
        }
      });

      // Category Filter Pills for Guidelines, Tips & Tricks
      var filterBtns = document.querySelectorAll(".tip-filter-btn");
      var tipCards = document.querySelectorAll(".tip-card");
      for (var f = 0; f < filterBtns.length; f++) {
        filterBtns[f].addEventListener("click", function () {
          var cat = this.getAttribute("data-cat");
          for (var k = 0; k < filterBtns.length; k++) filterBtns[k].classList.remove("active");
          this.classList.add("active");
          for (var m = 0; m < tipCards.length; m++) {
            var c = tipCards[m].getAttribute("data-cat");
            tipCards[m].style.display = (cat === "all" || c === cat) ? "" : "none";
          }
        });
      }

      // Fullscreen Lightbox for Screenshots
      var lb = document.getElementById("lightbox");
      var lbImg = document.getElementById("lightboxImg");
      var shots = document.querySelectorAll(".shot-frame img");
      for (var j = 0; j < shots.length; j++) {
        shots[j].addEventListener("click", function () {
          lbImg.src = this.getAttribute("src");
          lbImg.alt = this.getAttribute("alt");
          lb.classList.add("open");
        });
      }
      lb.addEventListener("click", function () { lb.classList.remove("open"); });
    })();
  </script>
</body>
</html>
'@

$finalHtml = $html.Replace('__INLINE_SVG__', $InlineSvg)
$outFile = Join-Path $HelpDest 'userguide.htm'
[System.IO.File]::WriteAllText($outFile, $finalHtml, [System.Text.Encoding]::UTF8)
$srcDocOut = Join-Path $RepoRoot 'doc\help\userguide.htm'
if ((Test-Path -LiteralPath (Split-Path -Parent $srcDocOut)) -and ($srcDocOut -ne $outFile)) {
    [System.IO.File]::WriteAllText($srcDocOut, $finalHtml, [System.Text.Encoding]::UTF8)
}
Write-Host ("Generated extra-glassy interactive User Guide: {0} ({1:N1} KB)" -f $outFile, ((Get-Item -LiteralPath $outFile).Length / 1KB))
