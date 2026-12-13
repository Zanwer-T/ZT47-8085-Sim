/*
  Copyright (C) 2003  Sridhar Ratnakumar <srid@srid.ca>
        
  This file is part of GNUSim8085.
  Modified for AZ47 8085 Sim on 2026-12-09.

  GNUSim8085 is free software; you can redistribute it and/or modify
  it under the terms of the GNU General Public License as published by
  the Free Software Foundation; either version 2 of the License, or
  (at your option) any later version.

  GNUSim8085 is distributed in the hope that it will be useful,
  but WITHOUT ANY WARRANTY; without even the implied warranty of
  MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
  GNU General Public License for more details.

  You should have received a copy of the GNU General Public License
  along with GNUSim8085; if not, write to the Free Software
  Foundation, Inc., 51 Franklin Street - Fifth Floor, Boston, MA
  02110-1301, USA.
*/

#include "callbacks.h"
#include "config.h"
#include "gui-theme.h"
#include "gui-keybinds.h"
#include "gui-list-memory.h"
#include "file-op.h"
/* AZ47 8085 Sim changes, 2026-12-09: use a resizable editor and debugger split. */

#include "interface.h"
#include "support.h"

#define GLADE_HOOKUP_OBJECT(component,widget,name)						\
  g_object_set_data_full (G_OBJECT (component), name,					\
						  g_object_ref (widget), (GDestroyNotify) g_object_unref)

#define GLADE_HOOKUP_ACTION_OBJECT(component,widget,name)				\
  g_object_set_data_full (G_OBJECT (component), name,					\
						  g_object_ref (widget), (GDestroyNotify) g_object_unref)

#define GLADE_HOOKUP_OBJECT_NO_REF(component,widget,name)	\
  g_object_set_data (G_OBJECT (component), name, widget)


static GtkWidget *
toolbar_button (GtkBox *bar, GtkActionGroup *actions, const gchar *action_name,
                const gchar *label, gboolean primary)
{
  GtkAction *action = gtk_action_group_get_action (actions, action_name);
  GtkWidget *button = gtk_button_new_with_label (label);
  const gchar *tooltip = action ? gtk_action_get_tooltip (action) : NULL;

  gtk_activatable_set_use_action_appearance (GTK_ACTIVATABLE (button), FALSE);
  gtk_activatable_set_related_action (GTK_ACTIVATABLE (button), action);
  if (tooltip && *tooltip)
    gtk_widget_set_tooltip_text (button, _(tooltip));
  gui_keybinds_register_button (button, action_name, tooltip);
  if (primary)
    gtk_style_context_add_class (gtk_widget_get_style_context (button), "suggested-action");
  gtk_box_pack_start (bar, button, FALSE, FALSE, 0);
  return button;
}

static void
show_inspector_page (GtkWidget *item, gpointer data)
{
  GtkNotebook *notebook = GTK_NOTEBOOK (data);
  const gchar *key = g_object_get_data (G_OBJECT (item), "zt47-page-key");
  GtkWidget *page = g_object_get_data (G_OBJECT (notebook), key);
  if (page)
    gtk_notebook_set_current_page (notebook, gtk_notebook_page_num (notebook, page));
}

static void
update_inspector_navigation (GtkNotebook *notebook, GtkWidget *page,
                             guint page_number, gpointer data)
{
  GList *children = gtk_container_get_children (GTK_CONTAINER (data));
  for (GList *child = children; child; child = child->next)
    {
      GtkWidget *widget = child->data;
      const gchar *key = g_object_get_data (G_OBJECT (widget), "zt47-page-key");
      if (key && g_object_get_data (G_OBJECT (notebook), key) == page)
        gtk_style_context_add_class (gtk_widget_get_style_context (widget), "zt47-active");
      else
        gtk_style_context_remove_class (gtk_widget_get_style_context (widget), "zt47-active");
    }
  g_list_free (children);
}

static GtkWidget *
inspector_navigation (GtkNotebook *notebook)
{
  GtkWidget *nav = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 4);
  GtkWidget *more = gtk_menu_button_new ();
  GtkWidget *menu = gtk_menu_new ();
  const gchar *keys[] = { "Memory", "Trace", "I/O", "Disassembly", "Data", "Stack", "Keypad" };
  const gchar *labels[] = { _("Memory"), _("Trace"), _("I/O"), _("Disassembly"),
                            _("Data"), _("Stack"), _("Keypad") };
  const gchar *tips[] = {
    _("Full 0000h–FFFFh memory grid and hex editor"),
    _("Recent executed instructions and bus writes"),
    _("I/O ports 00h–FFh")
  };
  gtk_style_context_add_class (gtk_widget_get_style_context (nav), "zt47-nav");
  for (guint i = 0; i < G_N_ELEMENTS (keys); ++i)
    {
      GtkWidget *item;
      if (i < 3)
        {
          item = gtk_button_new_with_label (labels[i]);
          gtk_widget_set_tooltip_text (item, tips[i]);
          gtk_box_pack_start (GTK_BOX (nav), item, TRUE, TRUE, 0);
          g_signal_connect (item, "clicked", G_CALLBACK (show_inspector_page), notebook);
        }
      else
        {
          item = gtk_menu_item_new_with_label (labels[i]);
          gtk_menu_shell_append (GTK_MENU_SHELL (menu), item);
          g_signal_connect (item, "activate", G_CALLBACK (show_inspector_page), notebook);
        }
      g_object_set_data (G_OBJECT (item), "zt47-page-key", (gpointer) keys[i]);
    }
  gtk_button_set_label (GTK_BUTTON (more), _("More"));
  gtk_widget_set_tooltip_text (more, _("Disassembly, Data, Stack, and Keypad"));
  gtk_menu_button_set_popup (GTK_MENU_BUTTON (more), menu);
  gtk_box_pack_start (GTK_BOX (nav), more, FALSE, FALSE, 0);
  gtk_widget_show_all (menu);
  g_signal_connect (notebook, "switch-page", G_CALLBACK (update_inspector_navigation), nav);
  gtk_widget_show_all (nav);
  return nav;
}

static gboolean workspace_user_resized;
static gboolean setting_workspace_split;
static gint last_workspace_alloc_width;

static void
on_workspace_position_notify (GObject *object, GParamSpec *pspec, gpointer unused)
{
  GtkWidget *widget = GTK_WIDGET (object);
  (void) pspec;
  (void) unused;
  if (!setting_workspace_split && last_workspace_alloc_width > 0 &&
      gtk_widget_get_allocated_width (widget) == last_workspace_alloc_width)
    workspace_user_resized = TRUE;
}

static void
set_initial_outer_split (GtkWidget *widget, GtkAllocation *allocation, gpointer unused)
{
  const gint width = allocation->width;
  (void) unused;
  if (width < 650)
    return;

  gtk_paned_set_position (GTK_PANED (widget), CLAMP (width / 6, 188, 224));
  g_signal_handlers_disconnect_by_func (widget, set_initial_outer_split, unused);
}

static void
set_initial_workspace_split (GtkWidget *widget, GtkAllocation *allocation, gpointer unused)
{
  const gint width = allocation->width;
  gint narrow_mem = 300, wide_mem = 540;
  (void) unused;
  if (width < 520 || width == last_workspace_alloc_width)
    return;

  last_workspace_alloc_width = width;
  if (workspace_user_resized)
    return;

  gui_list_memory_preferred_widths (&narrow_mem, &wide_mem);
  const gint wide_inspector = wide_mem + 18;
  const gint narrow_inspector = MAX (308, narrow_mem + 18);
  const gint inspector_width =
    (width - wide_inspector >= MAX (520, wide_inspector + 40)) ? wide_inspector : narrow_inspector;

  setting_workspace_split = TRUE;
  gtk_paned_set_position (GTK_PANED (widget), MAX (260, width - inspector_width));
  setting_workspace_split = FALSE;
}

static void
set_initial_center_split (GtkWidget *center_split, GtkAllocation *allocation, gpointer unused)
{
  const gint height = allocation->height;
  (void) unused;
  if (height < 280)
    return;

  gtk_paned_set_position (GTK_PANED (center_split),
                          height - 128);
  g_signal_handlers_disconnect_by_func (center_split, set_initial_center_split, unused);
}

static void
show_welcome (GtkAction *action, gpointer window)
{
  gtk_widget_show (create_window_start (GTK_WINDOW (window)));
}


