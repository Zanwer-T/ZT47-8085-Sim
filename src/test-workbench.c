/* ZT47-8085-Sim GTK workbench and debugger regression tests, 2026-12-09.
 * SPDX-License-Identifier: GPL-2.0-or-later
 */

#include "config.h"
#include <gtk/gtk.h>
#include <glib/gstdio.h>
#ifdef G_OS_WIN32
#include <windows.h>
#endif

#include "8085.h"
#include "8085-asm.h"
#include "asm-ds-symtable.h"
#include "bridge.h"
#include "callbacks.h"
#include "file-op.h"
#include "gui-app.h"
#include "gui-debugger.h"
#include "gui-editor.h"
#include "gui-keybinds.h"
#include "gui-keypad.h"
#include "gui-list-data.h"
#include "gui-list-io.h"
#include "gui-list-memory.h"
#include "memory-input.h"
#include "gui-list-message.h"
#include "gui-list-stack.h"
#include "interface.h"
#include "support.h"

static void
pump_events (guint max_rounds)
{
  for (guint r = 0; r < max_rounds && gtk_events_pending (); ++r)
    gtk_main_iteration_do (FALSE);
}

static void
pump_layout (void)
{
  const gint64 until = g_get_monotonic_time () + 40000;
  while (g_get_monotonic_time () < until)
    {
      while (gtk_events_pending ())
        gtk_main_iteration_do (FALSE);
      g_usleep (2000);
    }
}

static void
wait_until_not_running (guint timeout_ms)
{
  const gint64 deadline = g_get_monotonic_time () + (gint64) timeout_ms * 1000;
  while (b_get_state () == B_STATE_RUNNING && g_get_monotonic_time () < deadline)
    {
      if (gtk_events_pending ())
        gtk_main_iteration_do (FALSE);
      else
        g_usleep (2000);
    }
}

static GtkWidget *
find_descendant_by_type (GtkWidget *root, GType type)
{
  if (!root)
    return NULL;
  if (G_TYPE_CHECK_INSTANCE_TYPE (root, type))
    return root;
  if (GTK_IS_CONTAINER (root))
    {
      GList *children = gtk_container_get_children (GTK_CONTAINER (root));
      for (GList *it = children; it; it = it->next)
        {
          GtkWidget *found = find_descendant_by_type (GTK_WIDGET (it->data), type);
          if (found)
            {
              g_list_free (children);
              return found;
            }
        }
      g_list_free (children);
    }
  return NULL;
}

static guint
count_descendants_with_class (GtkWidget *root, const gchar *class_name)
{
  guint count = 0;
  if (!root)
    return 0;
  if (gtk_style_context_has_class (gtk_widget_get_style_context (root), class_name))
    ++count;
  if (GTK_IS_CONTAINER (root))
    {
      GList *children = gtk_container_get_children (GTK_CONTAINER (root));
      for (GList *it = children; it; it = it->next)
        count += count_descendants_with_class (GTK_WIDGET (it->data), class_name);
      g_list_free (children);
    }
  return count;
}

static GtkWidget *
find_button_with_label (GtkWidget *root, const gchar *label_text)
{
  if (!root)
    return NULL;
  if (GTK_IS_BUTTON (root) &&
      g_strcmp0 (gtk_button_get_label (GTK_BUTTON (root)), label_text) == 0)
    return root;
  if (GTK_IS_CONTAINER (root))
    {
      GList *children = gtk_container_get_children (GTK_CONTAINER (root));
      for (GList *it = children; it; it = it->next)
        {
          GtkWidget *found = find_button_with_label (GTK_WIDGET (it->data), label_text);
          if (found)
            {
              g_list_free (children);
              return found;
            }
        }
      g_list_free (children);
    }
  return NULL;
}

static GtkWidget *
find_label_with_prefix (GtkWidget *root, const gchar *prefix)
{
  if (!root)
    return NULL;
  if (GTK_IS_LABEL (root))
    {
      const gchar *text = gtk_label_get_text (GTK_LABEL (root));
      if (text && g_str_has_prefix (text, prefix))
        return root;
    }
  if (GTK_IS_CONTAINER (root))
    {
      GList *children = gtk_container_get_children (GTK_CONTAINER (root));
      for (GList *it = children; it; it = it->next)
        {
          GtkWidget *found = find_label_with_prefix (GTK_WIDGET (it->data), prefix);
          if (found)
            {
              g_list_free (children);
              return found;
            }
        }
      g_list_free (children);
    }
  return NULL;
}

typedef struct
{
  gint response;
  gchar *set_save_filename;
  gboolean triggered;
  gchar *seen_title;
} ModalAutoReply;

static gboolean
respond_to_active_modal (gpointer data)
{
  ModalAutoReply *reply = data;
  GList *toplevels = gtk_window_list_toplevels ();

  for (GList *it = toplevels; it; it = it->next)
    {
      GtkWidget *win = GTK_WIDGET (it->data);
      if (win != app->window_main && GTK_IS_DIALOG (win) && gtk_widget_get_visible (win))
        {
          reply->triggered = TRUE;
          g_free (reply->seen_title);
          reply->seen_title = g_strdup (gtk_window_get_title (GTK_WINDOW (win)));
          if (reply->set_save_filename && GTK_IS_FILE_CHOOSER (win))
            {
              gchar *dir = g_path_get_dirname (reply->set_save_filename);
              gchar *base = g_path_get_basename (reply->set_save_filename);
              gtk_file_chooser_set_current_folder (GTK_FILE_CHOOSER (win), dir);
              gtk_file_chooser_set_current_name (GTK_FILE_CHOOSER (win), base);
              /* Pump pending async folder load before accepting the save dialog. */
              pump_events (60);
              g_free (base);
              g_free (dir);
            }
          gtk_dialog_response (GTK_DIALOG (win), reply->response);
          g_list_free (toplevels);
          return G_SOURCE_REMOVE;
        }
    }

  g_list_free (toplevels);
  return G_SOURCE_CONTINUE;
}

