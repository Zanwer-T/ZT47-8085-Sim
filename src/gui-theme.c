/* SPDX-License-Identifier: GPL-2.0-or-later
 * Created for AZ47 8085 Sim on 2026-12-09.
 */

#include "gui-theme.h"
#include "support.h"
#ifdef G_OS_WIN32
#include <windows.h>
#include <dwmapi.h>
__declspec(dllimport) HWND gdk_win32_window_get_handle (GdkWindow *window);
#else
#include <dlfcn.h>
#endif

typedef enum
{
  THEME_SYSTEM,
  THEME_LIGHT,
  THEME_DARK,
  THEME_ZT47,
  THEME_CONTRAST,
  THEME_MIDNIGHT,
  THEME_AMBER,
  THEME_SOLARIZED,
  THEME_FOREST,
  THEME_PLUM,
  THEME_ROSEWOOD,
  THEME_ARCTIC,
  THEME_COFFEE,
  THEME_NORDIC,
  THEME_GRUVBOX,
  THEME_PHOSPHOR,
  THEME_SEPIA
} Theme;

static const GtkRadioActionEntry theme_actions[] = {
  { "ThemeSystem", NULL, N_("_System"), NULL, NULL, THEME_SYSTEM },
  { "ThemeLight", NULL, N_("_Light"), NULL, NULL, THEME_LIGHT },
  { "ThemeDark", NULL, N_("_Dark"), NULL, NULL, THEME_DARK },
  { "ThemeZT47", NULL, N_("_ZT47"), NULL, NULL, THEME_ZT47 },
  { "ThemeContrast", NULL, N_("_High Contrast"), NULL, NULL, THEME_CONTRAST },
  { "ThemeMidnight", NULL, N_("_Midnight Blue"), NULL, NULL, THEME_MIDNIGHT },
  { "ThemeAmber", NULL, N_("_Amber Terminal"), NULL, NULL, THEME_AMBER },
  { "ThemeSolarized", NULL, N_("Solarized Ligh_t"), NULL, NULL, THEME_SOLARIZED },
  { "ThemeForest", NULL, N_("_Forest"), NULL, NULL, THEME_FOREST },
  { "ThemePlum", NULL, N_("_Plum"), NULL, NULL, THEME_PLUM },
  { "ThemeRosewood", NULL, N_("_Rosewood"), NULL, NULL, THEME_ROSEWOOD },
  { "ThemeArctic", NULL, N_("Arct_ic"), NULL, NULL, THEME_ARCTIC },
  { "ThemeCoffee", NULL, N_("_Coffee"), NULL, NULL, THEME_COFFEE },
  { "ThemeNordic", NULL, N_("_Nordic Frost"), NULL, NULL, THEME_NORDIC },
  { "ThemeGruvbox", NULL, N_("_Gruvbox Warm"), NULL, NULL, THEME_GRUVBOX },
  { "ThemePhosphor", NULL, N_("Phosph_or Green"), NULL, NULL, THEME_PHOSPHOR },
  { "ThemeSepia", NULL, N_("Paper S_epia"), NULL, NULL, THEME_SEPIA }
};

static const struct {
  const gchar *key;
  const gchar *scheme;
  const gchar *execution_bg;
  const gchar *execution_fg;
  gboolean dark;
  guint32 caption_bg;
  guint32 caption_fg;
  guint32 border_rgb;
} themes[] = {
  [THEME_SYSTEM]    = { "system",          NULL,              NULL,      NULL,      FALSE, 0xf1f3f5, 0x1b2226, 0xb8c0c7 },
  [THEME_LIGHT]     = { "light",           "az47-light",      "#cde8d8", "#0b3d22", FALSE, 0xf1f3f5, 0x1b2226, 0xb8c0c7 },
  [THEME_DARK]      = { "dark",            "az47-dark",       "#164a2e", "#ecfdf3", TRUE,  0x1e2226, 0xe8ecee, 0x3a4046 },
  [THEME_ZT47]      = { "zt47",            "zt47-emerald",    "#145334", "#ecfdf5", TRUE,  0x071b12, 0xecfdf5, 0x1c593b },
  [THEME_CONTRAST]  = { "high-contrast",   "az47-contrast",   "#004d1f", "#7dffaa", TRUE,  0x000000, 0x00ff66, 0x00c853 },
  [THEME_MIDNIGHT]  = { "midnight-blue",   "zt47-midnight",   "#284d72", "#f0f8ff", TRUE,  0x1b2940, 0xeaf1ff, 0x58708f },
  [THEME_AMBER]     = { "amber-terminal",  "zt47-amber",      "#553815", "#fff1c4", TRUE,  0x2c2110, 0xffe1a0, 0x946d37 },
  [THEME_SOLARIZED] = { "solarized-light", "zt47-solarized",  "#d5e7df", "#17433e", FALSE, 0xeee8d5, 0x324c56, 0x7a8a85 },
  [THEME_FOREST]    = { "forest",          "zt47-forest",     "#3a5441", "#edfbe7", TRUE,  0x203027, 0xe6f2e8, 0x597966 },
  [THEME_PLUM]      = { "plum",            "zt47-plum",       "#54345f", "#ffeaff", TRUE,  0x31243d, 0xf4eafa, 0x805f90 },
  [THEME_ROSEWOOD]  = { "rosewood",        "zt47-rosewood",   "#ecd1cc", "#642239", FALSE, 0xf3e0dc, 0x4a2e37, 0x9f6972 },
  [THEME_ARCTIC]    = { "arctic",          "zt47-arctic",     "#c4e1ee", "#193b4f", FALSE, 0xdfedf5, 0x1f3b52, 0x6d8eaa },
  [THEME_COFFEE]    = { "coffee",          "zt47-coffee",     "#633f35", "#fff2e8", TRUE,  0x342725, 0xf7ede4, 0x917168 },
  [THEME_NORDIC]    = { "nordic-frost",    "zt47-nordic",     "#334d66", "#eff8ff", TRUE,  0x283040, 0xeceff4, 0x596b88 },
  [THEME_GRUVBOX]   = { "gruvbox-warm",    "zt47-gruvbox",    "#504945", "#fbf1c7", TRUE,  0x282828, 0xebdbb2, 0x665c54 },
  [THEME_PHOSPHOR]  = { "phosphor-green",  "zt47-phosphor",   "#204a30", "#e4ffea", TRUE,  0x132419, 0x9ef7b2, 0x3a754d },
  [THEME_SEPIA]     = { "paper-sepia",     "zt47-sepia",      "#e8d6b9", "#23190f", FALSE, 0xefe7d6, 0x2c241b, 0x9c896d }
};

