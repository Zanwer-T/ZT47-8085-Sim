Add-Type -AssemblyName System.Drawing

$DocsDir = Join-Path (Split-Path -Parent $PSScriptRoot) "docs"
$LogoPng = Join-Path $DocsDir "logo.png"

function New-RoundedPath([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
  $gp = New-Object System.Drawing.Drawing2D.GraphicsPath
  $d = $r * 2
  $gp.AddArc($x, $y, $d, $d, 180, 90)
  $gp.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
  $gp.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
  $gp.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
  $gp.CloseFigure()
  return $gp
}

function Color-Hex([string]$hex, [int]$alpha = 255) {
  $c = [System.Drawing.ColorTranslator]::FromHtml($hex)
  return [System.Drawing.Color]::FromArgb($alpha, $c.R, $c.G, $c.B)
}

function Init-Canvas([int]$w = 1200, [int]$h = 740, [string]$bg1 = "#030e09", [string]$bg2 = "#071f14") {
  $bmp = New-Object System.Drawing.Bitmap($w, $h)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $rect = New-Object System.Drawing.Rectangle(0, 0, $w, $h)
  $lg = New-Object System.Drawing.Drawing2D.LinearGradientBrush($rect, (Color-Hex $bg1), (Color-Hex $bg2), 35.0)
  $g.FillRectangle($lg, $rect)
  $lg.Dispose()

  # Subtle circuit grid
  $gridPen = New-Object System.Drawing.Pen((Color-Hex "#34d399" 14), 1)
  for ($gx = 0; $gx -lt $w; $gx += 40) { $g.DrawLine($gridPen, $gx, 0, $gx, $h) }
  for ($gy = 0; $gy -lt $h; $gy += 40) { $g.DrawLine($gridPen, 0, $gy, $w, $gy) }
  $gridPen.Dispose()
  return @{ Bmp = $bmp; G = $g }
}

$logoImg = [System.Drawing.Image]::FromFile($LogoPng)
$fontTitle = New-Object System.Drawing.Font("Segoe UI", 13, [System.Drawing.FontStyle]::Bold)
$fontSub   = New-Object System.Drawing.Font("Segoe UI", 10, [System.Drawing.FontStyle]::Bold)
$fontSmall = New-Object System.Drawing.Font("Segoe UI", 9.5, [System.Drawing.FontStyle]::Regular)
$fontHero  = New-Object System.Drawing.Font("Segoe UI", 20, [System.Drawing.FontStyle]::Bold)
$fontCode  = New-Object System.Drawing.Font("Consolas", 12, [System.Drawing.FontStyle]::Regular)
$fontCodeB = New-Object System.Drawing.Font("Consolas", 12, [System.Drawing.FontStyle]::Bold)

# ==========================================================================
# 1. showcase_zt47.png — ZT47 Emerald Workbench & Live Execution Trace
# ==========================================================================
$c1 = Init-Canvas 1200 740 "#030d08" "#082317"
$g = $c1.G
$winPath = New-RoundedPath 44 38 1112 664 18
$winBrush = New-Object System.Drawing.SolidBrush((Color-Hex "#05140d"))
$winPen = New-Object System.Drawing.Pen((Color-Hex "#1c593b"), 2)
$g.FillPath($winBrush, $winPath)
$g.DrawPath($winPen, $winPath)

# Titlebar (#071b12)
$tbRect = New-Object System.Drawing.RectangleF(45, 39, 1110, 48)
$g.FillRectangle((New-Object System.Drawing.SolidBrush((Color-Hex "#071b12"))), $tbRect)
$g.DrawImage($logoImg, 62, 49, 28, 28)
$g.DrawString("ZT47-8085-Sim — block_checksum.asm  [Theme: ZT47]", $fontTitle, (New-Object System.Drawing.SolidBrush((Color-Hex "#ecfdf5"))), 100, 51)
$g.DrawLine((New-Object System.Drawing.Pen((Color-Hex "#1c593b"), 1)), 45, 87, 1155, 87)

# Menu & Toolbar strip
$g.FillRectangle((New-Object System.Drawing.SolidBrush((Color-Hex "#081f15"))), 45, 88, 1110, 38)
$g.DrawString("File    Edit    View    Assembler    Debug    Reset    Help", $fontSmall, (New-Object System.Drawing.SolidBrush((Color-Hex "#a7f3d0"))), 64, 98)
$pillRun = New-RoundedPath 820 93 148 28 8
$g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex "#0e9f6e"))), $pillRun)
$g.DrawString("Assemble & Run (F9)", $fontSmall, [System.Drawing.Brushes]::White, 833, 98)
$pillStep = New-RoundedPath 980 93 152 28 8
$g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex "#0d3020"))), $pillStep)
$g.DrawPath((New-Object System.Drawing.Pen((Color-Hex "#34d399"), 1)), $pillStep)
$g.DrawString("Step Instruction (F5)", $fontSmall, (New-Object System.Drawing.SolidBrush((Color-Hex "#ecfdf5"))), 992, 98)