static const GtkActionEntry entries[] = {
  { "FileMenu", NULL, N_("_File") },
  { "ResetMenu", NULL, N_("_Reset") },
  { "AssemblerMenu", NULL, N_("_Assembler") },
  { "DebugMenu", NULL, N_("_Debug") },
  { "BreakPointMenu", NULL, N_("_Breakpoints") },
  { "ViewMenu", NULL, N_("_View") },
  { "ThemeMenu", NULL, N_("_Theme") },
  { "HelpMenu", NULL, N_("_Help") },
  { "Examples", NULL, N_("Open _example…"), NULL, N_("Open an editable copy of a bundled example program"), G_CALLBACK(file_op_show_examples) },
  { "Welcome", NULL, N_("_Welcome"), NULL, NULL, G_CALLBACK(show_welcome) },
  { "New", GTK_STOCK_NEW, NULL, NULL, N_("New source file"), G_CALLBACK(on_new1_activate) },
  { "Open", GTK_STOCK_OPEN, NULL, NULL, N_("Open a file"), G_CALLBACK(on_open1_activate) },
  { "Save", GTK_STOCK_SAVE, NULL, NULL, N_("Save file"), G_CALLBACK(on_save1_activate) },
  { "SaveAs", GTK_STOCK_SAVE_AS, NULL, "<shift><primary>S", N_("Save file as"), G_CALLBACK(on_save_as1_activate) },
  { "Print", GTK_STOCK_PRINT, NULL, "<primary>P", N_("Print program"), G_CALLBACK(on_print_activate) },
  { "Font", GTK_STOCK_SELECT_FONT, NULL, "<primary>f", N_("Select editor font"), G_CALLBACK(on_font_select_activate) },
  { "ZoomIn", GTK_STOCK_ZOOM_IN, N_("Zoom _In"), "<primary>plus", N_("Increase editor font size"), G_CALLBACK(on_zoom_in_activate) },
  { "ZoomOut", GTK_STOCK_ZOOM_OUT, N_("Zoom _Out"), "<primary>minus", N_("Decrease editor font size"), G_CALLBACK(on_zoom_out_activate) },
  { "Keybindings", GTK_STOCK_PREFERENCES, N_("_Keybindings…"), NULL, N_("View and customize keyboard shortcuts"), G_CALLBACK(on_keybindings_activate) },
  { "ThemeSettings", GTK_STOCK_SELECT_COLOR, N_("All _Themes in Settings…"), NULL, N_("Browse and select from all 25 built-in themes"), G_CALLBACK(on_theme_settings_activate) },
  { "Quit", GTK_STOCK_QUIT, NULL, NULL, NULL, G_CALLBACK(on_quit1_activate) },
  { "Registers", NULL, N_("_Registers"), NULL, N_("Reset Registers"), G_CALLBACK(on_registers1_activate) },
  { "Flags", NULL, N_("_Flags"), NULL, N_("Reset Flags"), G_CALLBACK(on_flags1_activate) },
  { "IOPorts", NULL, N_("_IO Ports"), NULL, N_("Reset IO Ports"), G_CALLBACK(on_io_ports1_activate) },
  { "Memory", NULL, N_("_Memory"), NULL, N_("Reset Memory"), G_CALLBACK(on_main_memory1_activate) },
  { "ResetAll", GTK_STOCK_REFRESH, N_("Reset _All"), "<primary>r", N_("Reset all registers, flags, I/O ports, and memory"), G_CALLBACK(on_reset_all1_activate) },
  { "Assemble", GTK_STOCK_CONVERT, N_("A_ssemble"), "F8", N_("Assemble program into memory"), G_CALLBACK(on_assemble1_activate) },
  { "Execute", GTK_STOCK_EXECUTE, NULL, "<primary>x", N_("Assemble and run program"), G_CALLBACK(on_execute1_activate) },
  { "StartDebug", GTK_STOCK_MEDIA_PLAY, N_("_Start Debugging"), "<primary>d", N_("Assemble and start debugging paused at the first instruction"), G_CALLBACK(on_debug_activate) },
  { "Listing", GTK_STOCK_EDIT, N_("Show _listing"), "<primary>L", N_("Show the source code along with opcodes and operands in hex numbers"), G_CALLBACK(on_show_listing1_activate) },
  { "StepIn", GTK_STOCK_GO_FORWARD, N_("Step _in"), "F5", N_("Step one instruction"), G_CALLBACK(on_step_in1_activate) },
  { "StepOver", GTK_STOCK_GO_UP, N_("Step o_ver"), "F6", N_("Step over subroutine calls"), G_CALLBACK(on_step_over1_activate) },
  { "StepOut", GTK_STOCK_GO_BACK, N_("Step _out"), "F7", N_("Step out of the current subroutine"), G_CALLBACK(on_step_out1_activate) },
  { "ToggleBreak", GTK_STOCK_MEDIA_RECORD, N_("Toggle _breakpoint"), "<primary>b", N_("Toggles breakpoint at current line"), G_CALLBACK(on_toggle_breakpoint1_activate) },
  { "ClearBreak", NULL, N_("_Clear all breakpoints"), "<primary><shift>B", N_("Remove all breakpoints"), G_CALLBACK(on_clear_all_breakpoints1_activate) },
  { "Pause", NULL, N_("_Pause"), NULL, N_("Pause running execution"), G_CALLBACK(on_pause_execution_activate) },
  { "Continue", NULL, N_("_Continue"), "F9", N_("Continue paused execution"), G_CALLBACK(on_continue_execution_activate) },
  { "RunToCursor", NULL, N_("Run to _Cursor"), "F4", N_("Stop execution before the cursor instruction"), G_CALLBACK(on_run_to_cursor_activate) },
  { "Watchpoints", NULL, N_("_Memory Watchpoints…"), "<primary><shift>w", N_("Manage memory write watchpoints"), G_CALLBACK(on_watchpoints_activate) },
  { "StopExec", GTK_STOCK_STOP, N_("Stop execution"), "<shift>F5", N_("Stop debugging"), G_CALLBACK(on_stop_execution1_activate) },
  { "Help", GTK_STOCK_HELP, N_("_Contents"), "F1", NULL, G_CALLBACK(on_help_activate) },
  { "Tutorial", GTK_STOCK_DIALOG_INFO, N_("Assembler _Tutorial"), "<primary><shift>T", NULL, G_CALLBACK(on_assembler_tutorial1_activate) },
  { "About", GTK_STOCK_ABOUT, NULL, NULL, NULL, G_CALLBACK(on_about1_activate) }
};

static const GtkToggleActionEntry toggle_entries[] = {
  { "SidePane", GTK_STOCK_FULLSCREEN, NULL, NULL, N_("Show/Hide side pane"), G_CALLBACK (show_hide_side_pane) }
};

static const char *ui_description =
  "<ui>"
  "  <menubar name='MainMenu'>"
  "    <menu action='FileMenu'>"
  "      <menuitem action='New'/>"
  "      <menuitem action='Open'/>"
  "      <menuitem action='Examples'/>"
  "      <menuitem action='Save'/>"
  "      <menuitem action='SaveAs'/>"
  "      <menuitem action='Print'/>"
  "      <separator/>"
  "      <menuitem action='Font'/>"
  "      <menuitem action='ThemeSettings'/>"
  "      <menuitem action='Keybindings'/>"
  "      <separator/>"
  "      <menuitem action='Quit'/>"
  "    </menu>"
  "    <menu action='ResetMenu'>"
  "      <menuitem action='Registers'/>"
  "      <menuitem action='Flags'/>"
  "      <menuitem action='IOPorts'/>"
  "      <menuitem action='Memory'/>"
  "      <separator/>"
  "      <menuitem action='ResetAll'/>"
  "    </menu>"
  "    <menu action='AssemblerMenu'>"
  "      <menuitem action='Assemble'/>"
  "      <menuitem action='Execute'/>"
  "      <separator/>"
  "      <menuitem action='Listing'/>"
  "    </menu>"
  "    <menu action='DebugMenu'>"
  "      <menuitem action='StartDebug'/>"
  "      <separator/>"
  "      <menuitem action='Pause'/>"
  "      <menuitem action='Continue'/>"
  "      <menuitem action='RunToCursor'/>"
  "      <menuitem action='Watchpoints'/>"
  "      <separator/>"
  "      <menuitem action='StepIn'/>"
  "      <menuitem action='StepOver'/>"
  "      <menuitem action='StepOut'/>"
  "      <separator/>"
  "      <menu action='BreakPointMenu'>"
  "        <menuitem action='ToggleBreak'/>"
  "        <separator/>"
  "        <menuitem action='ClearBreak'/>"
  "      </menu>"
  "      <separator/>"
  "      <menuitem action='StopExec'/>"
  "    </menu>"
  "    <menu action='ViewMenu'>"
  "      <menuitem action='SidePane'/>"
  "      <separator/>"
  "      <menuitem action='ZoomIn'/>"
  "      <menuitem action='ZoomOut'/>"
  "      <separator/>"
  "      <menuitem action='Keybindings'/>"
  "      <menuitem action='ThemeSettings'/>"
  "      <separator/>"
  "      <menu action='ThemeMenu'>"
  "        <menuitem action='ThemeSystem'/>"
  "        <menuitem action='ThemeLight'/>"
  "        <menuitem action='ThemeDark'/>"
  "        <menuitem action='ThemeContrast'/>"
  "        <menuitem action='ThemeZT47'/>"
  "        <separator/>"
  "        <menuitem action='ThemeOneDarkPro'/>"
  "        <menuitem action='ThemeDracula'/>"
  "        <menuitem action='ThemeTokyoNight'/>"
  "        <menuitem action='ThemeCatppuccin'/>"
  "        <menuitem action='ThemeGitHub'/>"
  "        <menuitem action='ThemeGruvbox'/>"
  "        <menuitem action='ThemeNordic'/>"
  "        <menuitem action='ThemeMonokaiPro'/>"
  "        <menuitem action='ThemeSolarizedDark'/>"
  "        <menuitem action='ThemeNightOwl'/>"
  "        <separator/>"
  "        <menuitem action='ThemeSettings'/>"
  "      </menu>"
  "    </menu>"
  "    <menu action='HelpMenu'>"
  "      <menuitem action='Welcome'/>"
  "      <menuitem action='Help'/>"
  "      <menuitem action='Tutorial'/>"
  "      <separator/>"
  "      <menuitem action='About'/>"
  "    </menu>"
  "  </menubar>"
  "</ui>";