static const gchar * const palette_css[] = {
  "@define-color az47_panel shade(@theme_bg_color, 0.97);"
  "@define-color az47_border mix(@theme_bg_color, @theme_fg_color, 0.28);"
  "@define-color az47_accent #165b37;"
  "@define-color az47_change mix(@theme_base_color, #165b37, 0.22);"
  "@define-color az47_changed_text @theme_text_color;"
  "@define-color zt47_box_bg @theme_base_color;"
  "@define-color zt47_selected_bg #165b37;"
  "@define-color zt47_selected_fg #ffffff;"
  "@define-color zt47_memory_used_bg mix(@theme_base_color, #165b37, 0.12);"
  "@define-color zt47_memory_used_fg @theme_text_color;",

  "@define-color az47_panel #f1f3f5;"
  "@define-color az47_border #b8c0c7;"
  "@define-color az47_accent #145a35;"
  "@define-color az47_change #cde8d8;"
  "@define-color az47_changed_text #0b3d22;"
  "@define-color zt47_base #fcfdfd;"
  "@define-color zt47_box_bg #ffffff;"
  "@define-color zt47_fg #1b2226;"
  "@define-color zt47_selected_bg #165b37;"
  "@define-color zt47_selected_fg #ffffff;"
  "@define-color zt47_error #b02330;"
  "@define-color zt47_memory_used_bg #e6f2eb;"
  "@define-color zt47_memory_used_fg #123d25;"
  "@define-color zt47_editor_bg #fcfdfd;"
  "@define-color zt47_editor_fg #1b2226;"
  "@define-color zt47_gutter_bg #f1f3f5;"
  "@define-color zt47_gutter_fg #5c666d;",

  "@define-color az47_panel #1e2226;"
  "@define-color az47_border #3a4046;"
  "@define-color az47_accent #4ade80;"
  "@define-color az47_change #164a2e;"
  "@define-color az47_changed_text #ecfdf3;"
  "@define-color zt47_base #14171a;"
  "@define-color zt47_box_bg #181c20;"
  "@define-color zt47_fg #e8ecee;"
  "@define-color zt47_selected_bg #185c37;"
  "@define-color zt47_selected_fg #ffffff;"
  "@define-color zt47_error #ff9aa2;"
  "@define-color zt47_memory_used_bg #182c21;"
  "@define-color zt47_memory_used_fg #e8ecee;"
  "@define-color zt47_editor_bg #14171a;"
  "@define-color zt47_editor_fg #e8ecee;"
  "@define-color zt47_gutter_bg #1b1f23;"
  "@define-color zt47_gutter_fg #8d969e;",

  /* THEME_ZT47 — Web-inspired Deep Emerald Crystal Glass */
  "@define-color az47_panel #071b12;"
  "@define-color az47_border #1c593b;"
  "@define-color az47_accent #34d399;"
  "@define-color az47_change #12482d;"
  "@define-color az47_changed_text #ecfdf5;"
  "@define-color zt47_base #05140d;"
  "@define-color zt47_box_bg #0a2519;"
  "@define-color zt47_fg #ecfdf5;"
  "@define-color zt47_selected_bg #165b37;"
  "@define-color zt47_selected_fg #ffffff;"
  "@define-color zt47_error #fca5a5;"
  "@define-color zt47_memory_used_bg #0d3020;"
  "@define-color zt47_memory_used_fg #a7f3d0;"
  "@define-color zt47_editor_bg #04110b;"
  "@define-color zt47_editor_fg #ecfdf5;"
  "@define-color zt47_gutter_bg #061810;"
  "@define-color zt47_gutter_fg #52a882;",

  /* THEME_CONTRAST — Pure Pitch-Black #000000 with High-Contrast Green Text & Highlights */
  "@define-color az47_panel #000000;"
  "@define-color az47_border #00b347;"
  "@define-color az47_accent #00ff66;"
  "@define-color az47_change #004d1f;"
  "@define-color az47_changed_text #7dffaa;"
  "@define-color zt47_base #000000;"
  "@define-color zt47_box_bg #000000;"
  "@define-color zt47_fg #39ff7a;"
  "@define-color zt47_selected_bg #00e65c;"
  "@define-color zt47_selected_fg #000000;"
  "@define-color zt47_error #ff4d4d;"
  "@define-color zt47_memory_used_bg #002910;"
  "@define-color zt47_memory_used_fg #7dffaa;"
  "@define-color zt47_editor_bg #000000;"
  "@define-color zt47_editor_fg #39ff7a;"
  "@define-color zt47_gutter_bg #000000;"
  "@define-color zt47_gutter_fg #00c853;",

  "@define-color az47_panel #1b2940;"
  "@define-color az47_border #58708f;"
  "@define-color az47_accent #9dd0ff;"
  "@define-color az47_change #284d72;"
  "@define-color az47_changed_text #f0f8ff;"
  "@define-color zt47_base #121c2f;"
  "@define-color zt47_box_bg #142035;"
  "@define-color zt47_fg #eaf1ff;"
  "@define-color zt47_selected_bg #255387;"
  "@define-color zt47_selected_fg #ffffff;"
  "@define-color zt47_error #ffb2be;"
  "@define-color zt47_memory_used_bg #253951;"
  "@define-color zt47_memory_used_fg #eaf1ff;"
  "@define-color zt47_editor_bg #121c2f;"
  "@define-color zt47_editor_fg #eaf1ff;"
  "@define-color zt47_gutter_bg #1b2940;"
  "@define-color zt47_gutter_fg #a9bcd7;",

  "@define-color az47_panel #2c2110;"
  "@define-color az47_border #946d37;"
  "@define-color az47_accent #ffd176;"
  "@define-color az47_change #553815;"
  "@define-color az47_changed_text #fff1c4;"
  "@define-color zt47_base #19160f;"
  "@define-color zt47_box_bg #20190f;"
  "@define-color zt47_fg #ffe1a0;"
  "@define-color zt47_selected_bg #674518;"
  "@define-color zt47_selected_fg #fff4d6;"
  "@define-color zt47_error #ffb1ab;"
  "@define-color zt47_memory_used_bg #352a18;"
  "@define-color zt47_memory_used_fg #ffe1a0;"
  "@define-color zt47_editor_bg #19160f;"
  "@define-color zt47_editor_fg #ffe1a0;"
  "@define-color zt47_gutter_bg #2c2110;"
  "@define-color zt47_gutter_fg #d0ad72;",

  "@define-color az47_panel #eee8d5;"
  "@define-color az47_border #7a8a85;"
  "@define-color az47_accent #155775;"
  "@define-color az47_change #d5e7df;"
  "@define-color az47_changed_text #17433e;"
  "@define-color zt47_base #fdf6e3;"
  "@define-color zt47_box_bg #fdf8ea;"
  "@define-color zt47_fg #324c56;"
  "@define-color zt47_selected_bg #185d7b;"
  "@define-color zt47_selected_fg #ffffff;"
  "@define-color zt47_error #a62931;"
  "@define-color zt47_memory_used_bg #ebe7d5;"
  "@define-color zt47_memory_used_fg #324c56;"
  "@define-color zt47_editor_bg #fdf6e3;"
  "@define-color zt47_editor_fg #324c56;"
  "@define-color zt47_gutter_bg #eee8d5;"
  "@define-color zt47_gutter_fg #4b666a;",

  "@define-color az47_panel #203027;"
  "@define-color az47_border #597966;"
  "@define-color az47_accent #a8dea9;"
  "@define-color az47_change #3a5441;"
  "@define-color az47_changed_text #edfbe7;"
  "@define-color zt47_base #141f18;"
  "@define-color zt47_box_bg #17241c;"
  "@define-color zt47_fg #e6f2e8;"
  "@define-color zt47_selected_bg #376246;"
  "@define-color zt47_selected_fg #ffffff;"
  "@define-color zt47_error #ffb4ab;"
  "@define-color zt47_memory_used_bg #2b3e31;"
  "@define-color zt47_memory_used_fg #e0f2d8;"
  "@define-color zt47_editor_bg #141f18;"
  "@define-color zt47_editor_fg #e6f2e8;"
  "@define-color zt47_gutter_bg #203027;"
  "@define-color zt47_gutter_fg #a7beac;",

  "@define-color az47_panel #31243d;"
  "@define-color az47_border #805f90;"
  "@define-color az47_accent #e3baff;"
  "@define-color az47_change #54345f;"
  "@define-color az47_changed_text #ffeaff;"
  "@define-color zt47_base #211829;"
  "@define-color zt47_box_bg #261b30;"
  "@define-color zt47_fg #f4eafa;"
  "@define-color zt47_selected_bg #645080;"
  "@define-color zt47_selected_fg #ffffff;"
  "@define-color zt47_error #ffb4be;"
  "@define-color zt47_memory_used_bg #3e2f48;"
  "@define-color zt47_memory_used_fg #f1e4fa;"
  "@define-color zt47_editor_bg #211829;"
  "@define-color zt47_editor_fg #f4eafa;"
  "@define-color zt47_gutter_bg #31243d;"
  "@define-color zt47_gutter_fg #beabd0;",

  "@define-color az47_panel #f3e0dc;"
  "@define-color az47_border #9f6972;"
  "@define-color az47_accent #833449;"
  "@define-color az47_change #ecd1cc;"
  "@define-color az47_changed_text #642239;"
  "@define-color zt47_base #fff2ef;"
  "@define-color zt47_box_bg #fff6f4;"
  "@define-color zt47_fg #4a2e37;"
  "@define-color zt47_selected_bg #873d53;"
  "@define-color zt47_selected_fg #ffffff;"
  "@define-color zt47_error #a62338;"
  "@define-color zt47_memory_used_bg #f5e4df;"
  "@define-color zt47_memory_used_fg #52333a;"
  "@define-color zt47_editor_bg #fff2ef;"
  "@define-color zt47_editor_fg #4a2e37;"
  "@define-color zt47_gutter_bg #f3e0dc;"
  "@define-color zt47_gutter_fg #73505b;",

  "@define-color az47_panel #dfedf5;"
  "@define-color az47_border #6d8eaa;"
  "@define-color az47_accent #18587d;"
  "@define-color az47_change #c4e1ee;"
  "@define-color az47_changed_text #193b4f;"
  "@define-color zt47_base #f4fbff;"
  "@define-color zt47_box_bg #f8fcff;"
  "@define-color zt47_fg #1f3b52;"
  "@define-color zt47_selected_bg #266084;"
  "@define-color zt47_selected_fg #ffffff;"
  "@define-color zt47_error #982735;"
  "@define-color zt47_memory_used_bg #e4f0f8;"
  "@define-color zt47_memory_used_fg #24465c;"
  "@define-color zt47_editor_bg #f4fbff;"
  "@define-color zt47_editor_fg #1f3b52;"
  "@define-color zt47_gutter_bg #dfedf5;"
  "@define-color zt47_gutter_fg #486478;",

  "@define-color az47_panel #342725;"
  "@define-color az47_border #917168;"
  "@define-color az47_accent #f3b99d;"
  "@define-color az47_change #633f35;"
  "@define-color az47_changed_text #fff2e8;"
  "@define-color zt47_base #241b1a;"
  "@define-color zt47_box_bg #2a201e;"
  "@define-color zt47_fg #f7ede4;"
  "@define-color zt47_selected_bg #735044;"
  "@define-color zt47_selected_fg #fff5ee;"
  "@define-color zt47_error #ffb7b4;"
  "@define-color zt47_memory_used_bg #463631;"
  "@define-color zt47_memory_used_fg #faeadc;"
  "@define-color zt47_editor_bg #241b1a;"
  "@define-color zt47_editor_fg #f7ede4;"
  "@define-color zt47_gutter_bg #342725;"
  "@define-color zt47_gutter_fg #c6aba1;",

  "@define-color az47_panel #283040;"
  "@define-color az47_border #596b88;"
  "@define-color az47_accent #88c0d0;"
  "@define-color az47_change #334d66;"
  "@define-color az47_changed_text #eff8ff;"
  "@define-color zt47_base #1e2430;"
  "@define-color zt47_box_bg #212836;"
  "@define-color zt47_fg #eceff4;"
  "@define-color zt47_selected_bg #3b5b8c;"
  "@define-color zt47_selected_fg #ffffff;"
  "@define-color zt47_error #ff9ea8;"
  "@define-color zt47_memory_used_bg #2f3b4f;"
  "@define-color zt47_memory_used_fg #eceff4;"
  "@define-color zt47_editor_bg #1e2430;"
  "@define-color zt47_editor_fg #eceff4;"
  "@define-color zt47_gutter_bg #283040;"
  "@define-color zt47_gutter_fg #a5b4cb;",

  "@define-color az47_panel #282828;"
  "@define-color az47_border #665c54;"
  "@define-color az47_accent #fabd2f;"
  "@define-color az47_change #504945;"
  "@define-color az47_changed_text #fbf1c7;"
  "@define-color zt47_base #1d2021;"
  "@define-color zt47_box_bg #212324;"
  "@define-color zt47_fg #ebdbb2;"
  "@define-color zt47_selected_bg #665c54;"
  "@define-color zt47_selected_fg #fff8e3;"
  "@define-color zt47_error #fb4934;"
  "@define-color zt47_memory_used_bg #32302f;"
  "@define-color zt47_memory_used_fg #ebdbb2;"
  "@define-color zt47_editor_bg #1d2021;"
  "@define-color zt47_editor_fg #ebdbb2;"
  "@define-color zt47_gutter_bg #282828;"
  "@define-color zt47_gutter_fg #bdae93;",

  "@define-color az47_panel #132419;"
  "@define-color az47_border #3a754d;"
  "@define-color az47_accent #6dff9e;"
  "@define-color az47_change #204a30;"
  "@define-color az47_changed_text #e4ffea;"
  "@define-color zt47_base #0c1610;"
  "@define-color zt47_box_bg #0f1c14;"
  "@define-color zt47_fg #9ef7b2;"
  "@define-color zt47_selected_bg #23693c;"
  "@define-color zt47_selected_fg #f2fff5;"
  "@define-color zt47_error #ff9c9c;"
  "@define-color zt47_memory_used_bg #183222;"
  "@define-color zt47_memory_used_fg #b5f9c4;"
  "@define-color zt47_editor_bg #0c1610;"
  "@define-color zt47_editor_fg #9ef7b2;"
  "@define-color zt47_gutter_bg #132419;"
  "@define-color zt47_gutter_fg #74c989;",

  "@define-color az47_panel #efe7d6;"
  "@define-color az47_border #9c896d;"
  "@define-color az47_accent #8a3b12;"
  "@define-color az47_change #e8d6b9;"
  "@define-color az47_changed_text #23190f;"
  "@define-color zt47_base #fbf7ef;"
  "@define-color zt47_box_bg #fdfaf4;"
  "@define-color zt47_fg #2c241b;"
  "@define-color zt47_selected_bg #7d4620;"
  "@define-color zt47_selected_fg #ffffff;"
  "@define-color zt47_error #9e211b;"
  "@define-color zt47_memory_used_bg #eee3ce;"
  "@define-color zt47_memory_used_fg #2c241b;"
  "@define-color zt47_editor_bg #fbf7ef;"
  "@define-color zt47_editor_fg #2c241b;"
  "@define-color zt47_gutter_bg #efe7d6;"
  "@define-color zt47_gutter_fg #5f5140;"
};