# Editor Pane
$edPath = New-RoundedPath 64 142 668 536 12
$g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex "#04110b"))), $edPath)
$g.DrawPath((New-Object System.Drawing.Pen((Color-Hex "#1c593b"), 1.5)), $edPath)
$g.FillRectangle((New-Object System.Drawing.SolidBrush((Color-Hex "#061810"))), 65, 143, 54, 534)

$lines = @(
  @("01", "; Intel 8085 16-Byte Array Checksum & Max Finder", "#52a882", $false),
  @("02", "        ORG  0800H", "#34d399", $false),
  @("03", "START:  LXI  H, 2050H      ; Base address of buffer", "#ecfdf5", $false),
  @("04", "        MVI  C, 10H        ; Count = 16 bytes", "#ecfdf5", $false),
  @("05", "        XRA  A             ; Clear Accumulator & Carry", "#ecfdf5", $false),
  @("06", "LOOP:   ADD  M             ; <-- Active PC Trace (0808H)", "#ecfdf5", $true),
  @("07", "        JNC  NEXT          ; Skip carry increment", "#ecfdf5", $false),
  @("08", "        INR  B             ; Count overflow carries", "#ecfdf5", $false),
  @("09", "NEXT:   INX  H             ; Advance HL memory pointer", "#ecfdf5", $false),
  @("10", "        DCR  C             ; Decrement byte counter", "#ecfdf5", $false),
  @("11", "        JNZ  LOOP          ; Continue until C == 0", "#ecfdf5", $false),
  @("12", "        STA  2070H         ; Store checksum result", "#ecfdf5", $false),
  @("13", "        HLT                ; Halt 8085 CPU cleanly", "#34d399", $false)
)

$y = 162
foreach ($ln in $lines) {
  if ($ln[3]) {
    $tr = New-RoundedPath 122 ($y - 3) 598 31 6
    $g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex "#145334"))), $tr)
    $g.DrawPath((New-Object System.Drawing.Pen((Color-Hex "#34d399"), 1)), $tr)
    $g.FillEllipse((New-Object System.Drawing.SolidBrush((Color-Hex "#34d399"))), 73, ($y + 5), 11, 11)
  }
  $g.DrawString($ln[0], $fontCode, (New-Object System.Drawing.SolidBrush((Color-Hex "#52a882"))), 86, $y)
  $fnt = if ($ln[3]) { $fontCodeB } else { $fontCode }
  $g.DrawString($ln[1], $fnt, (New-Object System.Drawing.SolidBrush((Color-Hex $ln[2]))), 130, $y)
  $y += 38
}

# Right Inspector Pane
$inPath = New-RoundedPath 750 142 386 536 12
$g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex "#071b12"))), $inPath)
$g.DrawPath((New-Object System.Drawing.Pen((Color-Hex "#1c593b"), 1.5)), $inPath)
$g.DrawString("LIVE CPU REGISTERS & BUS", $fontSub, (New-Object System.Drawing.SolidBrush((Color-Hex "#6ee7b7"))), 772, 160)