static void
check_layout_and_portable_docs (void)
{
  g_assert_cmpstr (gtk_window_get_title (GTK_WINDOW (app->window_main)), ==, "ZT47-8085-Sim");

  GtkWidget *outer_split = lookup_widget (app->window_main, "outer_split");
  GtkWidget *workspace_pane = lookup_widget (app->window_main, "workspace_pane");
  GtkWidget *center_split = lookup_widget (app->window_main, "center_split");
  GtkNotebook *notebook = GTK_NOTEBOOK (lookup_widget (app->window_main, "notebook5"));
  GtkWidget *memory_page = lookup_widget (app->window_main, "vbox19");
  GtkWidget *vbox_data = lookup_widget (app->window_main, "vbox_data");

  g_assert_true (GTK_IS_PANED (outer_split));
  g_assert_true (GTK_IS_PANED (workspace_pane));
  g_assert_true (GTK_IS_PANED (center_split));

  /* Memory view must be open on the right on launch. */
  g_assert_cmpint (gtk_notebook_get_current_page (notebook), ==,
                   gtk_notebook_page_num (notebook, memory_page));

  /* Startup SP must match CPU reset state (FFFFh), grouped with PC (0000h). */
  g_assert_nonnull (find_label_with_prefix (vbox_data, "0000h"));
  g_assert_nonnull (find_label_with_prefix (vbox_data, "FFFFh"));

  /* Every register (11: PC, SP, A..L, INT, PSW), 3 register pairs (BC, DE, HL), and 6 flags must be boxed. */
  g_assert_cmpuint (count_descendants_with_class (vbox_data, "zt47-cpu-group"), ==, 2);
  g_assert_cmpuint (count_descendants_with_class (vbox_data, "zt47-pair-card"), ==, 3);
  g_assert_cmpuint (count_descendants_with_class (vbox_data, "zt47-reg-box"), ==, 11);
  g_assert_cmpuint (count_descendants_with_class (vbox_data, "zt47-flag-box"), ==, 6);

  /* Toolbar must expose the dedicated Debug button wired to start_debug. */
  GtkWidget *toolbar1 = lookup_widget (app->window_main, "toolbar1");
  g_assert_nonnull (find_button_with_label (toolbar1, "Debug"));
  g_assert_nonnull (lookup_action_widget (app->window_main, "start_debug"));

  /* Verify resizing at 1280x720 and near-full-HD work area. */
  gtk_window_unmaximize (GTK_WINDOW (app->window_main));
  pump_layout ();
  gtk_window_resize (GTK_WINDOW (app->window_main), 1280, 720);
  pump_layout ();

  gtk_paned_set_position (GTK_PANED (outer_split), 205);
  pump_layout ();
  gtk_paned_set_position (GTK_PANED (workspace_pane), 560);
  gtk_paned_set_position (GTK_PANED (center_split), 420);
  pump_layout ();
  g_assert_cmpint (gtk_paned_get_position (GTK_PANED (outer_split)), ==, 205);
  g_assert_cmpint (gtk_paned_get_position (GTK_PANED (workspace_pane)), ==, 560);

  /* Verify bundled attributions and tutorial load cleanly. */
  gchar **authors = read_authors ();
  g_assert_nonnull (authors);
  g_assert_nonnull (authors[0]);
  g_strfreev (authors);

  GString *tutorial = read_tutorial ();
  g_assert_nonnull (tutorial);
  g_assert_cmpuint (tutorial->len, >, 100);
  g_string_free (tutorial, TRUE);
}

static void
send_key_to_widget (GtkWidget *widget, guint keyval, GdkModifierType state)
{
  GdkEvent *event = gdk_event_new (GDK_KEY_PRESS);
  GdkWindow *gdk_win = gtk_widget_get_window (widget);
  GdkSeat *seat = gdk_display_get_default_seat (gdk_display_get_default ());
  GdkDevice *keyboard = seat ? gdk_seat_get_keyboard (seat) : NULL;

  event->key.window = gdk_win ? g_object_ref (gdk_win) : NULL;
  event->key.send_event = TRUE;
  event->key.time = GDK_CURRENT_TIME;
  event->key.state = state;
  event->key.keyval = keyval;
  if (keyboard)
    gdk_event_set_device (event, keyboard);

  gboolean handled = FALSE;
  g_signal_emit_by_name (widget, "key-press-event", event, &handled);
  gdk_event_free (event);
  pump_events (40);
}