G_STATIC_ASSERT (G_N_ELEMENTS (themes) == G_N_ELEMENTS (palette_css));

/* Explicit editor canvas and gutter colors so Adwaita never overrides GtkSourceView schemes. */
static const gchar editor_scheme_css[] =
  "textview.zt47-editor, textview.zt47-editor text {"
  "  background-color: @zt47_editor_bg; color: @zt47_editor_fg; }"
  "textview.zt47-editor border {"
  "  background-color: @zt47_gutter_bg; color: @zt47_gutter_fg; }";

/* Extend the native GTK palette across all named color schemes. */
static const gchar custom_css[] =
  "window.background, dialog.background, .zt47-workbench {"
  "  background-color: @az47_panel; color: @zt47_fg; }"
  "scrolledwindow, viewport {"
  "  background-color: transparent; color: @zt47_fg; }"
  ".zt47-table-frame, .zt47-table-frame viewport {"
  "  background-color: @zt47_base; color: @zt47_fg; }"
  "label { color: inherit; }"
  ".zt47-sidebar, .zt47-sidebar viewport {"
  "  background-color: @az47_panel; color: @zt47_fg; }"
  ".zt47-command-bar, .zt47-nav, .zt47-diagnostics, .zt47-utilities, .zt47-statusbar,"
  " statusbar, notebook, notebook > stack, notebook > header, menubar, menu, popover, tooltip {"
  "  background-color: @az47_panel; color: @zt47_fg; }"
  "menubar { border: none; box-shadow: none; }"
  "button, entry, combobox button, spinbutton {"
  "  background-image: none; background-color: @az47_panel;"
  "  border: 1px solid @az47_border; color: @zt47_fg; box-shadow: none; outline-style: none; }"
  "entry { background-color: @zt47_base; }"
  "treeview.view header button {"
  "  background-image: none; background-color: @az47_panel;"
  "  border-color: @az47_border; color: @zt47_fg; box-shadow: none; outline-style: none; }"
  "treeview.view header button label { color: @zt47_fg; font-weight: bold; }"
  "button.suggested-action:not(:disabled) {"
  "  background-image: none; background-color: @zt47_selected_bg;"
  "  border-color: @az47_accent; color: @zt47_selected_fg; font-weight: bold; }"
  "button.suggested-action:not(:disabled):hover {"
  "  background-color: @az47_change; color: @az47_changed_text; }"
  "button:hover, menuitem:hover, notebook tab:hover {"
  "  background-color: @az47_change; color: @az47_changed_text; }"
  "button:disabled, entry:disabled, menuitem:disabled {"
  "  border-color: mix(@az47_border, @az47_panel, 0.45);"
  "  color: mix(@zt47_fg, @az47_panel, 0.48); }"
  "button:active, button:checked, menuitem:selected, notebook tab:checked,"
  " selection, text selection, textview text selection, textview.zt47-editor text selection,"
  " entry selection, label selection, treeview.view:selected, treeview.view:selected:focus, row:selected {"
  "  background-color: @zt47_selected_bg; color: @zt47_selected_fg; }"
  "treeview.view, list {"
  "  background-color: @zt47_base; color: @zt47_fg; }"
  "textview.zt47-write-data, textview.zt47-write-data text {"
  "  background-color: @zt47_base; color: @zt47_fg; }"
  "entry.error, label.error { color: @zt47_error; }";