GtkWidget*
create_window_main (void)
{
  GtkWidget *window_main;
  GdkPixbuf *window_main_icon_pixbuf;
  GtkWidget *vbox_main;
  GtkWidget *menubar1;
  GtkWidget *toolbar1;
  GtkWidget *hbox_main;
  GtkWidget *vbox_left;
  GtkWidget *workspace_pane;
  GtkWidget *outer_split, *center_split, *center_box, *sidebar, *utilities, *inspector, *diagnostics;
  GtkWidget *frame_dec_hex;
  GtkWidget *grid_dec_hex;
  GtkWidget *label154;
  GtkWidget *main_entry_dec;
  GtkWidget *main_but_to_hex;
  GtkWidget *label155;
  GtkWidget *main_entry_hex;
  GtkWidget *main_but_to_dec;
  GtkWidget *hbox38;
  GtkWidget *image369;
  GtkWidget *label153;
  GtkWidget *frame_io_ports;
  GtkWidget *grid_io_update;
  GtkWidget *main_io_spin;
  GtkWidget *main_io_entry;
  GtkWidget *main_io_update;
  GtkWidget *hbox36;
  GtkWidget *image367;
  GtkWidget *label164;
  GtkWidget *frame_memory;
  GtkWidget *grid_memory_update;
  GtkWidget *main_mem_spin;
  GtkWidget *main_mem_entry;
  GtkWidget *main_mem_update;
  GtkWidget *hbox37;
  GtkWidget *image368;
  GtkWidget *label165;
  GtkWidget *vbox_data;
  GtkWidget *main_vbox_center;
  GtkWidget *hbox24;
  GtkWidget *label147;
  GtkWidget *main_entry_sa;
  GtkWidget *notebook5;
  GtkWidget *main_data_scroll;
  GtkWidget *hbox25;
  GtkWidget *image232;
  GtkWidget *label148;
  GtkWidget *main_stack_scroll;
  GtkWidget *hbox26;
  GtkWidget *image233;
  GtkWidget *label149;
  GtkWidget *main_keypad_scroll;
  GtkWidget *hbox40;
  GtkWidget *image371;
  GtkWidget *label168;
  GtkWidget *main_progressbar;
  GtkWidget *main_statusbar;
  GtkWidget *status_box;
  GtkWidget *main_memory_scroll;
  GtkWidget *vbox19;
  GtkWidget *hbox48;
  GtkWidget *label179;
  GtkWidget *mem_list_start;
  GtkWidget *button12;
  GtkWidget *memory_write;
  GtkWidget *main_io_scroll;
  GtkWidget *vbox20;
  GtkWidget *hbox49;
  GtkWidget *label182;
  GtkWidget *io_list_start;
  GtkWidget *button13;
  GtkActionGroup *action_group;
  GtkUIManager *ui_manager;
  GtkAccelGroup *accel_group;
  GError *error;

  window_main = gtk_window_new (GTK_WINDOW_TOPLEVEL);
  gtk_window_set_title (GTK_WINDOW (window_main), "ZT47-8085-Sim");
  gtk_window_set_position (GTK_WINDOW (window_main), GTK_WIN_POS_CENTER);
  gtk_window_set_default_size (GTK_WINDOW (window_main), 1280, 720);
  window_main_icon_pixbuf = create_pixbuf ("gnusim8085.svg");
  if (!window_main_icon_pixbuf)
    window_main_icon_pixbuf = create_pixbuf ("gnusim8085.ico");
  if (!window_main_icon_pixbuf)
    window_main_icon_pixbuf = create_pixbuf ("gnusim8085.png");

  if (window_main_icon_pixbuf)
    {
      gtk_window_set_default_icon (window_main_icon_pixbuf);
      gtk_window_set_icon (GTK_WINDOW (window_main), window_main_icon_pixbuf);
      g_object_unref (window_main_icon_pixbuf);
    }

  vbox_main = VBOX (0);
  gtk_widget_show (vbox_main);
  gtk_container_add (GTK_CONTAINER (window_main), vbox_main);

  action_group = gtk_action_group_new ("MenuActions");
  gtk_action_group_set_translation_domain (action_group, NULL);
  gtk_action_group_add_actions (action_group, entries, G_N_ELEMENTS (entries), window_main);
  gtk_action_group_add_toggle_actions (action_group, toggle_entries, G_N_ELEMENTS (toggle_entries), window_main);
  gui_theme_add_actions (action_group);

  ui_manager = gtk_ui_manager_new ();
  gtk_ui_manager_insert_action_group (ui_manager, action_group, 0);

  accel_group = gtk_ui_manager_get_accel_group (ui_manager);
  gtk_window_add_accel_group (GTK_WINDOW (window_main), accel_group);

  error = NULL;
  if (!gtk_ui_manager_add_ui_from_string (ui_manager, ui_description, -1, &error))
    {
      g_message ("building menus failed: %s", error->message);
      g_error_free (error);
      exit (-1); // EXIT_FAILURE);
    }

  menubar1 = gtk_ui_manager_get_widget (ui_manager, "/MainMenu"); 
  gtk_box_pack_start (GTK_BOX (vbox_main), menubar1, FALSE, FALSE, 0);
  gtk_widget_show (menubar1);

  toolbar1 = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 5);
  gtk_style_context_add_class (gtk_widget_get_style_context (toolbar1), "zt47-command-bar");
  gtk_box_pack_start (GTK_BOX (vbox_main), toolbar1, FALSE, FALSE, 0);
  toolbar_button (GTK_BOX (toolbar1), action_group, "Open", _("Open"), FALSE);
  toolbar_button (GTK_BOX (toolbar1), action_group, "Save", _("Save"), FALSE);
  toolbar_button (GTK_BOX (toolbar1), action_group, "Examples", _("Examples"), FALSE);
  GtkWidget *toolbar_divider = gtk_separator_new (GTK_ORIENTATION_VERTICAL);
  gtk_box_pack_start (GTK_BOX (toolbar1), toolbar_divider, FALSE, FALSE, 5);
  toolbar_button (GTK_BOX (toolbar1), action_group, "Assemble", _("Assemble"), FALSE);
  toolbar_button (GTK_BOX (toolbar1), action_group, "Execute", _("Run"), TRUE);
  toolbar_button (GTK_BOX (toolbar1), action_group, "StartDebug", _("Debug"), FALSE);
  toolbar_button (GTK_BOX (toolbar1), action_group, "Pause", _("Pause"), FALSE);
  toolbar_button (GTK_BOX (toolbar1), action_group, "Continue", _("Continue"), FALSE);
  toolbar_button (GTK_BOX (toolbar1), action_group, "StepIn", _("Step"), FALSE);
  toolbar_button (GTK_BOX (toolbar1), action_group, "RunToCursor", _("To Cursor"), FALSE);
  toolbar_button (GTK_BOX (toolbar1), action_group, "StopExec", _("Stop"), FALSE);
  toolbar_button (GTK_BOX (toolbar1), action_group, "Watchpoints", _("Watchpoints"), FALSE);
  toolbar_button (GTK_BOX (toolbar1), action_group, "Keybindings", _("Keybinds"), FALSE);
  gui_keybinds_init (window_main, action_group);
  gtk_widget_show_all (toolbar1);

  hbox_main = HBOX (0);
  gtk_widget_show (hbox_main);
  gtk_box_pack_start (GTK_BOX (vbox_main), hbox_main, TRUE, TRUE, 0);

  vbox_left = VBOX (0);
  gtk_widget_show (vbox_left);
  gtk_style_context_add_class (gtk_widget_get_style_context (hbox_main), "zt47-workbench");
  outer_split = gtk_paned_new (GTK_ORIENTATION_HORIZONTAL);
  gtk_box_pack_start (GTK_BOX (hbox_main), outer_split, TRUE, TRUE, 0);
  gtk_widget_show (outer_split);

  sidebar = gtk_scrolled_window_new (NULL, NULL);
  gtk_scrolled_window_set_shadow_type (GTK_SCROLLED_WINDOW (sidebar), GTK_SHADOW_NONE);
  gtk_style_context_add_class (gtk_widget_get_style_context (sidebar), "zt47-sidebar");
  gtk_scrolled_window_set_policy (GTK_SCROLLED_WINDOW (sidebar), GTK_POLICY_AUTOMATIC,
                                  GTK_POLICY_AUTOMATIC);
  gtk_paned_pack1 (GTK_PANED (outer_split), sidebar, FALSE, TRUE);
  gtk_widget_show (sidebar);
  vbox_data = VBOX (8);
  gtk_widget_set_size_request (vbox_data, 174, -1);
  gtk_container_add (GTK_CONTAINER (sidebar), vbox_data);
  gtk_widget_show (vbox_data);

  utilities = gtk_expander_new (_("Utilities"));
  gtk_style_context_add_class (gtk_widget_get_style_context (utilities), "zt47-utilities");
  gtk_container_add (GTK_CONTAINER (utilities), vbox_left);
  gtk_box_pack_start (GTK_BOX (vbox_data), utilities, FALSE, FALSE, 0);
  gtk_widget_show (utilities);

  frame_dec_hex = gtk_frame_new (NULL);
  gtk_widget_show (frame_dec_hex);
  gtk_box_pack_start (GTK_BOX (vbox_left), frame_dec_hex, FALSE, FALSE, 0);
  gtk_container_set_border_width (GTK_CONTAINER (frame_dec_hex), 5);

  grid_dec_hex = gtk_grid_new();
  gtk_grid_set_column_spacing (GTK_GRID (grid_dec_hex), 5);
  gtk_grid_set_row_spacing (GTK_GRID (grid_dec_hex), 5);
  gtk_widget_show (grid_dec_hex);
  gtk_container_add (GTK_CONTAINER (frame_dec_hex), grid_dec_hex);
  gtk_container_set_border_width (GTK_CONTAINER (grid_dec_hex), 5);

  label154 = gtk_label_new (_("Decimal"));
  gtk_widget_show (label154);
  gtk_grid_attach (GTK_GRID (grid_dec_hex), label154, 0, 0, 1, 1);
  gtk_label_set_justify (GTK_LABEL (label154), GTK_JUSTIFY_LEFT);

  main_entry_dec = gtk_entry_new ();
  gtk_widget_show (main_entry_dec);
  gtk_grid_attach (GTK_GRID (grid_dec_hex), main_entry_dec, 0, 1, 1, 1);
  gtk_entry_set_width_chars (GTK_ENTRY (main_entry_dec), 6);
  gtk_widget_set_hexpand (main_entry_dec, TRUE);
  gtk_widget_set_tooltip_text (main_entry_dec, _("Enter a decimal number"));
  gtk_entry_set_text (GTK_ENTRY (main_entry_dec), "0");

  main_but_to_hex = button_from_stock_img_custom_label (_("To Hex"),
		  IMG_STOCK_GO_FORWARD);
  gtk_widget_show (main_but_to_hex);
  gtk_grid_attach (GTK_GRID (grid_dec_hex), main_but_to_hex, 0, 2, 1, 1);
  gtk_widget_set_tooltip_text (main_but_to_hex, _("Convert this number to hexadecimal"));

  label155 = gtk_label_new (_("Hex"));
  gtk_widget_show (label155);
  gtk_grid_attach (GTK_GRID (grid_dec_hex), label155, 1, 0, 1, 1);
  gtk_label_set_justify (GTK_LABEL (label155), GTK_JUSTIFY_LEFT);

  main_entry_hex = gtk_entry_new ();
  gtk_widget_show (main_entry_hex);
  gtk_grid_attach (GTK_GRID (grid_dec_hex), main_entry_hex, 1, 1, 1, 1);
  gtk_entry_set_width_chars (GTK_ENTRY (main_entry_hex), 6);
  gtk_widget_set_hexpand (main_entry_hex, TRUE);
  gtk_widget_set_tooltip_text (main_entry_hex, _("Enter a hexadecimal number"));
  gtk_entry_set_text (GTK_ENTRY (main_entry_hex), "0");

  main_but_to_dec = button_from_stock_img_custom_label (_("To Dec"),
		  IMG_STOCK_GO_BACK);
  gtk_widget_show (main_but_to_dec);
  gtk_grid_attach (GTK_GRID (grid_dec_hex), main_but_to_dec, 1, 2, 1, 1);
  gtk_widget_set_tooltip_text (main_but_to_dec, _("Convert this number to decimal"));

  hbox38 = HBOX (5);
  gtk_widget_show (hbox38);
  gtk_frame_set_label_widget (GTK_FRAME (frame_dec_hex), hbox38);

  image369 = IMAGE_FROM_STOCK (IMG_STOCK_DIALOG_INFO, GTK_ICON_SIZE_BUTTON);
  gtk_widget_show (image369);
  gtk_box_pack_start (GTK_BOX (hbox38), image369, FALSE, FALSE, 0);

  label153 = gtk_label_new (g_strconcat("<b>", _("Decimal - Hex Conversion"), "</b>", NULL));
  gtk_widget_show (label153);
  gtk_box_pack_start (GTK_BOX (hbox38), label153, FALSE, FALSE, 0);
  gtk_label_set_use_markup (GTK_LABEL (label153), TRUE);
  gtk_label_set_justify (GTK_LABEL (label153), GTK_JUSTIFY_LEFT);

  frame_io_ports = gtk_frame_new (NULL);
  gtk_widget_show (frame_io_ports);
  gtk_box_pack_start (GTK_BOX (vbox_left), frame_io_ports, FALSE, FALSE, 0);
  gtk_container_set_border_width (GTK_CONTAINER (frame_io_ports), 5);

  grid_io_update = gtk_grid_new();
  gtk_grid_set_column_spacing (GTK_GRID (grid_io_update), 5);
  gtk_grid_set_row_spacing (GTK_GRID (grid_io_update), 5);
  gtk_widget_show (grid_io_update);
  gtk_container_add (GTK_CONTAINER (frame_io_ports), grid_io_update);
  gtk_container_set_border_width (GTK_CONTAINER (grid_io_update), 5);

  main_io_spin = gtk_spin_button_new_with_range (0, 255, 1);
  gtk_widget_show (main_io_spin);
  gtk_grid_attach (GTK_GRID (grid_io_update), main_io_spin, 0, 0, 1, 1);
  gtk_entry_set_width_chars (GTK_ENTRY (main_io_spin), 5);
  gtk_widget_set_tooltip_text (main_io_spin, _("Change the port address to view here"));
  gtk_spin_button_set_numeric (GTK_SPIN_BUTTON (main_io_spin), TRUE);
  gtk_spin_button_set_wrap (GTK_SPIN_BUTTON (main_io_spin), TRUE);

  main_io_entry = gtk_entry_new ();
  gtk_widget_show (main_io_entry);
  gtk_grid_attach (GTK_GRID (grid_io_update), main_io_entry, 1, 0, 1, 1);
  gtk_widget_set_tooltip_text (main_io_entry, _("Enter new port value and click Update"));
  gtk_entry_set_text (GTK_ENTRY (main_io_entry), "0");
  gtk_entry_set_width_chars (GTK_ENTRY (main_io_entry), 6);
  gtk_widget_set_hexpand (main_io_entry, TRUE);

  main_io_update = button_from_stock_img_custom_label (_("Update Port Value"),
		  IMG_STOCK_REFRESH);
  gtk_widget_show (main_io_update);
  gtk_grid_attach (GTK_GRID (grid_io_update), main_io_update, 0, 1, 2, 1);
  gtk_widget_set_tooltip_text (main_io_update, _("Update the port value"));

  hbox36 = HBOX (5);
  gtk_widget_show (hbox36);
  gtk_frame_set_label_widget (GTK_FRAME (frame_io_ports), hbox36);

  image367 = IMAGE_FROM_STOCK (IMG_STOCK_JUSTIFY_FILL, GTK_ICON_SIZE_BUTTON);
  gtk_widget_show (image367);
  gtk_box_pack_start (GTK_BOX (hbox36), image367, FALSE, FALSE, 0);

  label164 = gtk_label_new (g_strconcat("<b>", _("I/O Ports"), "</b>", NULL));
  gtk_widget_show (label164);
  gtk_box_pack_start (GTK_BOX (hbox36), label164, FALSE, FALSE, 0);
  gtk_label_set_use_markup (GTK_LABEL (label164), TRUE);
  gtk_label_set_justify (GTK_LABEL (label164), GTK_JUSTIFY_LEFT);

  frame_memory = gtk_frame_new (NULL);
  gtk_widget_show (frame_memory);
  gtk_box_pack_start (GTK_BOX (vbox_left), frame_memory, FALSE, FALSE, 0);
  gtk_container_set_border_width (GTK_CONTAINER (frame_memory), 5);

  grid_memory_update = gtk_grid_new();
  gtk_grid_set_column_spacing (GTK_GRID (grid_memory_update), 5);
  gtk_grid_set_row_spacing (GTK_GRID (grid_memory_update), 5);
  gtk_widget_show (grid_memory_update);
  gtk_container_add (GTK_CONTAINER (frame_memory), grid_memory_update);
  gtk_container_set_border_width (GTK_CONTAINER (grid_memory_update), 5);

  main_mem_spin = gtk_spin_button_new_with_range (0, 65535, 1);
  gtk_widget_show (main_mem_spin);
  gtk_grid_attach (GTK_GRID (grid_memory_update), main_mem_spin, 0, 0, 1, 1);
  gtk_entry_set_width_chars (GTK_ENTRY (main_mem_spin), 5);
  gtk_widget_set_tooltip_text (main_mem_spin, _("Change the memory location to view here"));
  gtk_spin_button_set_numeric (GTK_SPIN_BUTTON (main_mem_spin), TRUE);
  gtk_spin_button_set_wrap (GTK_SPIN_BUTTON (main_mem_spin), TRUE);

  main_mem_entry = gtk_entry_new ();
  gtk_widget_show (main_mem_entry);
  gtk_grid_attach (GTK_GRID (grid_memory_update), main_mem_entry, 1, 0, 1, 1);
  gtk_widget_set_tooltip_text (main_mem_entry, _("Edit new value and click Update"));
  gtk_entry_set_text (GTK_ENTRY (main_mem_entry), "0");
  gtk_entry_set_width_chars (GTK_ENTRY (main_mem_entry), 6);
  gtk_widget_set_hexpand (main_mem_entry, TRUE);

  main_mem_update = button_from_stock_img_custom_label (_("Update Memory"),
		  IMG_STOCK_REFRESH);
  gtk_widget_show (main_mem_update);
  gtk_grid_attach (GTK_GRID (grid_memory_update), main_mem_update, 0, 1, 2, 1);
  gtk_widget_set_tooltip_text (main_mem_update, _("Update the current memory location"));

  hbox37 = HBOX (5);
  gtk_widget_show (hbox37);
  gtk_frame_set_label_widget (GTK_FRAME (frame_memory), hbox37);

  image368 = IMAGE_FROM_STOCK (IMG_STOCK_JUSTIFY_FILL, GTK_ICON_SIZE_BUTTON);
  gtk_widget_show (image368);
  gtk_box_pack_start (GTK_BOX (hbox37), image368, FALSE, FALSE, 0);

  label165 = gtk_label_new (g_strconcat("<b>", _("Memory"), "</b>", NULL));
  gtk_widget_show (label165);
  gtk_box_pack_start (GTK_BOX (hbox37), label165, FALSE, FALSE, 0);
  gtk_label_set_use_markup (GTK_LABEL (label165), TRUE);
  gtk_label_set_justify (GTK_LABEL (label165), GTK_JUSTIFY_LEFT);

  workspace_pane = gtk_paned_new (GTK_ORIENTATION_HORIZONTAL);
  gtk_widget_show (workspace_pane);
  gtk_paned_pack2 (GTK_PANED (outer_split), workspace_pane, TRUE, TRUE);
  workspace_user_resized = FALSE;
  last_workspace_alloc_width = 0;
  g_signal_connect_after (outer_split, "size-allocate", G_CALLBACK (set_initial_outer_split), NULL);
  g_signal_connect (workspace_pane, "notify::position",
                    G_CALLBACK (on_workspace_position_notify), NULL);
  g_signal_connect_after (workspace_pane, "size-allocate",
                          G_CALLBACK (set_initial_workspace_split), NULL);

  inspector = VBOX (0);
  gtk_widget_show (inspector);
  gtk_widget_set_size_request (inspector, 290, -1);
  gtk_paned_pack2 (GTK_PANED (workspace_pane), inspector, FALSE, TRUE);

  center_box = VBOX (4);
  gtk_widget_show (center_box);
  gtk_widget_set_size_request (center_box, 260, -1);
  gtk_paned_pack1 (GTK_PANED (workspace_pane), center_box, TRUE, TRUE);
  gtk_container_set_border_width (GTK_CONTAINER (center_box), 8);

  hbox24 = HBOX (6);
  gtk_widget_show (hbox24);
  gtk_box_pack_start (GTK_BOX (center_box), hbox24, FALSE, FALSE, 2);

  label147 = gtk_label_new_with_mnemonic (_("_Load address"));
  gtk_widget_show (label147);
  gtk_box_pack_start (GTK_BOX (hbox24), label147, FALSE, FALSE, 0);
  gtk_label_set_justify (GTK_LABEL (label147), GTK_JUSTIFY_LEFT);

  main_entry_sa = gtk_entry_new ();
  gtk_widget_show (main_entry_sa);
  gtk_entry_set_placeholder_text (GTK_ENTRY (main_entry_sa), "4200h");
  gtk_entry_set_width_chars (GTK_ENTRY (main_entry_sa), 11);
  gtk_label_set_mnemonic_widget (GTK_LABEL (label147), main_entry_sa);
  atk_object_set_name (gtk_widget_get_accessible (main_entry_sa), _("Program load address"));
  gtk_box_pack_start (GTK_BOX (hbox24), main_entry_sa, FALSE, FALSE, 0);
  gtk_widget_set_tooltip_text (main_entry_sa, _("Enter the program load address (default 4200h). End hexadecimal addresses with 'h'."));
  gtk_entry_set_max_length (GTK_ENTRY (main_entry_sa), 100);

  center_split = gtk_paned_new (GTK_ORIENTATION_VERTICAL);
  gtk_widget_show (center_split);
  gtk_box_pack_start (GTK_BOX (center_box), center_split, TRUE, TRUE, 0);
  g_signal_connect_after (center_split, "size-allocate", G_CALLBACK (set_initial_center_split), NULL);

  main_vbox_center = VBOX (0);
  gtk_widget_show (main_vbox_center);
  gtk_widget_set_size_request (main_vbox_center, -1, 140);
  g_object_set (main_vbox_center, "margin-bottom", 4, NULL);
  gtk_paned_pack1 (GTK_PANED (center_split), main_vbox_center, TRUE, TRUE);

  notebook5 = gtk_notebook_new ();
  gtk_notebook_set_show_tabs (GTK_NOTEBOOK (notebook5), FALSE);
  gtk_notebook_set_show_border (GTK_NOTEBOOK (notebook5), FALSE);
  gtk_widget_show (notebook5);
  gtk_box_pack_start (GTK_BOX (inspector), inspector_navigation (GTK_NOTEBOOK (notebook5)), FALSE, TRUE, 0);
  gtk_box_pack_start (GTK_BOX (inspector), notebook5, TRUE, TRUE, 0);

  main_data_scroll = gtk_scrolled_window_new (NULL, NULL);
  gtk_widget_show (main_data_scroll);
  gtk_container_add (GTK_CONTAINER (notebook5), main_data_scroll);
  g_object_set (main_data_scroll, "margin", 8, NULL);
  gtk_scrolled_window_set_shadow_type (GTK_SCROLLED_WINDOW (main_data_scroll), GTK_SHADOW_NONE);
  gtk_style_context_add_class (gtk_widget_get_style_context (main_data_scroll), "zt47-table-frame");
  gtk_scrolled_window_set_policy (GTK_SCROLLED_WINDOW (main_data_scroll), GTK_POLICY_AUTOMATIC, GTK_POLICY_AUTOMATIC);

  hbox25 = HBOX (5);
  gtk_widget_show (hbox25);
  gtk_notebook_set_tab_label (GTK_NOTEBOOK (notebook5), gtk_notebook_get_nth_page (GTK_NOTEBOOK (notebook5), 0), hbox25);

  image232 = IMAGE_FROM_STOCK (IMG_STOCK_EXECUTE, GTK_ICON_SIZE_BUTTON);
  gtk_widget_show (image232);
  gtk_box_pack_start (GTK_BOX (hbox25), image232, TRUE, TRUE, 0);

  label148 = gtk_label_new (_("Data"));
  gtk_widget_show (label148);
  gtk_box_pack_start (GTK_BOX (hbox25), label148, FALSE, FALSE, 0);
  gtk_label_set_justify (GTK_LABEL (label148), GTK_JUSTIFY_LEFT);

  main_stack_scroll = gtk_scrolled_window_new (NULL, NULL);
  gtk_widget_show (main_stack_scroll);
  gtk_container_add (GTK_CONTAINER (notebook5), main_stack_scroll);
  g_object_set (main_stack_scroll, "margin", 8, NULL);
  gtk_scrolled_window_set_shadow_type (GTK_SCROLLED_WINDOW (main_stack_scroll), GTK_SHADOW_NONE);
  gtk_style_context_add_class (gtk_widget_get_style_context (main_stack_scroll), "zt47-table-frame");
  gtk_scrolled_window_set_policy (GTK_SCROLLED_WINDOW (main_stack_scroll), GTK_POLICY_AUTOMATIC, GTK_POLICY_AUTOMATIC);

  hbox26 = HBOX (5);
  gtk_widget_show (hbox26);
  gtk_notebook_set_tab_label (GTK_NOTEBOOK (notebook5), gtk_notebook_get_nth_page (GTK_NOTEBOOK (notebook5), 1), hbox26);

  image233 = IMAGE_FROM_STOCK (IMG_STOCK_EXECUTE, GTK_ICON_SIZE_BUTTON);
  gtk_widget_show (image233);
  gtk_box_pack_start (GTK_BOX (hbox26), image233, TRUE, TRUE, 0);

  label149 = gtk_label_new (_("Stack"));
  gtk_widget_show (label149);
  gtk_box_pack_start (GTK_BOX (hbox26), label149, FALSE, FALSE, 0);
  gtk_label_set_justify (GTK_LABEL (label149), GTK_JUSTIFY_LEFT);

  main_keypad_scroll = gtk_scrolled_window_new (NULL, NULL);
  gtk_widget_show (main_keypad_scroll);
  gtk_container_add (GTK_CONTAINER (notebook5), main_keypad_scroll);
  g_object_set (main_keypad_scroll, "margin", 8, NULL);
  gtk_scrolled_window_set_shadow_type (GTK_SCROLLED_WINDOW (main_keypad_scroll), GTK_SHADOW_NONE);
  gtk_style_context_add_class (gtk_widget_get_style_context (main_keypad_scroll), "zt47-table-frame");
  gtk_scrolled_window_set_policy (GTK_SCROLLED_WINDOW (main_keypad_scroll), GTK_POLICY_AUTOMATIC, GTK_POLICY_AUTOMATIC);

  hbox40 = HBOX (5);
  gtk_widget_show (hbox40);
  gtk_notebook_set_tab_label (GTK_NOTEBOOK (notebook5), gtk_notebook_get_nth_page (GTK_NOTEBOOK (notebook5), 2), hbox40);

  image371 = IMAGE_FROM_STOCK (IMG_STOCK_KEYPAD, GTK_ICON_SIZE_BUTTON);
  gtk_widget_show (image371);
  gtk_box_pack_start (GTK_BOX (hbox40), image371, TRUE, TRUE, 0);

  label168 = gtk_label_new (_("KeyPad"));
  gtk_widget_show (label168);
  gtk_box_pack_start (GTK_BOX (hbox40), label168, FALSE, FALSE, 0);
  gtk_label_set_justify (GTK_LABEL (label168), GTK_JUSTIFY_LEFT);
   
  vbox19 = VBOX (6);
  gtk_widget_show (vbox19);
  gtk_container_add (GTK_CONTAINER (notebook5), vbox19);
  gtk_container_set_border_width (GTK_CONTAINER (vbox19), 8);
  gtk_notebook_set_tab_label_text (GTK_NOTEBOOK (notebook5), gtk_notebook_get_nth_page (GTK_NOTEBOOK (notebook5), 3), _("Memory"));
  
  hbox48 = HBOX (6);
  gtk_style_context_add_class (gtk_widget_get_style_context (hbox48), "zt47-memory-tools");
  gtk_widget_show (hbox48);
  gtk_box_pack_start (GTK_BOX (vbox19), hbox48, FALSE, TRUE, 0);
  
  label179 = gtk_label_new_with_mnemonic (_("_Address"));
  gtk_widget_show (label179);
  gtk_box_pack_start (GTK_BOX (hbox48), label179, FALSE, FALSE, 0);
  
  mem_list_start = gtk_entry_new ();
  gtk_entry_set_placeholder_text (GTK_ENTRY (mem_list_start), "0000h");
  gtk_entry_set_width_chars (GTK_ENTRY (mem_list_start), 6);
  gtk_widget_set_hexpand (mem_list_start, TRUE);
  gtk_label_set_mnemonic_widget (GTK_LABEL (label179), mem_list_start);
  gtk_widget_show (mem_list_start);
  gtk_box_pack_start (GTK_BOX (hbox48), mem_list_start, TRUE, TRUE, 0);
  
  button12 = gtk_button_new_with_label (_("Go"));
  gtk_widget_show (button12);
  gtk_box_pack_start (GTK_BOX (hbox48), button12, FALSE, FALSE, 0);

  memory_write = gtk_button_new_with_mnemonic (_("_Write Data…"));
  gtk_widget_set_tooltip_text (memory_write, _("Write one or more bytes starting at the selected address."));
  gtk_widget_show (memory_write);
  gtk_box_pack_start (GTK_BOX (hbox48), memory_write, FALSE, FALSE, 0);
  
  main_memory_scroll = gtk_scrolled_window_new (NULL, NULL);
  gtk_widget_show (main_memory_scroll);
  gtk_box_pack_start (GTK_BOX (vbox19), main_memory_scroll, TRUE, TRUE, 0);
  gtk_scrolled_window_set_shadow_type (GTK_SCROLLED_WINDOW (main_memory_scroll), GTK_SHADOW_NONE);
  gtk_style_context_add_class (gtk_widget_get_style_context (main_memory_scroll), "zt47-table-frame");
  gtk_scrolled_window_set_policy (GTK_SCROLLED_WINDOW (main_memory_scroll), GTK_POLICY_AUTOMATIC, GTK_POLICY_AUTOMATIC);

  vbox20 = VBOX (6);
  gtk_widget_show (vbox20);
  gtk_container_add (GTK_CONTAINER (notebook5), vbox20);
  gtk_container_set_border_width (GTK_CONTAINER (vbox20), 8);
  gtk_notebook_set_tab_label_text (GTK_NOTEBOOK (notebook5), gtk_notebook_get_nth_page (GTK_NOTEBOOK (notebook5), 4), _("I/O Ports"));
  
  hbox49 = HBOX (6);
  gtk_widget_show (hbox49);
  gtk_box_pack_start (GTK_BOX (vbox20), hbox49, FALSE, TRUE, 0);
  
  label182 = gtk_label_new_with_mnemonic (_("_Port"));
  gtk_widget_show (label182);
  gtk_box_pack_start (GTK_BOX (hbox49), label182, FALSE, FALSE, 0);
  
  io_list_start = gtk_entry_new ();
  gtk_entry_set_placeholder_text (GTK_ENTRY (io_list_start), "00h");
  gtk_entry_set_width_chars (GTK_ENTRY (io_list_start), 6);
  gtk_label_set_mnemonic_widget (GTK_LABEL (label182), io_list_start);
  gtk_widget_show (io_list_start);
  gtk_box_pack_start (GTK_BOX (hbox49), io_list_start, TRUE, TRUE, 0);
  
  button13 = gtk_button_new_with_label (_("Go"));
  gtk_widget_show (button13);
  gtk_box_pack_start (GTK_BOX (hbox49), button13, FALSE, FALSE, 0);
  
  main_io_scroll = gtk_scrolled_window_new (NULL, NULL);
  gtk_widget_show (main_io_scroll);
  gtk_box_pack_start (GTK_BOX (vbox20), main_io_scroll, TRUE, TRUE, 0);
  gtk_scrolled_window_set_shadow_type (GTK_SCROLLED_WINDOW (main_io_scroll), GTK_SHADOW_NONE);
  gtk_style_context_add_class (gtk_widget_get_style_context (main_io_scroll), "zt47-table-frame");
  gtk_scrolled_window_set_policy (GTK_SCROLLED_WINDOW (main_io_scroll), GTK_POLICY_AUTOMATIC, GTK_POLICY_AUTOMATIC);

  g_object_set_data (G_OBJECT (notebook5), "Memory", vbox19);
  g_object_set_data (G_OBJECT (notebook5), "I/O", vbox20);
  g_object_set_data (G_OBJECT (notebook5), "Data", main_data_scroll);
  g_object_set_data (G_OBJECT (notebook5), "Stack", main_stack_scroll);
  g_object_set_data (G_OBJECT (notebook5), "Keypad", main_keypad_scroll);
  gtk_notebook_set_current_page (GTK_NOTEBOOK (notebook5),
                                 gtk_notebook_page_num (GTK_NOTEBOOK (notebook5), vbox19));

  diagnostics = VBOX (4);
  gtk_widget_set_size_request (diagnostics, -1, 78);
  g_object_set (diagnostics, "margin-top", 4, NULL);
  gtk_style_context_add_class (gtk_widget_get_style_context (diagnostics), "zt47-diagnostics");
  GtkWidget *diagnostic_title = gtk_label_new (_("Diagnostics"));
  gtk_widget_set_halign (diagnostic_title, GTK_ALIGN_START);
  gtk_style_context_add_class (gtk_widget_get_style_context (diagnostic_title), "zt47-section-title");
  gtk_box_pack_start (GTK_BOX (diagnostics), diagnostic_title, FALSE, FALSE, 0);
  gtk_paned_pack2 (GTK_PANED (center_split), diagnostics, FALSE, TRUE);
  gtk_widget_show_all (diagnostics);

  main_progressbar = gtk_progress_bar_new();
  main_statusbar = gtk_statusbar_new();
  gtk_widget_show (main_statusbar);
  status_box = HBOX (2);
  gtk_style_context_add_class (gtk_widget_get_style_context (status_box), "zt47-statusbar");
  gtk_widget_show (status_box);
  gtk_box_pack_end (GTK_BOX (vbox_main), status_box, FALSE, TRUE, 0);
  gtk_box_pack_start (GTK_BOX (status_box), main_progressbar, FALSE, TRUE, 2);
  gtk_box_pack_start (GTK_BOX (status_box), main_statusbar, TRUE, TRUE, 2);

  g_signal_connect ((gpointer) window_main, "delete_event",
                    G_CALLBACK (on_window_main_delete_event),
                    NULL);
  g_signal_connect ((gpointer) main_entry_dec, "activate",
                    G_CALLBACK (on_main_entry_dec_activate),
                    NULL);
  g_signal_connect ((gpointer) main_but_to_hex, "clicked",
                    G_CALLBACK (on_main_but_to_hex_clicked),
                    NULL);
  g_signal_connect ((gpointer) main_entry_hex, "activate",
                    G_CALLBACK (on_main_entry_hex_activate),
                    NULL);
  g_signal_connect ((gpointer) main_but_to_dec, "clicked",
                    G_CALLBACK (on_main_but_to_dec_clicked),
                    NULL);
  g_signal_connect ((gpointer) main_io_spin, "changed",
                    G_CALLBACK (on_main_io_spin_changed),
                    NULL);
  g_signal_connect ((gpointer) main_io_update, "clicked",
                    G_CALLBACK (on_main_io_update_clicked),
                    NULL);
  g_signal_connect ((gpointer) main_mem_spin, "changed",
                    G_CALLBACK (on_main_mem_spin_changed),
                    NULL);
  g_signal_connect ((gpointer) main_mem_update, "clicked",
                    G_CALLBACK (on_main_mem_update_clicked),
                    NULL);
  g_signal_connect ((gpointer) button13, "clicked",
                    G_CALLBACK (on_io_list_start_clicked),
                    NULL);
  g_signal_connect ((gpointer) io_list_start, "activate",
                    G_CALLBACK (on_io_list_start_changed),
                    NULL);

  /* Store pointers to all widgets, for use by lookup_widget(). */
  GLADE_HOOKUP_OBJECT_NO_REF (window_main, window_main, "window_main");
  GLADE_HOOKUP_OBJECT (window_main, vbox_main, "vbox_main");
  GLADE_HOOKUP_OBJECT (window_main, menubar1, "menubar1");
  GLADE_HOOKUP_OBJECT (window_main, toolbar1, "toolbar1");
  GLADE_HOOKUP_OBJECT (window_main, hbox_main, "hbox_main");
  GLADE_HOOKUP_OBJECT (window_main, vbox_left, "vbox_left");
  GLADE_HOOKUP_OBJECT (window_main, frame_dec_hex, "frame_dec_hex");
  GLADE_HOOKUP_OBJECT (window_main, label154, "label154");
  GLADE_HOOKUP_OBJECT (window_main, main_entry_dec, "main_entry_dec");
  GLADE_HOOKUP_OBJECT (window_main, main_but_to_hex, "main_but_to_hex");
  GLADE_HOOKUP_OBJECT (window_main, label155, "label155");
  GLADE_HOOKUP_OBJECT (window_main, main_entry_hex, "main_entry_hex");
  GLADE_HOOKUP_OBJECT (window_main, main_but_to_dec, "main_but_to_dec");
  GLADE_HOOKUP_OBJECT (window_main, hbox38, "hbox38");
  GLADE_HOOKUP_OBJECT (window_main, image369, "image369");
  GLADE_HOOKUP_OBJECT (window_main, label153, "label153");
  GLADE_HOOKUP_OBJECT (window_main, frame_io_ports, "frame_io_ports");
  GLADE_HOOKUP_OBJECT (window_main, main_io_spin, "main_io_spin");
  GLADE_HOOKUP_OBJECT (window_main, main_io_entry, "main_io_entry");
  GLADE_HOOKUP_OBJECT (window_main, main_io_update, "main_io_update");
  GLADE_HOOKUP_OBJECT (window_main, hbox36, "hbox36");
  GLADE_HOOKUP_OBJECT (window_main, image367, "image367");
  GLADE_HOOKUP_OBJECT (window_main, label164, "label164");
  GLADE_HOOKUP_OBJECT (window_main, frame_memory, "frame_memory");
  GLADE_HOOKUP_OBJECT (window_main, main_mem_spin, "main_mem_spin");
  GLADE_HOOKUP_OBJECT (window_main, main_mem_entry, "main_mem_entry");
  GLADE_HOOKUP_OBJECT (window_main, main_mem_update, "main_mem_update");
  GLADE_HOOKUP_OBJECT (window_main, hbox37, "hbox37");
  GLADE_HOOKUP_OBJECT (window_main, image368, "image368");
  GLADE_HOOKUP_OBJECT (window_main, label165, "label165");
  GLADE_HOOKUP_OBJECT (window_main, vbox_data, "vbox_data");
  GLADE_HOOKUP_OBJECT (window_main, outer_split, "outer_split");
  GLADE_HOOKUP_OBJECT (window_main, workspace_pane, "workspace_pane");
  GLADE_HOOKUP_OBJECT (window_main, center_split, "center_split");
  GLADE_HOOKUP_OBJECT (window_main, sidebar, "zt47_sidebar");
  GLADE_HOOKUP_OBJECT (window_main, utilities, "zt47_utilities");
  GLADE_HOOKUP_OBJECT (window_main, inspector, "zt47_inspector");
  GLADE_HOOKUP_OBJECT (window_main, diagnostics, "zt47_diagnostics");
  GLADE_HOOKUP_OBJECT (window_main, main_vbox_center, "main_vbox_center");
  GLADE_HOOKUP_OBJECT (window_main, hbox24, "hbox24");
  GLADE_HOOKUP_OBJECT (window_main, label147, "label147");
  GLADE_HOOKUP_OBJECT (window_main, main_entry_sa, "main_entry_sa");
  GLADE_HOOKUP_OBJECT (window_main, notebook5, "notebook5");
  GLADE_HOOKUP_OBJECT (window_main, main_data_scroll, "main_data_scroll");
  GLADE_HOOKUP_OBJECT (window_main, hbox25, "hbox25");
  GLADE_HOOKUP_OBJECT (window_main, image232, "image232");
  GLADE_HOOKUP_OBJECT (window_main, label148, "label148");
  GLADE_HOOKUP_OBJECT (window_main, main_stack_scroll, "main_stack_scroll");
  GLADE_HOOKUP_OBJECT (window_main, hbox26, "hbox26");
  GLADE_HOOKUP_OBJECT (window_main, image233, "image233");
  GLADE_HOOKUP_OBJECT (window_main, label149, "label149");
  GLADE_HOOKUP_OBJECT (window_main, main_keypad_scroll, "main_keypad_scroll");
  GLADE_HOOKUP_OBJECT (window_main, hbox40, "hbox40");
  GLADE_HOOKUP_OBJECT (window_main, image371, "image371");
  GLADE_HOOKUP_OBJECT (window_main, label168, "label168");
  GLADE_HOOKUP_OBJECT (window_main, vbox19, "vbox19");
  GLADE_HOOKUP_OBJECT (window_main, hbox48, "hbox48");
  GLADE_HOOKUP_OBJECT (window_main, label179, "label179");
  GLADE_HOOKUP_OBJECT (window_main, mem_list_start, "mem_list_start");
  GLADE_HOOKUP_OBJECT (window_main, button12, "mem_go");
  GLADE_HOOKUP_OBJECT (window_main, memory_write, "mem_write");
  GLADE_HOOKUP_OBJECT (window_main, main_memory_scroll, "main_memory_scroll");
  GLADE_HOOKUP_OBJECT (window_main, vbox20, "vbox20");
  GLADE_HOOKUP_OBJECT (window_main, hbox49, "hbox49");
  GLADE_HOOKUP_OBJECT (window_main, label182, "label182");
  GLADE_HOOKUP_OBJECT (window_main, io_list_start, "io_list_start");
  GLADE_HOOKUP_OBJECT (window_main, button13, "button13");
  GLADE_HOOKUP_OBJECT (window_main, main_io_scroll, "main_io_scroll");
  GLADE_HOOKUP_OBJECT (window_main, main_progressbar, "main_progressbar");
  GLADE_HOOKUP_OBJECT (window_main, main_statusbar, "main_statusbar");
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_ui_manager_get_action (ui_manager, "/MainMenu/FileMenu/New"), "newfile"); 
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_ui_manager_get_action (ui_manager, "/MainMenu/FileMenu/Open"), "openfile"); 
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_ui_manager_get_action (ui_manager, "/MainMenu/FileMenu/Save"), "savefile"); 
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_ui_manager_get_action (ui_manager, "/MainMenu/FileMenu/SaveAs"), "savefileas"); 
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_ui_manager_get_action (ui_manager, "/MainMenu/ResetMenu/Registers"), "resetregisters"); 
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_ui_manager_get_action (ui_manager, "/MainMenu/ResetMenu/Flags"), "resetflags"); 
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_ui_manager_get_action (ui_manager, "/MainMenu/ResetMenu/IOPorts"), "resetports"); 
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_ui_manager_get_action (ui_manager, "/MainMenu/ResetMenu/Memory"), "resetmemory"); 
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_ui_manager_get_action (ui_manager, "/MainMenu/ResetMenu/ResetAll"), "resetall"); 
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_ui_manager_get_action (ui_manager, "/MainMenu/AssemblerMenu/Assemble"), "assemble"); 
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_ui_manager_get_action (ui_manager, "/MainMenu/AssemblerMenu/Listing"), "listing"); 
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_ui_manager_get_action (ui_manager, "/MainMenu/AssemblerMenu/Execute"), "run");
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_ui_manager_get_action (ui_manager, "/MainMenu/DebugMenu/StepIn"), "step_in");
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_ui_manager_get_action (ui_manager, "/MainMenu/DebugMenu/StepOver"), "step_over");
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_ui_manager_get_action (ui_manager, "/MainMenu/DebugMenu/StepOut"), "step_out");
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_ui_manager_get_action (ui_manager, "/MainMenu/DebugMenu/StopExec"), "stop_debug"); 

  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_action_group_get_action (action_group, "StartDebug"), "start_debug");
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_action_group_get_action (action_group, "Pause"), "pause");
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_action_group_get_action (action_group, "Continue"), "continue");
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_action_group_get_action (action_group, "RunToCursor"), "run_to_cursor");
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_action_group_get_action (action_group, "Watchpoints"), "watchpoints");
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_action_group_get_action (action_group, "ZoomIn"), "zoom_in");
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_action_group_get_action (action_group, "ZoomOut"), "zoom_out");
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_action_group_get_action (action_group, "Keybindings"), "keybindings");
  GLADE_HOOKUP_ACTION_OBJECT (window_main, gtk_action_group_get_action (action_group, "Examples"), "examples");
  return window_main;
}