static void
check_memory_grid_layouts_and_keyboard (void)
{
  GtkWidget *workspace_pane = lookup_widget (app->window_main, "workspace_pane");
  GtkWidget *memory_page = lookup_widget (app->window_main, "vbox19");
  GtkWidget *scroller = lookup_widget (app->window_main, "main_memory_scroll");
  GtkEntry *addr_entry = GTK_ENTRY (lookup_widget (app->window_main, "mem_list_start"));
  GtkButton *go_btn = GTK_BUTTON (lookup_widget (app->window_main, "mem_go"));
  GtkTreeView *mem_view = GTK_TREE_VIEW (find_descendant_by_type (scroller, GTK_TYPE_TREE_VIEW));
  g_assert_nonnull (mem_view);

  /* Memory table must match the 4-column I/O layout: Address (Hex), Address, Data (Hex), Data. */
  g_assert_cmpuint (gtk_tree_view_get_n_columns (mem_view), ==, 4);
  g_assert_cmpstr (gtk_tree_view_column_get_title (gtk_tree_view_get_column (mem_view, 0)),
                   ==, "Address (Hex)");
  g_assert_cmpstr (gtk_tree_view_column_get_title (gtk_tree_view_get_column (mem_view, 1)),
                   ==, "Address");
  g_assert_cmpstr (gtk_tree_view_column_get_title (gtk_tree_view_get_column (mem_view, 2)),
                   ==, "Data (Hex)");
  g_assert_cmpstr (gtk_tree_view_column_get_title (gtk_tree_view_get_column (mem_view, 3)),
                   ==, "Data");

  eef_reset_all ();
  sys.mem[0x0000] = 0x41; /* 'A' */
  sys.mem[0xFFFF] = 0x5A; /* 'Z' */
  gui_list_memory_update ();

  /* Full 0000h–FFFFh address space (65536 rows) at 1280x720 and 1440x800. */
  gtk_window_resize (GTK_WINDOW (app->window_main), 1280, 720);
  gtk_paned_set_position (GTK_PANED (workspace_pane), 700);
  pump_layout ();
  g_assert_cmpint (gtk_tree_model_iter_n_children (gtk_tree_view_get_model (mem_view), NULL),
                   ==, 65536);

  /* Invalid Go to Address sets secondary error icon, cleared on edit. */
  gtk_entry_set_text (addr_entry, "10000h");
  gtk_button_clicked (go_btn);
  pump_events (40);
  g_assert_nonnull (gtk_entry_get_icon_name (addr_entry, GTK_ENTRY_ICON_SECONDARY));
  gtk_entry_set_text (addr_entry, "FFFEh");
  pump_events (20);
  g_assert_null (gtk_entry_get_icon_name (addr_entry, GTK_ENTRY_ICON_SECONDARY));

  /* Valid Go to Address + boundary keyboard navigation to FFFFh. */
  gtk_button_clicked (go_btn);
  pump_events (40);
  g_assert_nonnull (find_label_with_prefix (memory_page, "Selected FFFEh"));
  send_key_to_widget (GTK_WIDGET (mem_view), GDK_KEY_Down, 0);
  g_assert_nonnull (find_label_with_prefix (memory_page, "Selected FFFFh   5Ah"));
  /* Clamping past FFFFh stays at FFFFh. */
  send_key_to_widget (GTK_WIDGET (mem_view), GDK_KEY_Down, 0);
  g_assert_nonnull (find_label_with_prefix (memory_page, "Selected FFFFh   5Ah"));

  /* Resizing preserves FFFFh selection; End/Home navigate between 0000h and FFFFh. */
  gtk_window_resize (GTK_WINDOW (app->window_main), 1440, 800);
  pump_layout ();
  gtk_paned_set_position (GTK_PANED (workspace_pane), 800);
  pump_layout ();
  g_assert_nonnull (find_label_with_prefix (memory_page, "Selected FFFFh   5Ah"));

  send_key_to_widget (GTK_WIDGET (mem_view), GDK_KEY_Home, 0);
  g_assert_nonnull (find_label_with_prefix (memory_page, "Selected 0000h   41h"));
  send_key_to_widget (GTK_WIDGET (mem_view), GDK_KEY_End, 0);
  g_assert_nonnull (find_label_with_prefix (memory_page, "Selected FFFFh   5Ah"));
  send_key_to_widget (GTK_WIDGET (mem_view), GDK_KEY_Home, 0);
  g_assert_nonnull (find_label_with_prefix (memory_page, "Selected 0000h   41h"));

  /* Direct Data (Hex) edit (column 2) updates memory like I/O, including writing 00. */
  GtkTreeViewColumn *data_hex_col = gtk_tree_view_get_column (mem_view, 2);
  GList *hex_cells = gtk_cell_layout_get_cells (GTK_CELL_LAYOUT (data_hex_col));
  g_assert_nonnull (hex_cells);
  g_signal_emit_by_name (hex_cells->data, "edited", "0", "3B");
  pump_events (40);
  g_assert_cmpuint (sys.mem[0x0000], ==, 0x3B);
  g_assert_nonnull (find_label_with_prefix (memory_page, "Selected 0000h   3Bh"));
  g_signal_emit_by_name (hex_cells->data, "edited", "0", "00");
  g_list_free (hex_cells);
  pump_events (40);
  g_assert_cmpuint (sys.mem[0x0000], ==, 0x00);

  /* Direct Data decimal edit (column 3) updates memory in decimal like I/O. */
  GtkTreeViewColumn *data_dec_col = gtk_tree_view_get_column (mem_view, 3);
  GList *dec_cells = gtk_cell_layout_get_cells (GTK_CELL_LAYOUT (data_dec_col));
  g_assert_nonnull (dec_cells);
  g_signal_emit_by_name (dec_cells->data, "edited", "0", "200");
  pump_events (40);
  g_assert_cmpuint (sys.mem[0x0000], ==, 0xC8);
  g_assert_nonnull (find_label_with_prefix (memory_page, "Selected 0000h   C8h (200)"));
  g_signal_emit_by_name (dec_cells->data, "edited", "65535", "42");
  g_list_free (dec_cells);
  pump_events (40);
  g_assert_cmpuint (sys.mem[0xFFFF], ==, 0x2A);

  /* Tab key advances focus out of the Memory TreeView instead of trapping. */
  gtk_widget_grab_focus (GTK_WIDGET (mem_view));
  pump_events (20);
  send_key_to_widget (GTK_WIDGET (mem_view), GDK_KEY_Tab, 0);
  g_assert_false (gtk_widget_has_focus (GTK_WIDGET (mem_view)));
}