static const gchar inspector_css[] =
  "selection, text selection, textview text selection, entry selection, label selection,"
  " treeview.view:selected, treeview.view:selected:focus, row:selected, menuitem:selected {"
  "  background-color: @zt47_selected_bg; color: @zt47_selected_fg; }"
  "notebook > header tab:checked {"
  "  box-shadow: inset 0 -3px 0 0 @zt47_selected_bg; border-color: @zt47_selected_bg; }"
  "button, entry, spinbutton, combobox button {"
  "  border-radius: 5px; outline-style: none; box-shadow: none; }"
  ".linked > button:not(:first-child), .linked > entry:not(:first-child) {"
  "  border-top-left-radius: 0; border-bottom-left-radius: 0; border-left-width: 0; }"
  ".linked > button:not(:last-child), .linked > entry:not(:last-child) {"
  "  border-top-right-radius: 0; border-bottom-right-radius: 0; }"
  "spinbutton > button, spinbutton > entry { border-radius: 0; border: none; }"
  ".zt47-table-frame {"
  "  border: 1px solid @az47_border; border-radius: 4px; background-color: @zt47_base; }"
  "treeview.view header button {"
  "  border-radius: 0; border-style: solid; border-color: @az47_border;"
  "  border-width: 0 1px 1px 0; padding: 4px 6px; font-weight: bold; }"
  "treeview.view header button:last-child { border-right-width: 0; }"
  "treeview.view header button label { font-weight: bold; }"
  "menu, popover.background, tooltip.background { border-radius: 6px; }"
  ".az47-command-bar, .zt47-command-bar {"
  "  border-top: 1px solid @az47_border; border-bottom: 1px solid @az47_border;"
  "  padding: 5px 8px; background-color: @az47_panel; }"
  ".zt47-command-bar button, .zt47-nav button, .zt47-memory-tools button {"
  "  padding: 3px 9px; min-height: 22px; }"
  ".zt47-section-title, .zt47-memory-selection { color: @az47_accent; font-weight: bold; }"
  ".zt47-nav { padding: 6px 8px; border-bottom: 1px solid @az47_border; }"
  ".zt47-nav button.zt47-active {"
  "  color: @az47_changed_text; border-color: @az47_accent;"
  "  background-image: none; background-color: @az47_change; font-weight: bold; }"
  ".zt47-diagnostics { border: none; padding: 2px 0 0 0; }"
  ".zt47-statusbar { border-top: 1px solid @az47_border; padding: 1px 4px; }"
  ".zt47-workbench paned > separator {"
  "  min-width: 7px; min-height: 7px; border: none; background-color: @az47_panel;"
  "  background-image: linear-gradient(to right, transparent 3px, @az47_border 3px, @az47_border 4px, transparent 4px); }"
  ".zt47-workbench paned.vertical > separator {"
  "  background-image: linear-gradient(to bottom, transparent 3px, @az47_border 3px, @az47_border 4px, transparent 4px); }"
  ".zt47-workbench paned > separator:hover {"
  "  background-color: mix(@az47_panel, @az47_accent, 0.18); }"
  ".zt47-utilities { padding: 2px 8px 6px 8px; }"
  ".zt47-utilities > title { padding: 4px 2px; }"
  ".zt47-memory-tools { background-color: transparent; border: none; padding: 0; }"
  "window.zt47-write-dialog .dialog-vbox { padding: 4px; }"
  "window.zt47-write-dialog scrolledwindow { border: 1px solid @az47_border; border-radius: 5px; }"
  "textview.zt47-write-data { font-family: monospace; }"
  "window.zt47-write-dialog button.suggested-action:not(:disabled) {"
  "  background-image: none; background-color: @az47_change;"
  "  border-color: @az47_accent; color: @az47_changed_text; font-weight: bold; }"
  "button:focus, entry:focus, combobox button:focus, spinbutton:focus {"
  "  border-color: @az47_accent; outline-style: none; box-shadow: none; }"
  "treeview.view:focus, textview.zt47-editor:focus, textview.zt47-write-data:focus {"
  "  outline-style: none; }"
  ".az47-inspector { background-color: @az47_panel; padding: 8px; border: none; }"
  ".zt47-cpu-group { background-color: transparent; border: none; padding: 0; }"
  ".zt47-cpu-box { background-color: @zt47_box_bg; border: 1px solid @az47_border;"
  "  border-radius: 5px; padding: 4px 6px;"
  "  transition: background-color 140ms ease-out, border-color 140ms ease-out; }"
  ".zt47-flag-box { padding: 3px 6px; }"
  ".zt47-flag-box.zt47-flag-active { border-color: @az47_accent; }"
  ".zt47-box-title { color: @az47_accent; font-size: 8.5pt; font-weight: bold; }"
  ".az47-pc, .az47-sp, .az47-value, .az47-trace, .az47-memory,"
  " .zt47-memory, .zt47-disassembly { font-family: monospace; }"
  ".az47-pc, .az47-sp { color: @az47_accent; font-size: 11.5pt; font-weight: bold;"
  "  transition: background-color 160ms ease-out, color 160ms ease-out; }"
  ".az47-value { font-weight: bold; }"
  ".az47-changed, .az47-recent { font-weight: bold; color: @az47_changed_text;"
  "  background-color: @az47_change; border-radius: 4px; }"
  ".zt47-cpu-box.az47-changed, .zt47-cpu-box.az47-recent {"
  "  border-color: @az47_accent; background-color: @az47_change; color: @az47_changed_text; }"
  ".zt47-cpu-box.az47-changed label, .zt47-cpu-box.az47-recent label {"
  "  color: @az47_changed_text; }"
  ".az47-debug-status { color: @az47_accent; font-weight: bold; }";