void
create_dialog_about (void)
{
  gchar **authors = read_authors();
  const gchar *documenters[] = {
    "Sridhar Ratnakumar (srid@srid.ca)",
    NULL
  };
  gchar *copyright = "Copyright (C) 2003 Sridhar Ratnakumar";
  // TRANSLATORS: Replace this string with your names, one name per line.
  gchar *translators = _("translator_credits");
  GdkPixbuf *dialog_about_logo_pixbuf;
  GdkPixbuf *dialog_about_icon_pixbuf;

  if (!strcmp (translators, "translator_credits"))
    translators = NULL;
  dialog_about_logo_pixbuf = create_pixbuf_sized ("gnusim8085.svg", 144, 144);
  if (!dialog_about_logo_pixbuf)
    dialog_about_logo_pixbuf = create_pixbuf_sized ("gnusim8085.ico", 144, 144);
  if (!dialog_about_logo_pixbuf)
    dialog_about_logo_pixbuf = create_pixbuf_sized ("gnusim8085.png", 144, 144);

  dialog_about_icon_pixbuf = create_pixbuf ("gnusim8085.svg");
  if (!dialog_about_icon_pixbuf)
    dialog_about_icon_pixbuf = create_pixbuf ("gnusim8085.ico");
  if (!dialog_about_icon_pixbuf)
    dialog_about_icon_pixbuf = create_pixbuf ("gnusim8085.png");

  gtk_show_about_dialog (NULL,
						 "program-name", "ZT47-8085-Sim",
						 "version", VERSION,
						 "comments", _("Intel 8085 simulator and debugger, based on GNUSim8085."),
						 "copyright", copyright,
						 "website", PACKAGE_URL,
						 "logo", dialog_about_logo_pixbuf,
						 "icon", dialog_about_icon_pixbuf,
						 "authors", authors,
						 "documenters", documenters,
						 "translator-credits", translators,
						 "border-width", 5,
						 "license-type", GTK_LICENSE_GPL_2_0,
						 NULL);

  if (dialog_about_icon_pixbuf)
	g_object_unref (dialog_about_icon_pixbuf);
    
  if (dialog_about_logo_pixbuf)
	g_object_unref (dialog_about_logo_pixbuf);
}