$regs = @(
  @("ACC (A)", "3EH", $true), @("PSW", "3E14H", $false),
  @("BC Pair", "010BH", $false), @("DE Pair", "0000H", $false),
  @("HL Pair", "2055H", $true), @("SP", "FFFFH", $false),
  @("PC", "0808H", $true), @("CLK Cycles", "148 T", $false)
)
for ($i = 0; $i -lt $regs.Count; $i++) {
  $col = $i % 2; $row = [math]::Floor($i / 2)
  $rx = 770 + ($col * 176); $ry = 196 + ($row * 62)
  $rp = New-RoundedPath $rx $ry 166 50 10
  $bgHex = if ($regs[$i][2]) { "#12482d" } else { "#0a2519" }
  $bdHex = if ($regs[$i][2]) { "#34d399" } else { "#1c593b" }
  $g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex $bgHex))), $rp)
  $g.DrawPath((New-Object System.Drawing.Pen((Color-Hex $bdHex), 1.2)), $rp)
  $g.DrawString($regs[$i][0], $fontSmall, (New-Object System.Drawing.SolidBrush((Color-Hex "#8ab8a3"))), ($rx + 12), ($ry + 7))
  $g.DrawString($regs[$i][1], $fontCodeB, (New-Object System.Drawing.SolidBrush((Color-Hex "#ecfdf5"))), ($rx + 12), ($ry + 24))
}

$g.DrawString("STATUS FLAGS (S  Z  AC  P  CY)", $fontSub, (New-Object System.Drawing.SolidBrush((Color-Hex "#6ee7b7"))), 772, 460)
$flags = @("S: 0", "Z: 0", "AC: 1", "P: 1", "CY: 0")
for ($fi = 0; $fi -lt 5; $fi++) {
  $fx = 770 + ($fi * 70)
  $fp = New-RoundedPath $fx 492 62 40 8
  $act = ($fi -eq 2 -or $fi -eq 3)
  $g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex ($(if ($act) { "#145334" } else { "#0a2519" }))))), $fp)
  $g.DrawPath((New-Object System.Drawing.Pen((Color-Hex ($(if ($act) { "#34d399" } else { "#1c593b" }))), 1)), $fp)
  $g.DrawString($flags[$fi], $fontCodeB, (New-Object System.Drawing.SolidBrush((Color-Hex "#ecfdf5"))), ($fx + 8), 501)
}

$stBox = New-RoundedPath 770 554 346 104 10
$g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex "#04110b"))), $stBox)
$g.DrawPath((New-Object System.Drawing.Pen((Color-Hex "#1c593b"), 1)), $stBox)
$g.DrawString("Assembler: 0 errors, 13 instructions", $fontSmall, (New-Object System.Drawing.SolidBrush((Color-Hex "#6ee7b7"))), 786, 570)
$g.DrawString("Breakpoint active at 0808H (Line 6)", $fontSmall, (New-Object System.Drawing.SolidBrush((Color-Hex "#a7f3d0"))), 786, 596)
$g.DrawString("Dark-Green trace & titlebar synced", $fontSmall, (New-Object System.Drawing.SolidBrush((Color-Hex "#8ab8a3"))), 786, 622)

$c1.Bmp.Save((Join-Path $DocsDir "showcase_zt47.png"), [System.Drawing.Imaging.ImageFormat]::Png)
$c1.G.Dispose(); $c1.Bmp.Dispose()

# ==========================================================================
# 2. showcase_contrast.png — Pure #000000 Pitch-Black High Contrast Mode
# ==========================================================================
$c2 = Init-Canvas 1200 740 "#000000" "#000000"
$g = $c2.G
$g.Clear([System.Drawing.Color]::Black)
$w2 = New-RoundedPath 44 38 1112 664 18
$g.FillPath([System.Drawing.Brushes]::Black, $w2)
$g.DrawPath((New-Object System.Drawing.Pen((Color-Hex "#00c853"), 2.5)), $w2)

$g.DrawImage($logoImg, 64, 50, 28, 28)
$g.DrawString("ZT47-8085-Sim — interrupt_isr.asm  [Theme: High Contrast • Pure #000000]", $fontTitle, (New-Object System.Drawing.SolidBrush((Color-Hex "#00ff66"))), 102, 52)
$g.DrawLine((New-Object System.Drawing.Pen((Color-Hex "#00b347"), 1.5)), 45, 90, 1155, 90)