/* Extra web-inspired emerald glass gradients when THEME_ZT47 is active */
static const gchar zt47_signature_css[] =
  ".zt47-command-bar, .zt47-nav {"
  "  background-image: linear-gradient(135deg, #092418, #06170f);"
  "  border-color: rgba(110, 231, 183, 0.28); }"
  ".zt47-cpu-box {"
  "  background-image: linear-gradient(145deg, rgba(16, 185, 129, 0.11), rgba(6, 24, 16, 0.92));"
  "  border-color: rgba(110, 231, 183, 0.26); }"
  "button.suggested-action:not(:disabled), .zt47-nav button.zt47-active {"
  "  background-image: linear-gradient(135deg, #10b981, #165b37);"
  "  border-color: #6ee7b7; color: #ffffff; }"
  "button.suggested-action:not(:disabled):hover {"
  "  background-image: linear-gradient(135deg, #34d399, #15803d); border-color: #ecfdf5; }";

/* Pure pitch-black + razor-sharp green overrides when THEME_CONTRAST is active */
static const gchar contrast_signature_css[] =
  "window.background, dialog.background, .zt47-workbench, menubar, menu, popover, tooltip,"
  " .zt47-command-bar, .zt47-nav, .zt47-sidebar, .zt47-diagnostics, .zt47-utilities, .zt47-statusbar,"
  " .az47-inspector, .zt47-cpu-box, notebook, notebook > stack, notebook > header, statusbar {"
  "  background-image: none; background-color: #000000; color: #39ff7a; }"
  "menu, popover.background, tooltip.background {"
  "  border: 1px solid #00e65c; }"
  "separator { background-color: #00b347; min-width: 1px; min-height: 1px; }"
  "scrollbar, scrollbar trough { background-color: #000000; border-color: #004d1f; }"
  "scrollbar slider { background-color: #00b347; border: 1px solid #00ff66; }"
  "scrollbar slider:hover { background-color: #00e65c; }"
  "selection, text selection, textview text selection, textview.zt47-editor text selection,"
  " entry selection, label selection, treeview.view:selected, treeview.view:selected:focus,"
  " row:selected, menuitem:selected, button:active, button:checked, notebook tab:checked {"
  "  background-color: #00e65c; color: #000000; font-weight: bold; }"
  "treeview.view:selected label, menuitem:selected label, button:checked label, notebook tab:checked label {"
  "  color: #000000; font-weight: bold; }";

static Theme active_theme = THEME_SYSTEM;
static GtkActionGroup *theme_action_group;
static GtkCssProvider *native_css;
static GtkCssProvider *workbench_css;
static GSList *editors;

static gchar *
preferences_path (void)
{
  return g_build_filename (g_get_user_config_dir (), "az47-8085-sim",
                           "preferences.ini", NULL);
}

static Theme
load_theme (void)
{
  GKeyFile *preferences = g_key_file_new ();
  gchar *path = preferences_path ();
  gchar *name = NULL;
  Theme theme = THEME_SYSTEM;
  guint index;

  if (g_key_file_load_from_file (preferences, path, G_KEY_FILE_NONE, NULL))
    name = g_key_file_get_string (preferences, "Appearance", "Theme", NULL);

  for (index = 0; index < G_N_ELEMENTS (themes); index++)
    if (g_strcmp0 (name, themes[index].key) == 0)
      {
        theme = index;
        break;
      }

  g_free (name);
  g_free (path);
  g_key_file_free (preferences);
  return theme;
}

static void
save_theme (Theme theme)
{
  GKeyFile *preferences = g_key_file_new ();
  gchar *path = preferences_path ();
  gchar *directory = g_path_get_dirname (path);
  gchar *data;
  gsize length;
  GError *error = NULL;

  g_key_file_load_from_file (preferences, path, G_KEY_FILE_KEEP_COMMENTS, NULL);
  g_key_file_set_string (preferences, "Appearance", "Theme", themes[theme].key);
  data = g_key_file_to_data (preferences, &length, NULL);

  g_mkdir_with_parents (directory, 0700);
  if (!g_file_set_contents (path, data, length, &error))
    {
      g_warning ("Could not save theme preference: %s", error->message);
      g_error_free (error);
    }

  g_free (data);
  g_free (directory);
  g_free (path);
  g_key_file_free (preferences);
}

static gboolean
system_prefers_dark (void)
{
  gboolean prefer_dark = FALSE;
  GtkSettings *settings = gtk_settings_get_default ();

  if (settings)
    g_object_get (settings, "gtk-application-prefer-dark-theme", &prefer_dark, NULL);

#ifdef G_OS_WIN32
  {
    HKEY key = NULL;
    DWORD value = 1;
    DWORD size = sizeof (value);
    DWORD type = 0;
    if (RegOpenKeyExA (HKEY_CURRENT_USER,
                       "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
                       0, KEY_QUERY_VALUE, &key) == ERROR_SUCCESS)
      {
        if (RegQueryValueExA (key, "AppsUseLightTheme", NULL, &type,
                              (LPBYTE) &value, &size) == ERROR_SUCCESS &&
            type == REG_DWORD)
          prefer_dark = (value == 0);
        RegCloseKey (key);
      }
  }
#elif defined(__APPLE__)
  {
    static gboolean probed = FALSE;
    static gboolean cached_dark = FALSE;
    if (!probed)
      {
        gchar *out = NULL;
        gint status = 0;
        probed = TRUE;
        if (g_spawn_command_line_sync ("defaults read -g AppleInterfaceStyle", &out, NULL, &status, NULL))
          {
            if (out && g_strstr_len (out, -1, "Dark") != NULL)
              cached_dark = TRUE;
          }
        g_free (out);
      }
    prefer_dark = cached_dark;
  }
#else
  {
    const gchar *gtk_env = g_getenv ("GTK_THEME");
    if (gtk_env && (g_strstr_len (gtk_env, -1, ":dark") != NULL ||
                    g_strstr_len (gtk_env, -1, "-dark") != NULL ||
                    g_strstr_len (gtk_env, -1, "-Dark") != NULL))
      {
        prefer_dark = TRUE;
      }
    else
      {
        static gboolean probed = FALSE;
        static gboolean cached_dark = FALSE;
        if (!probed)
          {
            gchar *out = NULL;
            gint status = 0;
            probed = TRUE;
            if (g_spawn_command_line_sync (
                  "gsettings get org.gnome.desktop.interface color-scheme",
                  &out, NULL, &status, NULL) && out)
              {
                if (g_strstr_len (out, -1, "prefer-dark") != NULL)
                  cached_dark = TRUE;
              }
            g_free (out);
          }
        if (cached_dark)
          prefer_dark = TRUE;
      }
  }
#endif
  return prefer_dark;
}

static Theme
effective_visual_theme (Theme theme)
{
  if (theme != THEME_SYSTEM)
    return theme;
  return system_prefers_dark () ? THEME_DARK : THEME_LIGHT;
}

static Theme
system_editor_theme (GtkWidget *widget)
{
  GtkStyleContext *context = gtk_widget_get_style_context (widget);
  GtkSettings *settings = gtk_widget_get_settings (widget);
  GdkRGBA background;
  gchar *theme_name = NULL;
  gboolean prefer_dark = system_prefers_dark ();
  gboolean high_contrast;

  g_object_get (settings, "gtk-theme-name", &theme_name, NULL);
  high_contrast = g_strcmp0 (theme_name, "HighContrast") == 0;
  g_free (theme_name);
  if (high_contrast)
    return THEME_CONTRAST;

  if (gtk_style_context_lookup_color (context, "theme_base_color", &background))
    {
      gdouble luminance = 0.2126 * background.red + 0.7152 * background.green
                        + 0.0722 * background.blue;
      if (luminance < 0.5)
        prefer_dark = TRUE;
    }
  return prefer_dark ? THEME_DARK : THEME_LIGHT;
}