GtkWidget*
create_window_listing (void)
{
  GtkWidget *window_listing;
  GdkPixbuf *window_listing_icon_pixbuf;
  GtkWidget *listing_vbox;
  GtkWidget *hbuttonbox1;
  GtkWidget *listing_save;
  GtkWidget *listing_print;

  window_listing = gtk_window_new (GTK_WINDOW_TOPLEVEL);
  gtk_window_set_title (GTK_WINDOW (window_listing), _("Assembler Listing"));
  gtk_window_set_position (GTK_WINDOW (window_listing), GTK_WIN_POS_CENTER);
  gtk_window_set_default_size (GTK_WINDOW (window_listing), 500, 400);
  window_listing_icon_pixbuf = create_pixbuf ("gnusim8085.svg");
  if (!window_listing_icon_pixbuf)
    window_listing_icon_pixbuf = create_pixbuf ("gnusim8085.ico");
  if (!window_listing_icon_pixbuf)
    window_listing_icon_pixbuf = create_pixbuf ("gnusim8085.png");

  if (window_listing_icon_pixbuf)
    {
      gtk_window_set_icon (GTK_WINDOW (window_listing), window_listing_icon_pixbuf);
      g_object_unref (window_listing_icon_pixbuf);
    }

  listing_vbox = VBOX (2);
  gtk_widget_show (listing_vbox);
  gtk_container_add (GTK_CONTAINER (window_listing), listing_vbox);
  gtk_container_set_border_width (GTK_CONTAINER (listing_vbox), 5);

  hbuttonbox1 = HBUTTONBOX();
  gtk_widget_show (hbuttonbox1);
  gtk_button_box_set_layout (GTK_BUTTON_BOX (hbuttonbox1), GTK_BUTTONBOX_CENTER);
  gtk_box_pack_start (GTK_BOX (listing_vbox), hbuttonbox1, FALSE, FALSE, 0);

  listing_save = button_from_stock_img_custom_label (_("Save to file"),
		  IMG_STOCK_SAVE_AS);
  gtk_widget_show (listing_save);
  gtk_box_pack_start (GTK_BOX (hbuttonbox1), listing_save, FALSE, FALSE, 0);
  gtk_widget_set_can_default (listing_save, TRUE);

  g_signal_connect ((gpointer) listing_save, "clicked",
                    G_CALLBACK (on_listing_save_clicked),
                    NULL);

  listing_print = button_from_stock (LABEL_STOCK_PRINT, IMG_STOCK_PRINT);
  gtk_widget_show (listing_print);
  gtk_box_pack_start (GTK_BOX (hbuttonbox1), listing_print, FALSE, FALSE, 0);
  gtk_widget_set_can_default (listing_print, TRUE);

  g_signal_connect ((gpointer) listing_print, "clicked",
                    G_CALLBACK (on_listing_print_clicked),
                    NULL);

  /* Store pointers to all widgets, for use by lookup_widget(). */
  GLADE_HOOKUP_OBJECT_NO_REF (window_listing, window_listing, "window_listing");
  GLADE_HOOKUP_OBJECT (window_listing, listing_vbox, "listing_vbox");
  GLADE_HOOKUP_OBJECT (window_listing, hbuttonbox1, "hbuttonbox1");
  GLADE_HOOKUP_OBJECT (window_listing, listing_save, "listing_save");
  GLADE_HOOKUP_OBJECT (window_listing, listing_save, "listing_print");

  return window_listing;
}