static void
check_watchpoint_ffff_trace_and_disassembly (void)
{
  GtkNotebook *notebook = GTK_NOTEBOOK (lookup_widget (app->window_main, "notebook5"));
  GtkWidget *memory_page = lookup_widget (app->window_main, "vbox19");
  GtkWidget *trace_page = g_object_get_data (G_OBJECT (notebook), "Trace");
  GtkWidget *disasm_page = g_object_get_data (G_OBJECT (notebook), "Disassembly");
  GtkWidget *vbox_data = lookup_widget (app->window_main, "vbox_data");
  GtkWidget *diag_box = lookup_widget (app->window_main, "zt47_diagnostics");
  GtkTreeView *trace_tv = GTK_TREE_VIEW (find_descendant_by_type (trace_page, GTK_TYPE_TREE_VIEW));
  GtkTreeView *disasm_tv = GTK_TREE_VIEW (find_descendant_by_type (disasm_page, GTK_TYPE_TREE_VIEW));
  GtkTreeView *diag_tv = GTK_TREE_VIEW (find_descendant_by_type (diag_box, GTK_TYPE_TREE_VIEW));

  eef_reset_all ();
  gtk_entry_set_text (GTK_ENTRY (lookup_widget (app->window_main, "main_entry_sa")), "4200h");
  b_set_memory_watchpoint (0xFFFF, B_WATCHPOINT_ENABLED);

  gui_editor_set_text (app->editor, "mvi a, 2Ah\nsta 0FFFFh\nhlt");
  gtk_text_buffer_set_modified (GTK_TEXT_BUFFER (app->editor->buffer), FALSE);

  /* Assembly loading and direct memory edits must never trigger watchpoints. */
  on_assemble1_activate (NULL, NULL);
  pump_events (50);
  g_assert_cmpint (b_get_state (), ==, B_STATE_IDLE);
  eef_mem_put (0xFFFF, 0x00);
  gui_list_memory_update_single (0xFFFF);
  g_assert_cmpint (b_get_state (), ==, B_STATE_IDLE);

  /* Execute: watchpoint at FFFFh must stop after STA 0FFFFh and before HLT. */
  on_execute1_activate (NULL, NULL);
  wait_until_not_running (3000);
  pump_events (80);

  g_assert_cmpint (b_get_state (), ==, B_STATE_DEBUG);
  g_assert_cmpuint (eef_pc_get (), ==, 0x4205);
  g_assert_cmpuint (sys.reg.a, ==, 0x2A);
  g_assert_cmpuint (sys.mem[0xFFFF], ==, 0x2A);
  g_assert_true (gui_debugger_memory_written (0xFFFF));

  /* Diagnostics must report writing instruction address (4202h) and old -> new bytes (00h -> 2Ah). */
  GtkTreeModel *diag_model = gtk_tree_view_get_model (diag_tv);
  GtkTreeIter iter;
  gboolean saw_watch_msg = FALSE;
  for (gboolean ok = gtk_tree_model_get_iter_first (diag_model, &iter); ok;
       ok = gtk_tree_model_iter_next (diag_model, &iter))
    {
      gchar *msg = NULL;
      gtk_tree_model_get (diag_model, &iter, 3, &msg, -1);
      if (msg && strstr (msg, "FFFFh") && strstr (msg, "4202h") &&
          strstr (msg, "00h") && strstr (msg, "2Ah"))
        saw_watch_msg = TRUE;
      g_free (msg);
    }
  g_assert_true (saw_watch_msg);

  /* Trace entry for STA FFFFh must be auto-selected and jump to exact byte FFFFh in Memory. */
  gtk_notebook_set_current_page (notebook, gtk_notebook_page_num (notebook, trace_page));
  pump_events (40);
  GtkTreeModel *trace_model = gtk_tree_view_get_model (trace_tv);
  g_assert_true (gtk_tree_selection_get_selected (gtk_tree_view_get_selection (trace_tv), NULL, &iter));
  GtkTreePath *trace_path = gtk_tree_model_get_path (trace_model, &iter);
  gtk_tree_view_row_activated (trace_tv, trace_path, gtk_tree_view_get_column (trace_tv, 0));
  gtk_tree_path_free (trace_path);
  pump_events (60);

  g_assert_cmpint (gtk_notebook_get_current_page (notebook), ==,
                   gtk_notebook_page_num (notebook, memory_page));
  g_assert_cmpstr (gtk_entry_get_text (GTK_ENTRY (lookup_widget (app->window_main, "mem_list_start"))),
                   ==, "FFFFh");
  g_assert_nonnull (find_label_with_prefix (memory_page, "Selected FFFFh   2Ah"));

  /* Live disassembly and upper-left Next readout must update when an opcode is edited while paused. */
  g_assert_nonnull (find_label_with_prefix (vbox_data, "Next  HLT"));
  eef_mem_put (0x4205, 0x00); /* Edit HLT (76h) -> NOP (00h) while paused */
  gui_list_memory_update_single (0x4205);
  pump_events (40);
  g_assert_nonnull (find_label_with_prefix (vbox_data, "Next  NOP"));

  GtkTreeModel *disasm_model = gtk_tree_view_get_model (disasm_tv);
  gboolean saw_pc_nop = FALSE;
  for (gboolean ok = gtk_tree_model_get_iter_first (disasm_model, &iter); ok;
       ok = gtk_tree_model_iter_next (disasm_model, &iter))
    {
      gchar *marker = NULL, *mnemonic = NULL;
      gtk_tree_model_get (disasm_model, &iter, 0, &marker, 3, &mnemonic, -1);
      if (g_strcmp0 (marker, "PC") == 0 && g_strcmp0 (mnemonic, "NOP") == 0)
        saw_pc_nop = TRUE;
      g_free (marker);
      g_free (mnemonic);
    }
  g_assert_true (saw_pc_nop);

  /* Restore HLT (76h) and verify Continue halts cleanly. */
  eef_mem_put (0x4205, 0x76);
  gui_list_memory_update_single (0x4205);
  pump_events (40);
  g_assert_nonnull (find_label_with_prefix (vbox_data, "Next  HLT"));

  on_continue_execution_activate (NULL, NULL);
  wait_until_not_running (3000);
  pump_events (60);
  g_assert_cmpint (b_get_state (), ==, B_STATE_IDLE);

  /* Same-value CPU write (2Ah -> 2Ah at FFFFh) MUST still trigger watchpoint. */
  on_assemble1_activate (NULL, NULL);
  sys.mem[0xFFFF] = 0x2A;
  on_execute1_activate (NULL, NULL);
  wait_until_not_running (3000);
  pump_events (50);
  g_assert_cmpint (b_get_state (), ==, B_STATE_DEBUG);
  g_assert_cmpuint (eef_pc_get (), ==, 0x4205);
  b_debug_stop ();

  /* Disabled watchpoint must NOT trigger. */
  b_set_memory_watchpoint (0xFFFF, B_WATCHPOINT_DISABLED);
  on_assemble1_activate (NULL, NULL);
  on_execute1_activate (NULL, NULL);
  wait_until_not_running (3000);
  pump_events (50);
  g_assert_cmpint (b_get_state (), ==, B_STATE_IDLE);
  b_set_memory_watchpoint (0xFFFF, B_WATCHPOINT_NONE);

  /* Lower boundary 0000h watchpoint must trigger. */
  b_set_memory_watchpoint (0x0000, B_WATCHPOINT_ENABLED);
  gui_editor_set_text (app->editor, "mvi a, 77h\nsta 0000h\nhlt");
  gtk_text_buffer_set_modified (GTK_TEXT_BUFFER (app->editor->buffer), FALSE);
  on_assemble1_activate (NULL, NULL);
  on_execute1_activate (NULL, NULL);
  wait_until_not_running (3000);
  pump_events (50);
  g_assert_cmpint (b_get_state (), ==, B_STATE_DEBUG);
  g_assert_cmpuint (eef_pc_get (), ==, 0x4205);
  g_assert_cmpuint (sys.mem[0x0000], ==, 0x77);
  b_debug_stop ();
  b_set_memory_watchpoint (0x0000, B_WATCHPOINT_NONE);
}