$ed2 = New-RoundedPath 64 114 700 562 12
$g.FillPath([System.Drawing.Brushes]::Black, $ed2)
$g.DrawPath((New-Object System.Drawing.Pen((Color-Hex "#00b347"), 1.8)), $ed2)

$hcLines = @(
  "01   ; Pure Pitch-Black #000000 + Razor-Sharp Neon Green",
  "02           ORG   0800H",
  "03   INIT:   LXI   SP, FFFFH     ; Initialize Stack Pointer",
  "04           MVI   A, 0BH        ; Unmask RST 7.5, 6.5, 5.5",
  "05           SIM                 ; Set Interrupt Mask",
  "06           EI                  ; Enable 8085 Interrupts",
  "07   POLL:   IN    01H           ; <-- Selected / Active Trace",
  "08           CPI   80H           ; Threshold reached?",
  "09           JC    POLL          ; Keep sampling port 01H",
  "10           OUT   02H           ; Trigger actuator port 02H",
  "11           HLT                 ; Complete cycle"
)
$y = 140
for ($i = 0; $i -lt $hcLines.Count; $i++) {
  if ($i -eq 6) {
    $hl = New-RoundedPath 78 ($y - 4) 670 34 6
    $g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex "#00e65c"))), $hl)
    $g.DrawString($hcLines[$i], $fontCodeB, [System.Drawing.Brushes]::Black, 88, $y)
  } else {
    $colHex = if ($i -eq 0) { "#00c853" } elseif ($i -in @(1,10)) { "#00ff66" } else { "#39ff7a" }
    $g.DrawString($hcLines[$i], $fontCodeB, (New-Object System.Drawing.SolidBrush((Color-Hex $colHex))), 88, $y)
  }
  $y += 46
}

$in2 = New-RoundedPath 784 114 352 562 12
$g.FillPath([System.Drawing.Brushes]::Black, $in2)
$g.DrawPath((New-Object System.Drawing.Pen((Color-Hex "#00b347"), 1.8)), $in2)
$g.DrawString("HIGH CONTRAST INSPECTOR", $fontSub, (New-Object System.Drawing.SolidBrush((Color-Hex "#00ff66"))), 806, 134)

$hcCards = @(
  "ACC (A)        84H   [CHANGED]",
  "BC             0000H",
  "DE             0010H",
  "HL             2080H",
  "SP             FFFFH",
  "PC             080BH [ACTIVE]",
  "PORT 01H       84H   [INPUT]",
  "PORT 02H       84H   [OUTPUT]"
)
$ry = 176
foreach ($card in $hcCards) {
  $cp = New-RoundedPath 804 $ry 312 48 8
  $isHi = $card.Contains("[")
  $g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex ($(if ($isHi) { "#003314" } else { "#000000" }))))), $cp)
  $g.DrawPath((New-Object System.Drawing.Pen((Color-Hex ($(if ($isHi) { "#00ff66" } else { "#00b347" }))), 1.5)), $cp)
  $g.DrawString($card, $fontCodeB, (New-Object System.Drawing.SolidBrush((Color-Hex "#7dffaa"))), 818, ($ry + 13))
  $ry += 58
}

$c2.Bmp.Save((Join-Path $DocsDir "showcase_contrast.png"), [System.Drawing.Imaging.ImageFormat]::Png)
$c2.G.Dispose(); $c2.Bmp.Dispose()

# ==========================================================================
# 3. showcase_debugger.png — Two-Pass Assembler Listing & 64 KB RAM Watch
# ==========================================================================
$c3 = Init-Canvas 1200 740 "#04100b" "#092519"
$g = $c3.G
$w3 = New-RoundedPath 44 38 1112 664 18
$g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex "#061810"))), $w3)
$g.DrawPath((New-Object System.Drawing.Pen((Color-Hex "#226b48"), 2)), $w3)
$g.DrawImage($logoImg, 64, 50, 28, 28)
$g.DrawString("Assembler Machine-Code Listing (Ctrl+L) & 64 KB Memory Watch", $fontTitle, (New-Object System.Drawing.SolidBrush((Color-Hex "#ecfdf5"))), 102, 52)
$g.DrawLine((New-Object System.Drawing.Pen((Color-Hex "#1c593b"), 1)), 45, 90, 1155, 90)