GtkWidget*
create_window_tutorial (void)
{
  GtkWidget *window_tutorial;
  GdkPixbuf *window_tutorial_icon_pixbuf;
  GtkWidget *tutorial_vbox;

  window_tutorial = gtk_window_new (GTK_WINDOW_TOPLEVEL);
  gtk_window_set_title (GTK_WINDOW (window_tutorial), _("Assembler Tutorial"));
  gtk_window_set_position (GTK_WINDOW (window_tutorial), GTK_WIN_POS_CENTER);
  gtk_window_set_default_size (GTK_WINDOW (window_tutorial), 500, 400);
  window_tutorial_icon_pixbuf = create_pixbuf ("gnusim8085.svg");
  if (!window_tutorial_icon_pixbuf)
    window_tutorial_icon_pixbuf = create_pixbuf ("gnusim8085.ico");
  if (!window_tutorial_icon_pixbuf)
    window_tutorial_icon_pixbuf = create_pixbuf ("gnusim8085.png");

  if (window_tutorial_icon_pixbuf)
    {
      gtk_window_set_icon (GTK_WINDOW (window_tutorial), window_tutorial_icon_pixbuf);
      g_object_unref (window_tutorial_icon_pixbuf);
    }

  tutorial_vbox = VBOX (2);
  gtk_widget_show (tutorial_vbox);
  gtk_container_add (GTK_CONTAINER (window_tutorial), tutorial_vbox);
  gtk_container_set_border_width (GTK_CONTAINER (tutorial_vbox), 5);

  /* Store pointers to all widgets, for use by lookup_widget(). */
  GLADE_HOOKUP_OBJECT_NO_REF (window_tutorial, window_tutorial, "window_tutorial");
  GLADE_HOOKUP_OBJECT (window_tutorial, tutorial_vbox, "tutorial_vbox");

  return window_tutorial;
}