static void
check_execution_controls_and_bounded_trace (void)
{
  GtkNotebook *notebook = GTK_NOTEBOOK (lookup_widget (app->window_main, "notebook5"));
  GtkWidget *trace_page = g_object_get_data (G_OBJECT (notebook), "Trace");
  GtkTreeView *trace_tv = GTK_TREE_VIEW (find_descendant_by_type (trace_page, GTK_TYPE_TREE_VIEW));

  eef_reset_all ();
  gtk_entry_set_text (GTK_ENTRY (lookup_widget (app->window_main, "main_entry_sa")), "4200h");
  gui_editor_set_text (app->editor,
    "; line 1 comment\n"
    "mvi a, 11h\n"
    "mvi b, 22h\n"
    "hlt\n"
    "dat: db 99h");
  gtk_text_buffer_set_modified (GTK_TEXT_BUFFER (app->editor->buffer), FALSE);

  /* Dedicated Debug button assembles from idle and pauses BEFORE executing the entry instruction. */
  GtkWidget *toolbar1 = lookup_widget (app->window_main, "toolbar1");
  GtkWidget *debug_btn = find_button_with_label (toolbar1, "Debug");
  GtkAction *start_debug_act = lookup_action_widget (app->window_main, "start_debug");
  g_assert_nonnull (debug_btn);
  g_assert_true (gtk_action_get_sensitive (start_debug_act));
  gtk_button_clicked (GTK_BUTTON (debug_btn));
  pump_events (50);
  g_assert_cmpint (b_get_state (), ==, B_STATE_DEBUG);
  g_assert_cmpuint (eef_pc_get (), ==, 0x4200);
  g_assert_cmpuint (sys.reg.a, ==, 0x00);
  g_assert_cmpuint (sys.reg.b, ==, 0x00);
  g_assert_false (gtk_action_get_sensitive (start_debug_act));
  g_assert_true (gtk_action_get_sensitive (lookup_action_widget (app->window_main, "continue")));
  on_step_in1_activate (NULL, NULL);
  wait_until_not_running (3000);
  pump_events (50);
  g_assert_cmpuint (sys.reg.a, ==, 0x11);
  g_assert_cmpuint (eef_pc_get (), ==, 0x4202);
  b_debug_stop ();
  g_assert_cmpint (b_get_state (), ==, B_STATE_IDLE);
  g_assert_true (gtk_action_get_sensitive (start_debug_act));
  eef_reset_all ();

  /* Run to Cursor from idle to line 3 ("mvi b, 22h") stops BEFORE executing line 3. */
  gui_editor_goto_line (app->editor, 3);
  on_run_to_cursor_activate (NULL, NULL);
  wait_until_not_running (3000);
  pump_events (60);
  g_assert_cmpint (b_get_state (), ==, B_STATE_DEBUG);
  g_assert_cmpuint (sys.reg.a, ==, 0x11);
  g_assert_cmpuint (sys.reg.b, ==, 0x00);
  g_assert_cmpuint (eef_pc_get (), ==, 0x4202);

  /* Run to Cursor while paused on comment line (1) and data line (5) preserves machine state. */
  EefSystem paused_snapshot = sys;
  gui_editor_goto_line (app->editor, 1);
  on_run_to_cursor_activate (NULL, NULL);
  pump_events (40);
  g_assert_cmpint (b_get_state (), ==, B_STATE_DEBUG);
  g_assert_cmpint (memcmp (&paused_snapshot, &sys, sizeof sys), ==, 0);

  gui_editor_goto_line (app->editor, 5);
  on_run_to_cursor_activate (NULL, NULL);
  pump_events (40);
  g_assert_cmpint (b_get_state (), ==, B_STATE_DEBUG);
  g_assert_cmpint (memcmp (&paused_snapshot, &sys, sizeof sys), ==, 0);

  /* Step executes "mvi b, 22h" and pauses at HLT (4204h). */
  on_step_in1_activate (NULL, NULL);
  wait_until_not_running (3000);
  pump_events (50);
  g_assert_cmpint (b_get_state (), ==, B_STATE_DEBUG);
  g_assert_cmpuint (sys.reg.b, ==, 0x22);
  g_assert_cmpuint (eef_pc_get (), ==, 0x4204);
  b_debug_stop ();
  g_assert_cmpint (b_get_state (), ==, B_STATE_IDLE);

  /* Bounded trace + Pause, Continue, and Stop during an infinite loop. */
  gui_editor_set_text (app->editor, "loop: inr a\njmp loop");
  gtk_text_buffer_set_modified (GTK_TEXT_BUFFER (app->editor->buffer), FALSE);
  on_execute1_activate (NULL, NULL);
  const gint64 run_until = g_get_monotonic_time () + 120000;
  while (g_get_monotonic_time () < run_until)
    {
      if (gtk_events_pending ())
        gtk_main_iteration_do (FALSE);
      else
        g_usleep (2000);
    }
  g_assert_cmpint (b_get_state (), ==, B_STATE_RUNNING);

  on_pause_execution_activate (NULL, NULL);
  pump_events (50);
  g_assert_cmpint (b_get_state (), ==, B_STATE_DEBUG);
  g_assert_cmpint (gtk_tree_model_iter_n_children (gtk_tree_view_get_model (trace_tv), NULL), ==, 160);

  on_continue_execution_activate (NULL, NULL);
  g_assert_cmpint (b_get_state (), ==, B_STATE_RUNNING);
  pump_events (30);

  on_stop_execution1_activate (NULL, NULL);
  pump_events (50);
  g_assert_cmpint (b_get_state (), ==, B_STATE_IDLE);
  g_assert_true (gtk_text_view_get_editable (GTK_TEXT_VIEW (app->editor->widget)));
}