# Left: Machine-code listing
$lp = New-RoundedPath 64 112 580 564 12
$g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex "#04110b"))), $lp)
$g.DrawPath((New-Object System.Drawing.Pen((Color-Hex "#1c593b"), 1.5)), $lp)
$g.DrawString("ADDRESS   OPCODES      MNEMONIC", $fontSub, (New-Object System.Drawing.SolidBrush((Color-Hex "#6ee7b7"))), 84, 130)

$lst = @(
  "0800H     21 50 20     LXI  H, 2050H",
  "0803H     0E 10        MVI  C, 10H",
  "0805H     AF           XRA  A",
  "0806H     86           ADD  M",
  "0807H     D2 0B 08     JNC  080BH",
  "080AH     04           INR  B",
  "080BH     23           INX  H",
  "080CH     0D           DCR  C",
  "080DH     C2 06 08     JNZ  0806H",
  "0810H     32 70 20     STA  2070H",
  "0813H     76           HLT"
)
$y = 172
foreach ($row in $lst) {
  if ($row.StartsWith("0806H")) {
    $hp = New-RoundedPath 76 ($y - 3) 554 32 6
    $g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex "#145334"))), $hp)
  }
  $g.DrawString($row, $fontCode, (New-Object System.Drawing.SolidBrush((Color-Hex "#ecfdf5"))), 86, $y)
  $y += 42
}

# Right: 64 KB Memory Inspector
$mp = New-RoundedPath 664 112 472 564 12
$g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex "#071b12"))), $mp)
$g.DrawPath((New-Object System.Drawing.Pen((Color-Hex "#1c593b"), 1.5)), $mp)
$g.DrawString("64 KB MEMORY & I/O PORT INSPECTOR", $fontSub, (New-Object System.Drawing.SolidBrush((Color-Hex "#6ee7b7"))), 686, 130)

$memRows = @(
  @("2050H", "12H   18", $false),
  @("2051H", "0AH   10", $false),
  @("2052H", "22H   34", $false),
  @("2053H", "05H   05", $false),
  @("2054H", "1CH   28", $false),
  @("2070H", "59H   89   [WRITTEN]", $true),
  @("PORT 00H", "00H   00", $false),
  @("PORT 01H", "3EH   62   [ACTIVE]", $true)
)
$my = 174
foreach ($m in $memRows) {
  $mr = New-RoundedPath 684 $my 432 50 8
  $g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex ($(if ($m[2]) { "#12482d" } else { "#0a2519" }))))), $mr)
  $g.DrawPath((New-Object System.Drawing.Pen((Color-Hex ($(if ($m[2]) { "#34d399" } else { "#1c593b" }))), 1)), $mr)
  $g.DrawString($m[0], $fontCodeB, (New-Object System.Drawing.SolidBrush((Color-Hex "#6ee7b7"))), 700, ($my + 14))
  $g.DrawString($m[1], $fontCode, (New-Object System.Drawing.SolidBrush((Color-Hex "#ecfdf5"))), 815, ($my + 14))
  $my += 60
}

$c3.Bmp.Save((Join-Path $DocsDir "showcase_debugger.png"), [System.Drawing.Imaging.ImageFormat]::Png)
$c3.G.Dispose(); $c3.Bmp.Dispose()

# ==========================================================================
# 4. showcase_installer.png — Cross-Platform Dark-Emerald Glassy Setup Wizard
# ==========================================================================
$c4 = Init-Canvas 1200 740 "#020b07" "#082619"
$g = $c4.G
$wiz = New-RoundedPath 110 70 980 600 22
$g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex "#05130d"))), $wiz)
$g.DrawPath((New-Object System.Drawing.Pen((Color-Hex "#34d399"), 2)), $wiz)

# Sidebar
$sb = New-RoundedPath 112 72 270 596 20
$g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex "#071b12"))), $sb)
$g.DrawLine((New-Object System.Drawing.Pen((Color-Hex "#174932"), 1.5)), 382, 72, 382, 668)
$g.DrawImage($logoImg, 138, 102, 54, 54)
$g.DrawString("ZT47-8085-Sim", $fontTitle, (New-Object System.Drawing.SolidBrush((Color-Hex "#ecfdf5"))), 204, 108)
$g.DrawString("v1.4.1 Setup", $fontSmall, (New-Object System.Drawing.SolidBrush((Color-Hex "#8ab8a3"))), 204, 132)