GtkWidget*
create_window_start (GtkWindow * parent)
{
  GtkWidget *window_start;
  GdkPixbuf *window_start_icon_pixbuf;
  GtkWidget *vbox15;
  GtkWidget *frame13;
  GtkWidget *vbox16;
  GtkWidget *vbox17;
  GtkWidget *label159;
  GtkWidget *start_but_tutorial;
  GtkWidget *vbox18;
  GtkWidget *label161;
  GtkWidget *start_but_open;
  GtkWidget *label158;
  GtkWidget *start_but_close;
  GtkWidget *label166;

  window_start = gtk_dialog_new ();
  gtk_window_set_transient_for (GTK_WINDOW (window_start), parent);
  gtk_window_set_title (GTK_WINDOW (window_start), _("Welcome to ZT47-8085-Sim"));
  gtk_window_set_position (GTK_WINDOW (window_start), GTK_WIN_POS_CENTER);
  gtk_window_set_modal (GTK_WINDOW (window_start), TRUE);
  gtk_window_set_resizable (GTK_WINDOW (window_start), FALSE);
  window_start_icon_pixbuf = create_pixbuf ("gnusim8085.svg");
  if (!window_start_icon_pixbuf)
    window_start_icon_pixbuf = create_pixbuf ("gnusim8085.ico");
  if (!window_start_icon_pixbuf)
    window_start_icon_pixbuf = create_pixbuf ("gnusim8085.png");

  if (window_start_icon_pixbuf)
    {
      gtk_window_set_icon (GTK_WINDOW (window_start), window_start_icon_pixbuf);
      g_object_unref (window_start_icon_pixbuf);
    }

  vbox15 = gtk_dialog_get_content_area (GTK_DIALOG (window_start));
  gtk_container_set_border_width (GTK_CONTAINER (vbox15), 5);

  frame13 = gtk_frame_new (NULL);
  gtk_widget_show (frame13);
  gtk_box_pack_start (GTK_BOX (vbox15), frame13, TRUE, TRUE, 0);
  gtk_container_set_border_width (GTK_CONTAINER (frame13), 5);

  vbox16 = VBOX (0);
  gtk_widget_show (vbox16);
  gtk_container_add (GTK_CONTAINER (frame13), vbox16);

  vbox17 = VBOX (5);
  gtk_widget_show (vbox17);
  gtk_box_pack_start (GTK_BOX (vbox16), vbox17, FALSE, TRUE, 0);
  gtk_container_set_border_width (GTK_CONTAINER (vbox17), 10);

  label159 = gtk_label_new (_("1. How to use this simulator?"));
  gtk_widget_show (label159);
  gtk_box_pack_start (GTK_BOX (vbox17), label159, FALSE, FALSE, 0);
  gtk_label_set_justify (GTK_LABEL (label159), GTK_JUSTIFY_LEFT);
  gtk_label_set_line_wrap (GTK_LABEL (label159), TRUE);
#if GTK_CHECK_VERSION (3, 16, 0)
  gtk_label_set_xalign (GTK_LABEL (label159), 0);
  gtk_label_set_yalign (GTK_LABEL (label159), 0.5);
#else
  gtk_misc_set_alignment (GTK_MISC (label159), 0, 0.5);
#endif

  start_but_tutorial = button_from_stock_img_custom_label (_("_Tutorial"),
		  IMG_STOCK_HELP);
  gtk_widget_show (start_but_tutorial);
  gtk_box_pack_start (GTK_BOX (vbox17), start_but_tutorial, FALSE, FALSE, 0);
  gtk_widget_set_tooltip_text (start_but_tutorial, _("A short tutorial on writing assembly code!"));

  vbox18 = VBOX (5);
  gtk_widget_show (vbox18);
  gtk_box_pack_start (GTK_BOX (vbox16), vbox18, FALSE, TRUE, 0);
  gtk_container_set_border_width (GTK_CONTAINER (vbox18), 10);

  label161 = gtk_label_new (_("2. Open an existing assembly program."));
  gtk_widget_show (label161);
  gtk_box_pack_start (GTK_BOX (vbox18), label161, FALSE, FALSE, 0);
  gtk_label_set_justify (GTK_LABEL (label161), GTK_JUSTIFY_LEFT);
  gtk_label_set_line_wrap (GTK_LABEL (label161), TRUE);
#if GTK_CHECK_VERSION (3, 16, 0)
  gtk_label_set_xalign (GTK_LABEL (label161), 0);
  gtk_label_set_yalign (GTK_LABEL (label161), 0.5);
#else
  gtk_misc_set_alignment (GTK_MISC (label161), 0, 0.5);
#endif

  start_but_open = button_from_stock_img_custom_label (_("_Open program"),
		  IMG_STOCK_OPEN);
  gtk_widget_show (start_but_open);
  gtk_box_pack_start (GTK_BOX (vbox18), start_but_open, FALSE, FALSE, 0);
  gtk_widget_set_tooltip_text (start_but_open, _("Open an already saved program"));

  label158 = gtk_label_new (_("What do you want to do now?"));
  gtk_widget_show (label158);
  gtk_frame_set_label_widget (GTK_FRAME (frame13), label158);
  gtk_label_set_justify (GTK_LABEL (label158), GTK_JUSTIFY_LEFT);

  start_but_close = button_from_stock (LABEL_STOCK_CLOSE, IMG_STOCK_CLOSE);
  gtk_widget_show (start_but_close);
  gtk_box_pack_end (GTK_BOX (vbox15), start_but_close, FALSE, FALSE, 0);
  gtk_widget_set_can_default (GTK_WIDGET (start_but_close), TRUE);

  label166 = gtk_label_new (_("Don't forget to read the documentation \ngiven in \"doc\" directory."));
  gtk_widget_show (label166);
  gtk_box_pack_start (GTK_BOX (vbox15), label166, FALSE, FALSE, 5);

  g_signal_connect ((gpointer) window_start, "delete_event",
                    G_CALLBACK (gtk_widget_destroy),
                    NULL);
  g_signal_connect ((gpointer) start_but_tutorial, "clicked",
                    G_CALLBACK (on_start_but_tutorial_clicked),
                    NULL);
  g_signal_connect ((gpointer) start_but_open, "clicked",
                    G_CALLBACK (on_start_but_open_clicked),
                    NULL);
  g_signal_connect ((gpointer) start_but_close, "clicked",
                    G_CALLBACK (on_start_but_close_clicked),
                    NULL);

  /* Store pointers to all widgets, for use by lookup_widget(). */
  GLADE_HOOKUP_OBJECT_NO_REF (window_start, window_start, "window_start");
  GLADE_HOOKUP_OBJECT (window_start, vbox15, "vbox15");
  GLADE_HOOKUP_OBJECT (window_start, frame13, "frame13");
  GLADE_HOOKUP_OBJECT (window_start, vbox16, "vbox16");
  GLADE_HOOKUP_OBJECT (window_start, vbox17, "vbox17");
  GLADE_HOOKUP_OBJECT (window_start, label159, "label159");
  GLADE_HOOKUP_OBJECT (window_start, start_but_tutorial, "start_but_tutorial");
  GLADE_HOOKUP_OBJECT (window_start, vbox18, "vbox18");
  GLADE_HOOKUP_OBJECT (window_start, label161, "label161");
  GLADE_HOOKUP_OBJECT (window_start, start_but_open, "start_but_open");
  GLADE_HOOKUP_OBJECT (window_start, label158, "label158");
  GLADE_HOOKUP_OBJECT (window_start, start_but_close, "start_but_close");
  GLADE_HOOKUP_OBJECT (window_start, label166, "label166");

  gtk_widget_grab_focus (start_but_close);
  return window_start;
}