static void
update_editor (GtkWidget *widget, GtkTextTag *execution_tag)
{
  GtkSourceBuffer *buffer = GTK_SOURCE_BUFFER (
    gtk_text_view_get_buffer (GTK_TEXT_VIEW (widget)));
  GtkSourceStyleSchemeManager *manager = gtk_source_style_scheme_manager_get_default ();
  GtkSourceStyleScheme *scheme;
  Theme theme = active_theme;

  if (theme == THEME_SYSTEM)
    theme = system_editor_theme (widget);

  scheme = gtk_source_style_scheme_manager_get_scheme (manager, themes[theme].scheme);
  if (!scheme)
    scheme = gtk_source_style_scheme_manager_get_scheme (manager,
                                                        themes[theme].dark ? "oblivion" : "classic");
  if (gtk_source_buffer_get_style_scheme (buffer) != scheme)
    gtk_source_buffer_set_style_scheme (buffer, scheme);

  if (GPOINTER_TO_UINT (g_object_get_data (G_OBJECT (execution_tag), "az47-theme")) != theme + 1)
    {
      g_object_set_data (G_OBJECT (execution_tag), "az47-theme", GUINT_TO_POINTER (theme + 1));
      g_object_set (execution_tag, "background", themes[theme].execution_bg,
                    "foreground", themes[theme].execution_fg, "weight", PANGO_WEIGHT_BOLD, NULL);
    }
}

static void
forget_editor (GtkWidget *widget, gpointer unused)
{
  (void) unused;
  editors = g_slist_remove (editors, widget);
}

void
gui_theme_watch_editor (GtkSourceView *view, GtkTextTag *execution_tag)
{
  GtkWidget *widget = GTK_WIDGET (view);

  editors = g_slist_prepend (editors, widget);
  g_object_set_data_full (G_OBJECT (widget), "az47-execution-tag",
                         g_object_ref (execution_tag), g_object_unref);
  g_signal_connect (widget, "destroy", G_CALLBACK (forget_editor), NULL);
  g_signal_connect_object (widget, "style-updated", G_CALLBACK (update_editor),
                           execution_tag, 0);
  update_editor (widget, execution_tag);
}