$wSteps = @(
  @("1.  Welcome & License", $true),
  @("2.  Install Options", $false),
  @("3.  Installing", $false),
  @("4.  Ready to Launch", $false)
)
$sy = 196
foreach ($ws in $wSteps) {
  $sp = New-RoundedPath 132 $sy 230 44 10
  if ($ws[1]) {
    $g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex "#103b28"))), $sp)
    $g.DrawPath((New-Object System.Drawing.Pen((Color-Hex "#34d399"), 1.2)), $sp)
    $g.DrawString($ws[0], $fontSub, (New-Object System.Drawing.SolidBrush((Color-Hex "#ecfdf5"))), 148, ($sy + 12))
  } else {
    $g.DrawString($ws[0], $fontSub, (New-Object System.Drawing.SolidBrush((Color-Hex "#6c9a85"))), 148, ($sy + 12))
  }
  $sy += 58
}

# Wizard main area
$hCard = New-RoundedPath 414 108 644 170 16
$g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex "#092016"))), $hCard)
$g.DrawPath((New-Object System.Drawing.Pen((Color-Hex "#1b593c"), 1.5)), $hCard)
$g.DrawImage($logoImg, 440, 140, 104, 104)
$g.DrawString("Welcome to ZT47-8085-Sim", $fontHero, (New-Object System.Drawing.SolidBrush((Color-Hex "#f0fdf4"))), 566, 138)
$g.DrawString("Native Graphical Setup Wizards & Uninstallers for:", $fontSmall, (New-Object System.Drawing.SolidBrush((Color-Hex "#a7f3d0"))), 568, 182)
$g.DrawString("Windows (.exe)  •  Linux (.run / .deb / .rpm)  •  macOS (.command / .pkg / .dmg)", $fontSmall, (New-Object System.Drawing.SolidBrush((Color-Hex "#6ee7b7"))), 568, 208)

$pCard = New-RoundedPath 414 300 644 268 16
$g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex "#092016"))), $pCard)
$g.DrawPath((New-Object System.Drawing.Pen((Color-Hex "#1b593c"), 1.5)), $pCard)
$g.DrawString("Unified Cross-Platform Studio Features", $fontTitle, (New-Object System.Drawing.SolidBrush((Color-Hex "#d1fae5"))), 440, 322)
$feats = @(
  "✓  17 Built-In Themes (ZT47 Emerald, Pitch-Black High Contrast, Dark & Light)",
  "✓  Dynamic OS Titlebar Coloring (Windows DWM, Linux GTK3, macOS Cocoa)",
  "✓  Two-Pass 8085 Macro Assembler, Live Registers, Flags & 64 KB RAM Watch",
  "✓  Offline Interactive HTML User Guide & 7-Stop App Options Tour (F1)",
  "✓  Per-User or System-Wide Installation with Clean Graphical Uninstaller"
)
$fy = 366
foreach ($ft in $feats) {
  $g.DrawString($ft, $fontSmall, (New-Object System.Drawing.SolidBrush((Color-Hex "#ecfdf5"))), 442, $fy)
  $fy += 36
}

$btnNext = New-RoundedPath 892 594 166 48 12
$g.FillPath((New-Object System.Drawing.SolidBrush((Color-Hex "#0e9f6e"))), $btnNext)
$g.DrawPath((New-Object System.Drawing.Pen((Color-Hex "#6ee7b7"), 1.2)), $btnNext)
$g.DrawString("Finish & Launch", $fontTitle, [System.Drawing.Brushes]::White, 908, 605)

$c4.Bmp.Save((Join-Path $DocsDir "showcase_installer.png"), [System.Drawing.Imaging.ImageFormat]::Png)
$c4.G.Dispose(); $c4.Bmp.Dispose()

$logoImg.Dispose()
Write-Output "Generated 4 HiDPI showcase PNGs in $DocsDir"