GtkWidget*
create_dialog_isymbol (void)
{
  GtkWidget *dialog_isymbol;
  GdkPixbuf *dialog_isymbol_icon_pixbuf;
  GtkWidget *dialog_vbox1;
  GtkWidget *dialog_isymbol_grid;
  GtkWidget *label170;
  GtkWidget *label171;
  GtkWidget *entry1;
  GtkWidget *label174;
  GtkWidget *isymbol_variables;
  GtkWidget *label175;
  GtkWidget *isymbol_labels;
  GtkWidget *label176;
  GtkWidget *isymbol_macros;

  dialog_isymbol = gtk_dialog_new_with_buttons (_("Choose a symbol"),
												NULL,
												GTK_DIALOG_MODAL,
												GTK_STOCK_CANCEL, GTK_RESPONSE_CANCEL,
												GTK_STOCK_OK, GTK_RESPONSE_OK,
												NULL);
  gtk_window_set_position (GTK_WINDOW (dialog_isymbol), GTK_WIN_POS_MOUSE);
  gtk_window_set_resizable (GTK_WINDOW (dialog_isymbol), FALSE);
  dialog_isymbol_icon_pixbuf = create_pixbuf ("gnusim8085.svg");
  if (!dialog_isymbol_icon_pixbuf)
    dialog_isymbol_icon_pixbuf = create_pixbuf ("gnusim8085.ico");
  if (!dialog_isymbol_icon_pixbuf)
    dialog_isymbol_icon_pixbuf = create_pixbuf ("gnusim8085.png");

  if (dialog_isymbol_icon_pixbuf)
    {
      gtk_window_set_icon (GTK_WINDOW (dialog_isymbol), dialog_isymbol_icon_pixbuf);
      g_object_unref (dialog_isymbol_icon_pixbuf);
    }

  dialog_vbox1 = gtk_dialog_get_content_area (GTK_DIALOG (dialog_isymbol));
  gtk_widget_show (dialog_vbox1);

  dialog_isymbol_grid = gtk_grid_new();
  gtk_grid_set_column_spacing (GTK_GRID (dialog_isymbol_grid), 5);
  gtk_grid_set_row_spacing (GTK_GRID (dialog_isymbol_grid), 5);
  gtk_widget_show (dialog_isymbol_grid);
  gtk_box_pack_start (GTK_BOX (dialog_vbox1), dialog_isymbol_grid, TRUE, TRUE, 0);
  gtk_container_set_border_width (GTK_CONTAINER (dialog_isymbol_grid), 5);

  label170 = gtk_label_new (_("Enter a symbol or choose one from the lists"));
  gtk_widget_show (label170);
  gtk_grid_attach (GTK_GRID (dialog_isymbol_grid), label170, 0, 0, 2, 1);
  gtk_label_set_justify (GTK_LABEL (label170), GTK_JUSTIFY_LEFT);

  label171 = gtk_label_new (_("Enter Symbol"));
  gtk_widget_show (label171);
  gtk_grid_attach (GTK_GRID (dialog_isymbol_grid), label171, 0, 1, 1, 1);
  gtk_label_set_justify (GTK_LABEL (label171), GTK_JUSTIFY_LEFT);

  entry1 = gtk_entry_new ();
  gtk_widget_show (entry1);
  gtk_grid_attach (GTK_GRID (dialog_isymbol_grid), entry1, 1, 1, 1, 1);

  label174 = gtk_label_new (_("Variables List"));
  gtk_widget_show (label174);
  gtk_grid_attach (GTK_GRID (dialog_isymbol_grid), label174, 0, 2, 1, 1);
  gtk_label_set_justify (GTK_LABEL (label174), GTK_JUSTIFY_LEFT);

  isymbol_variables = gtk_combo_box_text_new ();
  gtk_widget_show (isymbol_variables);
  gtk_grid_attach (GTK_GRID (dialog_isymbol_grid), isymbol_variables, 1, 2, 1, 1);

  label175 = gtk_label_new (_("Functions List"));
  gtk_widget_show (label175);
  gtk_grid_attach (GTK_GRID (dialog_isymbol_grid), label175, 0, 3, 1, 1);
  gtk_label_set_justify (GTK_LABEL (label175), GTK_JUSTIFY_LEFT);

  isymbol_labels = gtk_combo_box_text_new ();
  gtk_widget_show (isymbol_labels);
  gtk_grid_attach (GTK_GRID (dialog_isymbol_grid), isymbol_labels, 1, 3, 1, 1);

  label176 = gtk_label_new (_("Macros List"));
  gtk_widget_show (label176);
  gtk_grid_attach (GTK_GRID (dialog_isymbol_grid), label176, 0, 4, 1, 1);
  gtk_label_set_justify (GTK_LABEL (label176), GTK_JUSTIFY_LEFT);

  isymbol_macros = gtk_combo_box_text_new ();
  gtk_widget_show (isymbol_macros);
  gtk_grid_attach (GTK_GRID (dialog_isymbol_grid), isymbol_macros, 1, 4, 1, 1);

  /* Store pointers to all widgets, for use by lookup_widget(). */
  GLADE_HOOKUP_OBJECT_NO_REF (dialog_isymbol, dialog_isymbol, "dialog_isymbol");
  GLADE_HOOKUP_OBJECT_NO_REF (dialog_isymbol, dialog_vbox1, "dialog_vbox1");
  GLADE_HOOKUP_OBJECT (dialog_isymbol, label170, "label170");
  GLADE_HOOKUP_OBJECT (dialog_isymbol, label171, "label171");
  GLADE_HOOKUP_OBJECT (dialog_isymbol, entry1, "entry1");
  GLADE_HOOKUP_OBJECT (dialog_isymbol, label174, "label174");
  GLADE_HOOKUP_OBJECT (dialog_isymbol, isymbol_variables, "isymbol_variables");
  GLADE_HOOKUP_OBJECT (dialog_isymbol, label175, "label175");
  GLADE_HOOKUP_OBJECT (dialog_isymbol, isymbol_labels, "isymbol_labels");
  GLADE_HOOKUP_OBJECT (dialog_isymbol, label176, "label176");
  GLADE_HOOKUP_OBJECT (dialog_isymbol, isymbol_macros, "isymbol_macros");

  gtk_widget_grab_focus (entry1);
  return dialog_isymbol;
}

GtkWidget*
create_dialog_ireg (void)
{
  GtkWidget *dialog_ireg;
  GdkPixbuf *dialog_ireg_icon_pixbuf;
  GtkWidget *dialog_vbox2;
  GtkWidget *ireg;

  dialog_ireg = gtk_dialog_new_with_buttons (_("Choose a register"),
											 NULL,
											 GTK_DIALOG_MODAL,
											 GTK_STOCK_CANCEL, GTK_RESPONSE_CANCEL,
											 GTK_STOCK_OK, GTK_RESPONSE_OK,
											 NULL);
  gtk_window_set_position (GTK_WINDOW (dialog_ireg), GTK_WIN_POS_MOUSE);
  gtk_window_set_resizable (GTK_WINDOW (dialog_ireg), FALSE);
  dialog_ireg_icon_pixbuf = create_pixbuf ("gnusim8085.svg");
  if (!dialog_ireg_icon_pixbuf)
    dialog_ireg_icon_pixbuf = create_pixbuf ("gnusim8085.ico");
  if (!dialog_ireg_icon_pixbuf)
    dialog_ireg_icon_pixbuf = create_pixbuf ("gnusim8085.png");

  if (dialog_ireg_icon_pixbuf)
    {
      gtk_window_set_icon (GTK_WINDOW (dialog_ireg), dialog_ireg_icon_pixbuf);
      g_object_unref (dialog_ireg_icon_pixbuf);
    }

  dialog_vbox2 = gtk_dialog_get_content_area (GTK_DIALOG (dialog_ireg));
  gtk_widget_show (dialog_vbox2);

  ireg = gtk_combo_box_text_new ();
  gtk_widget_show (ireg);
  gtk_box_pack_start (GTK_BOX (dialog_vbox2), ireg, FALSE, FALSE, 0);

  /* Store pointers to all widgets, for use by lookup_widget(). */
  GLADE_HOOKUP_OBJECT_NO_REF (dialog_ireg, dialog_ireg, "dialog_ireg");
  GLADE_HOOKUP_OBJECT_NO_REF (dialog_ireg, dialog_vbox2, "dialog_vbox2");
  GLADE_HOOKUP_OBJECT (dialog_ireg, ireg, "ireg");

  return dialog_ireg;
}