static void
apply_dwm_titlebar (GtkWidget *win)
{
#ifdef G_OS_WIN32
  GdkWindow *gdk_win;
  HWND hwnd;
  Theme visual;
  BOOL dark_mode;
  guint32 bg_hex, fg_hex, bd_hex;
  COLORREF cap_bg, cap_fg, border_col;

  if (!win || !GTK_IS_WIDGET (win) || !gtk_widget_is_toplevel (win))
    return;
  if (gtk_style_context_has_class (gtk_widget_get_style_context (win), "zt47-tour-win"))
    return;

  gdk_win = gtk_widget_get_window (win);
  if (!gdk_win)
    return;
  hwnd = gdk_win32_window_get_handle (gdk_win);
  if (!hwnd)
    return;

  visual = effective_visual_theme (active_theme);
  dark_mode = themes[visual].dark ? TRUE : FALSE;
  bg_hex = themes[visual].caption_bg;
  fg_hex = themes[visual].caption_fg;
  bd_hex = themes[visual].border_rgb;

  cap_bg = (COLORREF) (((bg_hex >> 16) & 0xFF) | (bg_hex & 0x00FF00) | ((bg_hex & 0xFF) << 16));
  cap_fg = (COLORREF) (((fg_hex >> 16) & 0xFF) | (fg_hex & 0x00FF00) | ((fg_hex & 0xFF) << 16));
  border_col = (COLORREF) (((bd_hex >> 16) & 0xFF) | (bd_hex & 0x00FF00) | ((bd_hex & 0xFF) << 16));

  DwmSetWindowAttribute (hwnd, 19, &dark_mode, sizeof (dark_mode));
  DwmSetWindowAttribute (hwnd, 20, &dark_mode, sizeof (dark_mode));
  DwmSetWindowAttribute (hwnd, 34, &border_col, sizeof (border_col));
  DwmSetWindowAttribute (hwnd, 35, &cap_bg, sizeof (cap_bg));
  DwmSetWindowAttribute (hwnd, 36, &cap_fg, sizeof (cap_fg));

  /* Explicitly bind the embedded Win32 PE icon + Windows 11 Taskbar RelaunchIconResource */
  {
    static HICON h_icon_big = NULL;
    static HICON h_icon_small = NULL;
    static WCHAR cached_icon_res[MAX_PATH + 16] = { 0 };
    static gboolean icons_loaded = FALSE;

    typedef struct {
      GUID  fmtid;
      DWORD pid;
    } ZT47PropertyKey;

    typedef struct {
      USHORT vt;
      USHORT wReserved1;
      USHORT wReserved2;
      USHORT wReserved3;
      union {
        PCWSTR    pwszVal;
        void     *ptr;
        ULONGLONG uhVal;
      } u;
    } ZT47PropVariant;

    typedef struct ZT47PropertyStore ZT47PropertyStore;
    typedef struct {
      HRESULT (STDMETHODCALLTYPE *QueryInterface) (ZT47PropertyStore *This, REFIID riid, void **ppvObject);
      ULONG   (STDMETHODCALLTYPE *AddRef)         (ZT47PropertyStore *This);
      ULONG   (STDMETHODCALLTYPE *Release)        (ZT47PropertyStore *This);
      HRESULT (STDMETHODCALLTYPE *GetCount)       (ZT47PropertyStore *This, DWORD *cProps);
      HRESULT (STDMETHODCALLTYPE *GetAt)          (ZT47PropertyStore *This, DWORD iProp, ZT47PropertyKey *pkey);
      HRESULT (STDMETHODCALLTYPE *GetValue)       (ZT47PropertyStore *This, const ZT47PropertyKey *key, ZT47PropVariant *pv);
      HRESULT (STDMETHODCALLTYPE *SetValue)       (ZT47PropertyStore *This, const ZT47PropertyKey *key, const ZT47PropVariant *propvar);
      HRESULT (STDMETHODCALLTYPE *Commit)         (ZT47PropertyStore *This);
    } ZT47PropertyStoreVtbl;

    struct ZT47PropertyStore {
      const ZT47PropertyStoreVtbl *lpVtbl;
    };

    typedef HRESULT (WINAPI *PFN_SHGetPropertyStoreForWindow) (HWND, REFIID, void **);
    static PFN_SHGetPropertyStoreForWindow pfn_get_prop_store = NULL;

    if (!icons_loaded)
      {
        HINSTANCE h_inst = GetModuleHandleW (NULL);
        HMODULE h_shell = GetModuleHandleW (L"shell32.dll");
        WCHAR exe_path[MAX_PATH] = { 0 };
        icons_loaded = TRUE;

        if (h_shell)
          pfn_get_prop_store = (PFN_SHGetPropertyStoreForWindow) (void *)
            GetProcAddress (h_shell, "SHGetPropertyStoreForWindow");

        h_icon_big = (HICON) LoadImageW (
          h_inst, MAKEINTRESOURCEW (1), IMAGE_ICON,
          GetSystemMetrics (SM_CXICON), GetSystemMetrics (SM_CYICON), LR_DEFAULTCOLOR);
        h_icon_small = (HICON) LoadImageW (
          h_inst, MAKEINTRESOURCEW (1), IMAGE_ICON,
          GetSystemMetrics (SM_CXSMICON), GetSystemMetrics (SM_CYSMICON), LR_DEFAULTCOLOR);

        if (GetModuleFileNameW (NULL, exe_path, MAX_PATH) > 0)
          {
            WCHAR *slash = wcsrchr (exe_path, L'\\');
            if (slash)
              {
                *slash = L'\0';
                slash = wcsrchr (exe_path, L'\\');
                if (slash && _wcsicmp (slash + 1, L"bin") == 0)
                  *slash = L'\0';
              }
            /* Prefer the unique cache-busted share\icons\zt47-logo-*.ico if installed */
            {
              WCHAR pattern[MAX_PATH] = { 0 };
              WIN32_FIND_DATAW fd;
              HANDLE h_find;
              wsprintfW (pattern, L"%s\\share\\icons\\zt47-logo-*.ico", exe_path);
              h_find = FindFirstFileW (pattern, &fd);
              if (h_find != INVALID_HANDLE_VALUE)
                {
                  wsprintfW (cached_icon_res, L"%s\\share\\icons\\%s,0", exe_path, fd.cFileName);
                  FindClose (h_find);
                }
              else
                {
                  WCHAR fallback_ico[MAX_PATH] = { 0 };
                  wsprintfW (fallback_ico, L"%s\\share\\icons\\hicolor\\scalable\\apps\\gnusim8085.ico", exe_path);
                  if (GetFileAttributesW (fallback_ico) != INVALID_FILE_ATTRIBUTES)
                    wsprintfW (cached_icon_res, L"%s,0", fallback_ico);
                }
            }
          }
      }

    if (h_icon_big)
      {
        SendMessageW (hwnd, WM_SETICON, ICON_BIG, (LPARAM) h_icon_big);
        SetClassLongPtrW (hwnd, GCLP_HICON, (LONG_PTR) h_icon_big);
      }
    if (h_icon_small)
      {
        SendMessageW (hwnd, WM_SETICON, ICON_SMALL, (LPARAM) h_icon_small);
        SetClassLongPtrW (hwnd, GCLP_HICONSM, (LONG_PTR) h_icon_small);
      }

    if (pfn_get_prop_store && !g_object_get_data (G_OBJECT (win), "zt47-propstore-bound"))
      {
        static const GUID iid_prop_store = {
          0x886d8eeb, 0x8cf2, 0x4446, { 0x8d, 0x02, 0xcd, 0xba, 0x1d, 0xbd, 0xcf, 0x99 }
        };
        static const GUID fmt_aumid = {
          0x9f4c2855, 0x9f79, 0x4b39, { 0xa8, 0xd0, 0xe1, 0xd4, 0x2d, 0xe1, 0xd5, 0xf3 }
        };
        ZT47PropertyStore *store = NULL;
        g_object_set_data (G_OBJECT (win), "zt47-propstore-bound", GINT_TO_POINTER (1));
        if (SUCCEEDED (pfn_get_prop_store (hwnd, &iid_prop_store, (void **) &store)) && store)
          {
            ZT47PropertyKey k_id = { fmt_aumid, 5 };   /* PKEY_AppUserModel_ID */
            ZT47PropertyKey k_ico = { fmt_aumid, 3 };  /* PKEY_AppUserModel_RelaunchIconResource */
            ZT47PropertyKey k_name = { fmt_aumid, 4 }; /* PKEY_AppUserModel_RelaunchDisplayNameResource */
            ZT47PropVariant v;

            memset (&v, 0, sizeof (v));
            v.vt = 31; /* VT_LPWSTR */
            v.u.pwszVal = L"ZT47.Simulator.Studio.v3";
            store->lpVtbl->SetValue (store, &k_id, &v);

            if (cached_icon_res[0] != L'\0')
              {
                v.u.pwszVal = cached_icon_res;
                store->lpVtbl->SetValue (store, &k_ico, &v);
              }

            v.u.pwszVal = L"ZT47-8085-Sim";
            store->lpVtbl->SetValue (store, &k_name, &v);

            store->lpVtbl->Commit (store);
            store->lpVtbl->Release (store);
          }
      }
  }

  SetWindowPos (hwnd, NULL, 0, 0, 0, 0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
#elif defined(__APPLE__)
  /* macOS Cocoa NSWindow live top titlebar color & DarkAqua/Aqua appearance sync */
  GdkWindow *gdk_win;
  Theme visual;
  guint32 bg_hex;

  if (!win || !GTK_IS_WIDGET (win) || !gtk_widget_is_toplevel (win))
    return;
  gdk_win = gtk_widget_get_window (win);
  if (!gdk_win)
    return;

  visual = effective_visual_theme (active_theme);
  bg_hex = themes[visual].caption_bg;

  {
#if defined(__aarch64__) || defined(__arm64__)
    typedef _Bool zt47_objc_bool;
#else
    typedef signed char zt47_objc_bool;
#endif
    typedef gpointer (*PFN_GetNSWindow) (GdkWindow *);
    typedef gpointer (*PFN_ObjcGetClass) (const char *);
    typedef gpointer (*PFN_SelRegisterName) (const char *);
    typedef gpointer (*PFN_MsgSendPtrStr) (gpointer, gpointer, const char *);
    typedef gpointer (*PFN_MsgSendPtrPtr) (gpointer, gpointer, gpointer);
    typedef void     (*PFN_MsgSendVoidPtr) (gpointer, gpointer, gpointer);
    typedef void     (*PFN_MsgSendVoidBool) (gpointer, gpointer, zt47_objc_bool);
    typedef gpointer (*PFN_MsgSendColorRGBA) (gpointer, gpointer, double, double, double, double);

    static gboolean resolved = FALSE;
    static PFN_GetNSWindow pfn_nswin = NULL;
    static PFN_ObjcGetClass pfn_cls = NULL;
    static PFN_SelRegisterName pfn_sel = NULL;
    static gpointer sym_msg_send = NULL;

    if (!resolved)
      {
        resolved = TRUE;
        pfn_nswin = (PFN_GetNSWindow) dlsym (RTLD_DEFAULT, "gdk_quartz_window_get_nswindow");
        pfn_cls = (PFN_ObjcGetClass) dlsym (RTLD_DEFAULT, "objc_getClass");
        pfn_sel = (PFN_SelRegisterName) dlsym (RTLD_DEFAULT, "sel_registerName");
        sym_msg_send = dlsym (RTLD_DEFAULT, "objc_msgSend");
      }

    if (pfn_nswin && pfn_cls && pfn_sel && sym_msg_send)
      {
        gpointer nswin = pfn_nswin (gdk_win);
        if (nswin)
          {
            gpointer cls_str = pfn_cls ("NSString");
            gpointer cls_app = pfn_cls ("NSAppearance");
            gpointer cls_col = pfn_cls ("NSColor");
            if (cls_str && cls_app)
              {
                const char *ap_name = themes[visual].dark
                  ? "NSAppearanceNameDarkAqua"
                  : "NSAppearanceNameAqua";
                gpointer ns_str = ((PFN_MsgSendPtrStr) sym_msg_send) (
                  cls_str, pfn_sel ("stringWithUTF8String:"), ap_name);
                if (ns_str)
                  {
                    gpointer ap_obj = ((PFN_MsgSendPtrPtr) sym_msg_send) (
                      cls_app, pfn_sel ("appearanceNamed:"), ns_str);
                    if (ap_obj)
                      ((PFN_MsgSendVoidPtr) sym_msg_send) (
                        nswin, pfn_sel ("setAppearance:"), ap_obj);
                  }
              }
            ((PFN_MsgSendVoidBool) sym_msg_send) (
              nswin, pfn_sel ("setTitlebarAppearsTransparent:"), (zt47_objc_bool) 1);
            if (cls_col)
              {
                double r = ((bg_hex >> 16) & 0xFF) / 255.0;
                double g = ((bg_hex >> 8) & 0xFF) / 255.0;
                double b = (bg_hex & 0xFF) / 255.0;
                gpointer ns_col = ((PFN_MsgSendColorRGBA) sym_msg_send) (
                  cls_col, pfn_sel ("colorWithSRGBRed:green:blue:alpha:"), r, g, b, 1.0);
                if (ns_col)
                  ((PFN_MsgSendVoidPtr) sym_msg_send) (
                    nswin, pfn_sel ("setBackgroundColor:"), ns_col);
              }
          }
      }
  }
#else
  /* Linux (X11 & Wayland): sync X11 _GTK_THEME_VARIANT window decoration property */
  GdkWindow *gdk_win;
  Theme visual;

  if (!win || !GTK_IS_WIDGET (win) || !gtk_widget_is_toplevel (win))
    return;
  gdk_win = gtk_widget_get_window (win);
  if (!gdk_win)
    return;

  visual = effective_visual_theme (active_theme);
  {
    typedef void (*PFN_X11SetVariant) (GdkWindow *, const char *);
    typedef GType (*PFN_X11WinGetType) (void);
    static gboolean resolved = FALSE;
    static PFN_X11SetVariant pfn_set_variant = NULL;
    static PFN_X11WinGetType pfn_x11_type = NULL;

    if (!resolved)
      {
        resolved = TRUE;
        pfn_set_variant = (PFN_X11SetVariant) dlsym (RTLD_DEFAULT, "gdk_x11_window_set_theme_variant");
        pfn_x11_type = (PFN_X11WinGetType) dlsym (RTLD_DEFAULT, "gdk_x11_window_get_type");
      }
    if (pfn_set_variant && pfn_x11_type &&
        g_type_check_instance_is_a ((gpointer) gdk_win, pfn_x11_type ()))
      {
        pfn_set_variant (gdk_win, themes[visual].dark ? "dark" : "light");
      }
  }
#endif
}

static gboolean dwm_hook_installed = FALSE;

static gboolean
on_any_widget_realize_dwm (GSignalInvocationHint *ihint,
                           guint                  n_param_values,
                           const GValue          *param_values,
                           gpointer               data)
{
  GtkWidget *widget;
  (void) ihint;
  (void) data;
  if (n_param_values > 0 && param_values)
    {
      widget = (GtkWidget *) g_value_peek_pointer (param_values);
      if (widget && GTK_IS_WIDGET (widget) && gtk_widget_is_toplevel (widget))
        apply_dwm_titlebar (widget);
    }
  return TRUE;
}

static void
ensure_dwm_realize_hook (void)
{
  guint sig_id;
  if (dwm_hook_installed)
    return;
  sig_id = g_signal_lookup ("realize", GTK_TYPE_WIDGET);
  if (sig_id != 0)
    {
      g_signal_add_emission_hook (sig_id, 0, on_any_widget_realize_dwm, NULL, NULL);
      dwm_hook_installed = TRUE;
    }
}

static void
sync_all_toplevel_titlebars (void)
{
  GList *toplevels = gtk_window_list_toplevels ();
  GList *iter;
  for (iter = toplevels; iter != NULL; iter = iter->next)
    {
      GtkWidget *w = GTK_WIDGET (iter->data);
      apply_dwm_titlebar (w);
    }
  g_list_free (toplevels);
}

static void
apply_theme (Theme theme)
{
  GdkScreen *screen = gdk_screen_get_default ();
  Theme visual = effective_visual_theme (theme);
  GSList *editor;
  gchar *style;
  GError *error = NULL;

  active_theme = theme;
#ifndef G_OS_WIN32
  if (gtk_settings_get_default ())
    g_object_set (gtk_settings_get_default (),
                  "gtk-application-prefer-dark-theme",
                  themes[visual].dark ? TRUE : FALSE, NULL);
#endif
  if (native_css)
    {
      gtk_style_context_remove_provider_for_screen (screen, GTK_STYLE_PROVIDER (native_css));
      native_css = NULL;
    }

  native_css = gtk_css_provider_get_named ("Adwaita",
                                           themes[visual].dark ? "dark" : NULL);
  gtk_style_context_add_provider_for_screen (screen, GTK_STYLE_PROVIDER (native_css),
                                             GTK_STYLE_PROVIDER_PRIORITY_APPLICATION - 1);

  if (!workbench_css)
    {
      workbench_css = gtk_css_provider_new ();
      gtk_style_context_add_provider_for_screen (screen, GTK_STYLE_PROVIDER (workbench_css),
                                                 GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
  style = g_strconcat (palette_css[visual],
                       editor_scheme_css,
                       custom_css,
                       inspector_css,
                       (visual == THEME_ZT47) ? zt47_signature_css : "",
                       (visual == THEME_CONTRAST) ? contrast_signature_css : "",
                       NULL);
  if (!gtk_css_provider_load_from_data (workbench_css, style, -1, &error))
    {
      g_warning ("Could not load simulator styling: %s", error->message);
      g_error_free (error);
    }
  g_free (style);

  for (editor = editors; editor; editor = editor->next)
    update_editor (editor->data, g_object_get_data (G_OBJECT (editor->data), "az47-execution-tag"));

  sync_all_toplevel_titlebars ();
}

static void
on_theme_changed (GtkRadioAction *action, GtkRadioAction *current, gpointer unused)
{
  Theme theme = gtk_radio_action_get_current_value (current);

  (void) action;
  (void) unused;
  if (theme != active_theme)
    {
      apply_theme (theme);
      save_theme (theme);
    }
}

GtkAction *
gui_theme_get_action (const gchar *action_name)
{
  if (!theme_action_group || !action_name)
    return NULL;
  return gtk_action_group_get_action (theme_action_group, action_name);
}

void
gui_theme_attach_window (GtkWidget *main_window)
{
  GtkAction *dark_act;
  GtkAction *zt47_act;

  if (!main_window)
    return;

  /* Ensure ZT47 appears immediately after Dark in View -> Theme */
  dark_act = gui_theme_get_action ("ThemeDark");
  zt47_act = gui_theme_get_action ("ThemeZT47");
  if (dark_act && zt47_act && gtk_action_get_proxies (zt47_act) == NULL)
    {
      GSList *proxies = gtk_action_get_proxies (dark_act);
      if (proxies && GTK_IS_WIDGET (proxies->data))
        {
          GtkWidget *theme_menu = gtk_widget_get_parent (GTK_WIDGET (proxies->data));
          if (theme_menu && GTK_IS_MENU_SHELL (theme_menu))
            {
              GList *children = gtk_container_get_children (GTK_CONTAINER (theme_menu));
              GList *it;
              gint pos = 0;
              gint dark_pos = -1;
              for (it = children; it != NULL; it = it->next, pos++)
                {
                  if (it->data == proxies->data)
                    {
                      dark_pos = pos;
                      break;
                    }
                }
              g_list_free (children);

              GSList *ags = gtk_accel_groups_from_object (G_OBJECT (main_window));
              if (ags && ags->data)
                {
                  gtk_action_set_accel_group (zt47_act, (GtkAccelGroup *) ags->data);
                  gtk_action_connect_accelerator (zt47_act);
                }
              GtkWidget *item = gtk_action_create_menu_item (zt47_act);
              gtk_widget_show (item);
              gtk_menu_shell_insert (GTK_MENU_SHELL (theme_menu), item,
                                     (dark_pos >= 0) ? (dark_pos + 1) : 4);
            }
        }
    }

  apply_dwm_titlebar (main_window);
}

void
gui_theme_add_actions (GtkActionGroup *actions)
{
  theme_action_group = actions;
  ensure_dwm_realize_hook ();
  apply_theme (load_theme ());
  gtk_action_group_add_radio_actions (actions, theme_actions, G_N_ELEMENTS (theme_actions),
                                     active_theme, G_CALLBACK (on_theme_changed), NULL);
}