static void
check_safe_save_diagnostics_examples_and_themes (void)
{
  GtkWidget *diag_box = lookup_widget (app->window_main, "zt47_diagnostics");
  GtkTreeView *diag_tv = GTK_TREE_VIEW (find_descendant_by_type (diag_box, GTK_TYPE_TREE_VIEW));

  /* Clickable assembly diagnostic moves cursor to exact error line. */
  gui_editor_set_text (app->editor, "nop\nmvi a,\nhlt");
  gui_editor_goto_line (app->editor, 1);
  g_assert_cmpuint (eef_asm_validate_editor ("nop\nmvi a,\nhlt"), ==, 1);
  pump_events (40);
  GtkTreePath *err_path = gtk_tree_path_new_first ();
  gtk_tree_view_row_activated (diag_tv, err_path, gtk_tree_view_get_column (diag_tv, 0));
  gtk_tree_path_free (err_path);
  pump_events (30);
  g_assert_cmpint (gui_editor_get_line (app->editor), ==, 1); /* zero-based line 1 == line 2 */

  /* Safe save, locked destination on Windows, and saving while paused. */
  gchar *tmp_dir = g_dir_make_tmp ("zt47-test-XXXXXX", NULL);
  g_assert_nonnull (tmp_dir);
  gchar *save_path = g_build_filename (tmp_dir, "prog.asm", NULL);
  g_assert_true (g_file_set_contents (save_path, "; seed\n", -1, NULL));
  ori_open (save_path, TRUE);

  gui_editor_set_text (app->editor, "mvi a, 55h\nhlt");
  g_assert_true (file_op_editor_save ());
  g_assert_false (gtk_text_buffer_get_modified (GTK_TEXT_BUFFER (app->editor->buffer)));

  gchar *disk_text = NULL;
  g_assert_true (g_file_get_contents (save_path, &disk_text, NULL, NULL));
  g_assert_cmpstr (disk_text, ==, "mvi a, 55h\nhlt");
  g_free (disk_text);
  guint timer = 0;

#ifdef G_OS_WIN32
  /* Lock save_path against replacement and verify safe save preserves original file. */
  gunichar2 *wide_save = g_utf8_to_utf16 (save_path, -1, NULL, NULL, NULL);
  HANDLE lock_handle = CreateFileW ((LPCWSTR) wide_save, GENERIC_READ, FILE_SHARE_READ,
                                    NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
  g_assert_true (lock_handle != INVALID_HANDLE_VALUE);
  gui_editor_set_text (app->editor, "mvi a, 99h\nhlt");
  ModalAutoReply dismiss_err = { GTK_RESPONSE_OK, NULL, FALSE, NULL };
  timer = g_timeout_add (15, respond_to_active_modal, &dismiss_err);
  g_assert_false (file_op_editor_save ());
  if (!dismiss_err.triggered)
    g_source_remove (timer);
  g_free (dismiss_err.seen_title);
  g_assert_true (gtk_text_buffer_get_modified (GTK_TEXT_BUFFER (app->editor->buffer)));
  CloseHandle (lock_handle);
  g_free (wide_save);

  g_assert_true (g_file_get_contents (save_path, &disk_text, NULL, NULL));
  g_assert_cmpstr (disk_text, ==, "mvi a, 55h\nhlt");
  g_free (disk_text);
#endif

  /* Saving while paused must succeed and preserve paused CPU state. */
  gui_editor_set_text (app->editor, "mvi a, 33h\nnop\nhlt");
  on_step_in1_activate (NULL, NULL); /* enters paused state at entry */
  pump_events (40);
  g_assert_cmpint (b_get_state (), ==, B_STATE_DEBUG);
  const eef_addr_t paused_pc = eef_pc_get ();
  g_assert_true (file_op_editor_save ());
  g_assert_cmpint (b_get_state (), ==, B_STATE_DEBUG);
  g_assert_cmpuint (eef_pc_get (), ==, paused_pc);
  b_debug_stop ();

  /* Opening bundled example opens an editable copy whose first Save prompts for a destination. */
  ModalAutoReply accept_example = { GTK_RESPONSE_ACCEPT, NULL, FALSE, NULL };
  timer = g_timeout_add (15, respond_to_active_modal, &accept_example);
  file_op_show_examples (NULL, NULL);
  if (!accept_example.triggered)
    g_source_remove (timer);
  g_assert_true (accept_example.triggered);
  g_free (accept_example.seen_title);
  g_assert_false (gtk_text_buffer_get_modified (GTK_TEXT_BUFFER (app->editor->buffer)));
  g_assert_true (gtk_text_view_get_editable (GTK_TEXT_VIEW (app->editor->widget)));

  /* First Save on example copy must open Save File chooser; canceling leaves it unsaved. */
  gtk_text_buffer_set_modified (GTK_TEXT_BUFFER (app->editor->buffer), TRUE);
  ModalAutoReply cancel_save = { GTK_RESPONSE_CANCEL, NULL, FALSE, NULL };
  timer = g_timeout_add (15, respond_to_active_modal, &cancel_save);
  g_assert_false (file_op_editor_save ());
  if (!cancel_save.triggered)
    g_source_remove (timer);
  g_assert_true (cancel_save.triggered);
  g_free (cancel_save.seen_title);
  gtk_text_buffer_set_modified (GTK_TEXT_BUFFER (app->editor->buffer), FALSE);

  /* Switch through all 25 themes and confirm preference persistence. */
  const gchar *theme_action_names[] = {
    "ThemeSystem", "ThemeLight", "ThemeDark", "ThemeZT47", "ThemeContrast",
    "ThemeOneDarkPro", "ThemeDracula", "ThemeTokyoNight", "ThemeCatppuccin",
    "ThemeGitHub", "ThemeGruvbox", "ThemeNordic", "ThemeMonokaiPro",
    "ThemeSolarizedDark", "ThemeNightOwl",
    "ThemeMidnight", "ThemeAmber", "ThemeForest", "ThemePlum",
    "ThemeRosewood", "ThemeArctic", "ThemeCoffee",
    "ThemePhosphor", "ThemeSepia", "ThemeSolarized"
  };
  GtkActionGroup *menu_actions = NULL;
  g_object_get (lookup_action_widget (app->window_main, "run"),
                "action-group", &menu_actions, NULL);
  g_assert_nonnull (menu_actions);
  g_assert_nonnull (gtk_action_group_get_action (menu_actions, "ThemeSettings"));

  for (guint i = 0; i < G_N_ELEMENTS (theme_action_names); ++i)
    {
      GtkAction *act = gtk_action_group_get_action (menu_actions, theme_action_names[i]);
      g_assert_nonnull (act);
      gtk_toggle_action_set_active (GTK_TOGGLE_ACTION (act), TRUE);
      pump_events (40);
    }
  g_object_unref (menu_actions);

  gchar *pref_path = g_build_filename (g_get_user_config_dir (), "az47-8085-sim",
                                       "preferences.ini", NULL);
  gchar *pref_contents = NULL;
  g_assert_true (g_file_get_contents (pref_path, &pref_contents, NULL, NULL));
  g_assert_nonnull (strstr (pref_contents, "solarized-light"));
  g_free (pref_contents);
  g_free (pref_path);

  g_unlink (save_path);
  g_rmdir (tmp_dir);
  g_free (save_path);
  g_free (tmp_dir);
}


typedef struct
{
  const gchar *address;
  const gchar *data;
  gint format;
  gboolean can_write;
  gboolean should_write;
  gboolean handled;
} MemoryWriterReply;

static gboolean
fill_memory_writer (gpointer data)
{
  MemoryWriterReply *reply = data;
  GList *windows = gtk_window_list_toplevels ();

  for (GList *it = windows; it; it = it->next)
    {
      GtkWidget *window = it->data;
      if (!GTK_IS_DIALOG (window) || !gtk_widget_get_visible (window) ||
          g_strcmp0 (gtk_window_get_title (GTK_WINDOW (window)), "Write Data to Memory") != 0)
        continue;

      GtkDialog *dialog = GTK_DIALOG (window);
      GtkWidget *content = gtk_dialog_get_content_area (dialog);
      GtkEntry *address = GTK_ENTRY (find_descendant_by_type (content, GTK_TYPE_ENTRY));
      GtkComboBox *format = GTK_COMBO_BOX (find_descendant_by_type (content, GTK_TYPE_COMBO_BOX));
      GtkTextView *text = GTK_TEXT_VIEW (find_descendant_by_type (content, GTK_TYPE_TEXT_VIEW));
      g_assert_nonnull (address);
      g_assert_nonnull (format);
      g_assert_nonnull (text);
      g_assert_cmpstr (gtk_entry_get_text (address), ==, "FFFFh");
      gtk_entry_set_text (address, reply->address);
      gtk_combo_box_set_active (format, reply->format);
      gtk_text_buffer_set_text (gtk_text_view_get_buffer (text), reply->data, -1);
      g_assert_cmpint (gtk_widget_get_sensitive (
        gtk_dialog_get_widget_for_response (dialog, GTK_RESPONSE_ACCEPT)), ==, reply->can_write);
      reply->handled = TRUE;
      gtk_dialog_response (dialog, reply->should_write ? GTK_RESPONSE_ACCEPT : GTK_RESPONSE_CANCEL);
      break;
    }
  g_list_free (windows);
  return reply->handled ? G_SOURCE_REMOVE : G_SOURCE_CONTINUE;
}

static void
write_memory_through_dialog (const gchar *address, const gchar *data, gint format,
                            gboolean can_write, gboolean should_write)
{
  MemoryWriterReply reply = { address, data, format, can_write, should_write, FALSE };
  gui_list_memory_focus_address (0xFFFF);
  const guint timer = g_timeout_add (25, fill_memory_writer, &reply);
  g_signal_emit_by_name (lookup_widget (app->window_main, "mem_write"), "clicked");
  if (!reply.handled)
    g_source_remove (timer);
  g_assert_true (reply.handled);
}

static void
send_scroll_to_widget (GtkWidget *widget, GdkScrollDirection direction,
                       gdouble delta_y, GdkModifierType state)
{
  GdkEvent *event = gdk_event_new (GDK_SCROLL);
  GdkWindow *gdk_win = gtk_widget_get_window (widget);
  GdkSeat *seat = gdk_display_get_default_seat (gdk_display_get_default ());
  GdkDevice *pointer = seat ? gdk_seat_get_pointer (seat) : NULL;

  event->scroll.window = gdk_win ? g_object_ref (gdk_win) : NULL;
  event->scroll.send_event = TRUE;
  event->scroll.time = GDK_CURRENT_TIME;
  event->scroll.state = state;
  event->scroll.direction = direction;
  event->scroll.delta_x = 0.0;
  event->scroll.delta_y = delta_y;
  if (pointer)
    gdk_event_set_device (event, pointer);

  gboolean handled = FALSE;
  g_signal_emit_by_name (widget, "scroll-event", event, &handled);
  gdk_event_free (event);
  pump_events (40);
}

static void
check_logo_font_zoom_and_keybindings (void)
{
  /* Verify new 1947 Type-1 AK-47 SVG logo loads cleanly at window-icon and About sizes. */
  GdkPixbuf *icon64 = create_pixbuf ("gnusim8085.svg");
  GdkPixbuf *logo144 = create_pixbuf_sized ("gnusim8085.svg", 144, 144);
  g_assert_nonnull (icon64);
  g_assert_nonnull (logo144);
  g_assert_cmpint (gdk_pixbuf_get_width (icon64), ==, 64);
  g_assert_cmpint (gdk_pixbuf_get_height (icon64), ==, 64);
  g_assert_cmpint (gdk_pixbuf_get_width (logo144), ==, 144);
  g_assert_cmpint (gdk_pixbuf_get_height (logo144), ==, 144);
  g_object_unref (icon64);
  g_object_unref (logo144);

  /* Font family, style, and size persist across closing and reopening editors. */
  gui_editor_set_font_and_save (app->editor, "Consolas Bold 15");
  g_assert_cmpstr (gui_editor_get_font (app->editor), ==, "Consolas Bold 15");

  gchar *pref_path = g_build_filename (g_get_user_config_dir (), "az47-8085-sim",
                                       "preferences.ini", NULL);
  gchar *pref_contents = NULL;
  g_assert_true (g_file_get_contents (pref_path, &pref_contents, NULL, NULL));
  g_assert_nonnull (strstr (pref_contents, "Consolas Bold 15"));
  g_free (pref_contents);

  GUIEditor *reopened = gui_editor_new ();
  g_assert_cmpstr (gui_editor_get_font (reopened), ==, "Consolas Bold 15");
  gui_editor_destroy (reopened);

  /* Ctrl++ (both + and = and numpad +), Ctrl+-, and Ctrl+Scroll zoom font size and persist it. */
  send_key_to_widget (app->window_main, GDK_KEY_plus, GDK_CONTROL_MASK | GDK_SHIFT_MASK);
  g_assert_cmpstr (gui_editor_get_font (app->editor), ==, "Consolas Bold 16");
  send_key_to_widget (app->window_main, GDK_KEY_equal, GDK_CONTROL_MASK);
  g_assert_cmpstr (gui_editor_get_font (app->editor), ==, "Consolas Bold 17");
  send_key_to_widget (app->window_main, GDK_KEY_minus, GDK_CONTROL_MASK);
  g_assert_cmpstr (gui_editor_get_font (app->editor), ==, "Consolas Bold 16");

  send_scroll_to_widget (app->editor->widget, GDK_SCROLL_UP, 0.0, GDK_CONTROL_MASK);
  g_assert_cmpstr (gui_editor_get_font (app->editor), ==, "Consolas Bold 17");
  send_scroll_to_widget (app->editor->widget, GDK_SCROLL_DOWN, 0.0, GDK_CONTROL_MASK);
  g_assert_cmpstr (gui_editor_get_font (app->editor), ==, "Consolas Bold 16");
  send_scroll_to_widget (app->editor->widget, GDK_SCROLL_SMOOTH, -1.0, GDK_CONTROL_MASK);
  g_assert_cmpstr (gui_editor_get_font (app->editor), ==, "Consolas Bold 17");
  send_scroll_to_widget (app->editor->widget, GDK_SCROLL_SMOOTH, 1.0, GDK_CONTROL_MASK);
  g_assert_cmpstr (gui_editor_get_font (app->editor), ==, "Consolas Bold 16");

  g_assert_true (g_file_get_contents (pref_path, &pref_contents, NULL, NULL));
  g_assert_nonnull (strstr (pref_contents, "Consolas Bold 16"));
  g_free (pref_contents);

  /* Verify default keybinds: Ctrl+X (Run), Ctrl+D (Debug), Ctrl+R (Reset All). */
  gui_keybinds_reset_defaults ();
  guint key = 0;
  GdkModifierType mods = 0;
  gui_keybinds_get ("Execute", &key, &mods);
  g_assert_cmpuint (key, ==, GDK_KEY_x);
  g_assert_cmpuint (mods, ==, GDK_CONTROL_MASK);

  gui_keybinds_get ("StartDebug", &key, &mods);
  g_assert_cmpuint (key, ==, GDK_KEY_d);
  g_assert_cmpuint (mods, ==, GDK_CONTROL_MASK);

  gui_keybinds_get ("ResetAll", &key, &mods);
  g_assert_cmpuint (key, ==, GDK_KEY_r);
  g_assert_cmpuint (mods, ==, GDK_CONTROL_MASK);

  eef_reset_all ();
  gtk_entry_set_text (GTK_ENTRY (lookup_widget (app->window_main, "main_entry_sa")), "4200h");
  gui_editor_set_text (app->editor, "mvi a, 5Ah\nhlt");
  gtk_text_buffer_set_modified (GTK_TEXT_BUFFER (app->editor->buffer), FALSE);
  gui_editor_grab_focus (app->editor);
  pump_events (20);

  /* Ctrl+D enters Debug mode paused before executing the first instruction. */
  send_key_to_widget (app->window_main, GDK_KEY_d, GDK_CONTROL_MASK);
  g_assert_cmpint (b_get_state (), ==, B_STATE_DEBUG);
  g_assert_cmpuint (eef_pc_get (), ==, 0x4200);
  g_assert_cmpuint (sys.reg.a, ==, 0x00);

  /* Ctrl+R stops debug mode and resets all CPU state cleanly. */
  send_key_to_widget (app->window_main, GDK_KEY_r, GDK_CONTROL_MASK);
  g_assert_cmpint (b_get_state (), ==, B_STATE_IDLE);
  g_assert_cmpuint (eef_pc_get (), ==, 0x0000);
  g_assert_cmpuint (eef_regpair_get ('S'), ==, 0xFFFF);

  /* Ctrl+X assembles and runs the program without cutting editor text. */
  send_key_to_widget (app->window_main, GDK_KEY_x, GDK_CONTROL_MASK);
  wait_until_not_running (3000);
  pump_events (60);
  g_assert_cmpint (b_get_state (), ==, B_STATE_IDLE);
  g_assert_cmpuint (sys.reg.a, ==, 0x5A);
  gchar *still_intact = gui_editor_get_text (app->editor);
  g_assert_cmpstr (still_intact, ==, "mvi a, 5Ah\nhlt");
  g_free (still_intact);

  /* Ctrl+R resets A back to 00h. */
  send_key_to_widget (app->window_main, GDK_KEY_r, GDK_CONTROL_MASK);
  g_assert_cmpuint (sys.reg.a, ==, 0x00);

  /* Keybindings settings dialog opens cleanly and custom bindings persist. */
  ModalAutoReply close_kb = { GTK_RESPONSE_CLOSE, NULL, FALSE, NULL };
  guint timer = g_timeout_add (20, respond_to_active_modal, &close_kb);
  on_keybindings_activate (NULL, NULL);
  if (!close_kb.triggered)
    g_source_remove (timer);
  g_assert_true (close_kb.triggered);
  g_assert_cmpstr (close_kb.seen_title, ==, "Keybindings");
  g_free (close_kb.seen_title);

  g_assert_true (gui_keybinds_set ("Execute", GDK_KEY_e, GDK_CONTROL_MASK));
  g_assert_true (g_file_get_contents (pref_path, &pref_contents, NULL, NULL));
  g_assert_nonnull (strstr (pref_contents, "Execute=<Primary>e"));
  g_free (pref_contents);

  send_key_to_widget (app->window_main, GDK_KEY_e, GDK_CONTROL_MASK);
  wait_until_not_running (3000);
  pump_events (60);
  g_assert_cmpuint (sys.reg.a, ==, 0x5A);

  gui_keybinds_reset_defaults ();
  gui_keybinds_get ("Execute", &key, &mods);
  g_assert_cmpuint (key, ==, GDK_KEY_x);
  g_free (pref_path);
}

static void
check_write_memory_formats_and_bounds (void)
{
  eef_mem_put (0xFFFF, 0xA5);
  write_memory_through_dialog ("FFFF", "2A FF", MEMORY_INPUT_HEX, FALSE, TRUE);
  g_assert_cmpuint (sys.mem[0xFFFF], ==, 0xA5);
  write_memory_through_dialog ("FFFF", "256", MEMORY_INPUT_DECIMAL, FALSE, TRUE);
  g_assert_cmpuint (sys.mem[0xFFFF], ==, 0xA5);

  write_memory_through_dialog ("FFFE", "42, 255", MEMORY_INPUT_DECIMAL, TRUE, TRUE);
  g_assert_cmpuint (sys.mem[0xFFFE], ==, 0x2A);
  g_assert_cmpuint (sys.mem[0xFFFF], ==, 0xFF);
  write_memory_through_dialog ("FFFF", "10", MEMORY_INPUT_HEX, TRUE, FALSE);
  g_assert_cmpuint (sys.mem[0xFFFF], ==, 0xFF);
  write_memory_through_dialog ("FFFF", "10", MEMORY_INPUT_HEX, TRUE, TRUE);
  g_assert_cmpuint (sys.mem[0xFFFF], ==, 0x10);

  write_memory_through_dialog ("0120", "Hi\n\303\251", MEMORY_INPUT_TEXT, TRUE, TRUE);
  const guint8 expected[] = {'H', 'i', '\n', 0xC3, 0xA9};
  g_assert_cmpmem (&sys.mem[0x0120], sizeof expected, expected, sizeof expected);
}


int
main (int argc, char **argv)
{
  gchar *pref_path = g_build_filename (g_get_user_config_dir (), "az47-8085-sim",
                                       "preferences.ini", NULL);
  gchar *saved_prefs = NULL;
  gsize saved_prefs_len = 0;
  const gboolean had_prefs = g_file_get_contents (pref_path, &saved_prefs, &saved_prefs_len, NULL);

  gtk_test_init (&argc, &argv, NULL);
  g_set_application_name ("ZT47-8085-Sim");

  eef_reset_all ();
  gui_app_new ();
  asm_sym_init ();
  gui_list_message_attach_me ();
  gui_list_data_attach_me ();
  gui_list_stack_attach_me ();
  gui_keypad_attach_me ();
  gui_list_memory_attach_me ();
  gui_list_memory_initialize ();
  gui_list_io_attach_me ();
  gui_list_io_initialize ();
  b_init ();
  on_new1_activate (NULL, NULL);
  gui_app_show ();
  pump_events (200);

  g_test_add_func ("/workbench/layout-and-portable-docs", check_layout_and_portable_docs);
  g_test_add_func ("/workbench/memory-grid-layouts-and-keyboard", check_memory_grid_layouts_and_keyboard);
  g_test_add_func ("/workbench/watchpoint-ffff-trace-and-disassembly", check_watchpoint_ffff_trace_and_disassembly);
  g_test_add_func ("/workbench/execution-controls-and-bounded-trace", check_execution_controls_and_bounded_trace);
  g_test_add_func ("/workbench/safe-save-diagnostics-examples-and-themes", check_safe_save_diagnostics_examples_and_themes);

  g_test_add_func ("/workbench/write-memory-formats-and-bounds", check_write_memory_formats_and_bounds);
  g_test_add_func ("/workbench/logo-font-zoom-and-keybindings", check_logo_font_zoom_and_keybindings);

  const int status = g_test_run ();

  if (had_prefs)
    g_file_set_contents (pref_path, saved_prefs, saved_prefs_len, NULL);
  else
    g_unlink (pref_path);

  g_free (saved_prefs);
  g_free (pref_path);
  return status;
}
