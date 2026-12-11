/* SPDX-License-Identifier: GPL-2.0-or-later
 * Customizable keyboard shortcuts and settings dialog for ZT47-8085-Sim.
 */

#include "config.h"
#include <gdk/gdkkeysyms.h>
#include "gui-keybinds.h"
#include "support.h"

typedef struct
{
  const gchar *action_name;
  const gchar *label;
  const gchar *default_accel;
} KeybindSpec;

typedef struct
{
  guint keyval;
  GdkModifierType mods;
} KeybindValue;

typedef struct
{
  GtkWidget *button;
  gchar *action_name;
  gchar *base_tooltip;
} BoundButton;

static const KeybindSpec keybind_specs[] = {
  { "Execute",     N_("Run Program"),          "<Primary>x" },
  { "StartDebug",  N_("Start Debug Mode"),     "<Primary>d" },
  { "ResetAll",    N_("Reset All"),            "<Primary>r" },
  { "Assemble",    N_("Assemble Program"),     "F8" },
  { "StepIn",      N_("Step In"),              "F5" },
  { "StepOver",    N_("Step Over"),            "F6" },
  { "StepOut",     N_("Step Out"),             "F7" },
  { "RunToCursor", N_("Run to Cursor"),        "F4" },
  { "Continue",    N_("Continue Execution"),   "F9" },
  { "StopExec",    N_("Stop Execution"),       "<Shift>F5" },
  { "ToggleBreak", N_("Toggle Breakpoint"),    "<Primary>b" },
  { "Watchpoints", N_("Memory Watchpoints"),   "<Primary><Shift>w" },
  { "ZoomIn",      N_("Increase Font Size"),   "<Primary>plus" },
  { "ZoomOut",     N_("Decrease Font Size"),   "<Primary>minus" },
  { "Font",        N_("Select Font"),          "<Primary>f" },
  { "New",         N_("New File"),             "<Primary>n" },
  { "Open",        N_("Open File"),            "<Primary>o" },
  { "Save",        N_("Save File"),            "<Primary>s" },
  { "SaveAs",      N_("Save File As"),         "<Primary><Shift>s" }
};

static KeybindValue active_binds[G_N_ELEMENTS (keybind_specs)];
static GtkWidget *bound_window;
static GtkActionGroup *bound_actions;
static GSList *bound_buttons;

static gchar *
keybinds_preferences_path (void)
{
  return g_build_filename (g_get_user_config_dir (), "az47-8085-sim",
                           "preferences.ini", NULL);
}

static gint
find_spec_index (const gchar *action_name)
{
  for (guint i = 0; i < G_N_ELEMENTS (keybind_specs); ++i)
    if (g_strcmp0 (keybind_specs[i].action_name, action_name) == 0)
      return (gint) i;
  return -1;
}

static void
normalize_binding (guint *keyval, GdkModifierType *mods)
{
  const GdkModifierType mask = gtk_accelerator_get_default_mod_mask ();
  *mods &= mask;
  if (*keyval != 0)
    *keyval = gdk_keyval_to_lower (*keyval);
}

static void
refresh_button_tooltips (void)
{
  for (GSList *it = bound_buttons; it; it = it->next)
    {
      BoundButton *item = it->data;
      const gint idx = find_spec_index (item->action_name);
      if (idx < 0 || !item->base_tooltip || !*item->base_tooltip)
        continue;

      const KeybindValue *val = &active_binds[idx];
      if (val->keyval != 0)
        {
          gchar *accel_label = gtk_accelerator_get_label (val->keyval, val->mods);
          gchar *tip = g_strdup_printf ("%s (%s)", _(item->base_tooltip), accel_label);
          gtk_widget_set_tooltip_text (item->button, tip);
          g_free (tip);
          g_free (accel_label);
        }
      else
        gtk_widget_set_tooltip_text (item->button, _(item->base_tooltip));
    }
}

static void
apply_binding_to_accel_map (guint index)
{
  gchar *accel_path = g_strdup_printf ("<Actions>/MenuActions/%s",
                                       keybind_specs[index].action_name);
  gtk_accel_map_change_entry (accel_path,
                              active_binds[index].keyval,
                              active_binds[index].mods,
                              TRUE);
  g_free (accel_path);
}

static void
save_all_keybinds (void)
{
  GKeyFile *prefs = g_key_file_new ();
  gchar *path = keybinds_preferences_path ();
  gchar *dir = g_path_get_dirname (path);
  gchar *data = NULL;
  gsize length = 0;
  GError *error = NULL;

  g_key_file_load_from_file (prefs, path, G_KEY_FILE_KEEP_COMMENTS, NULL);
  for (guint i = 0; i < G_N_ELEMENTS (keybind_specs); ++i)
    {
      gchar *accel_name = (active_binds[i].keyval != 0) ?
        gtk_accelerator_name (active_binds[i].keyval, active_binds[i].mods) :
        g_strdup ("");
      g_key_file_set_string (prefs, "Keybindings",
                             keybind_specs[i].action_name, accel_name);
      g_free (accel_name);
    }

  data = g_key_file_to_data (prefs, &length, NULL);
  g_mkdir_with_parents (dir, 0700);
  if (!g_file_set_contents (path, data, length, &error))
    {
      g_warning ("Could not save keybindings: %s", error->message);
      g_error_free (error);
    }

  g_free (data);
  g_free (dir);
  g_free (path);
  g_key_file_free (prefs);
}

static void
load_all_keybinds (void)
{
  GKeyFile *prefs = g_key_file_new ();
  gchar *path = keybinds_preferences_path ();
  const gboolean loaded = g_key_file_load_from_file (prefs, path, G_KEY_FILE_NONE, NULL);

  for (guint i = 0; i < G_N_ELEMENTS (keybind_specs); ++i)
    {
      guint key = 0;
      GdkModifierType mods = 0;
      gchar *saved = NULL;

      if (loaded && g_key_file_has_key (prefs, "Keybindings",
                                        keybind_specs[i].action_name, NULL))
        {
          saved = g_key_file_get_string (prefs, "Keybindings",
                                         keybind_specs[i].action_name, NULL);
          if (saved && *saved)
            gtk_accelerator_parse (saved, &key, &mods);
        }
      else if (keybind_specs[i].default_accel)
        {
          gtk_accelerator_parse (keybind_specs[i].default_accel, &key, &mods);
        }

      normalize_binding (&key, &mods);
      active_binds[i].keyval = key;
      active_binds[i].mods = mods;
      apply_binding_to_accel_map (i);
      g_free (saved);
    }

  g_free (path);
  g_key_file_free (prefs);
  refresh_button_tooltips ();
}

static gboolean
is_plus_key (guint keyval)
{
  return keyval == GDK_KEY_plus || keyval == GDK_KEY_equal || keyval == GDK_KEY_KP_Add;
}

static gboolean
is_minus_key (guint keyval)
{
  return keyval == GDK_KEY_minus || keyval == GDK_KEY_underscore || keyval == GDK_KEY_KP_Subtract;
}

static gboolean
event_matches_binding (const KeybindValue *bind, guint event_keyval, GdkModifierType event_mods)
{
  if (bind->keyval == 0)
    return FALSE;

  const guint lower_event = gdk_keyval_to_lower (event_keyval);
  if (lower_event == bind->keyval && event_mods == bind->mods)
    return TRUE;

  /* Support Ctrl++ across main keyboard (= / Shift+=) and numpad (+). */
  if (bind->mods == GDK_CONTROL_MASK && is_plus_key (bind->keyval))
    {
      if ((event_mods == GDK_CONTROL_MASK ||
           event_mods == (GDK_CONTROL_MASK | GDK_SHIFT_MASK)) &&
          is_plus_key (lower_event))
        return TRUE;
    }

  /* Support Ctrl+- across main keyboard (- / Shift+-) and numpad (-). */
  if (bind->mods == GDK_CONTROL_MASK && is_minus_key (bind->keyval))
    {
      if ((event_mods == GDK_CONTROL_MASK ||
           event_mods == (GDK_CONTROL_MASK | GDK_SHIFT_MASK)) &&
          is_minus_key (lower_event))
        return TRUE;
    }

  return FALSE;
}

static gboolean
on_window_key_press (GtkWidget *window, GdkEventKey *event, gpointer unused)
{
  (void) unused;
  if (!bound_actions)
    return FALSE;

  const GdkModifierType mask = gtk_accelerator_get_default_mod_mask ();
  const GdkModifierType event_mods = event->state & mask;
  const gboolean has_primary_mod =
    (event_mods & (GDK_CONTROL_MASK | GDK_MOD1_MASK | GDK_SUPER_MASK)) != 0;
  GtkWidget *focused = gtk_window_get_focus (GTK_WINDOW (window));
  const gboolean typing_in_field =
    focused && (GTK_IS_EDITABLE (focused) || GTK_IS_TEXT_VIEW (focused));

  for (guint i = 0; i < G_N_ELEMENTS (keybind_specs); ++i)
    {
      if (!event_matches_binding (&active_binds[i], event->keyval, event_mods))
        continue;

      /* Do not intercept plain unmodified typing keys inside text widgets. */
      if (typing_in_field && !has_primary_mod &&
          active_binds[i].keyval < GDK_KEY_F1)
        continue;

      GtkAction *action = gtk_action_group_get_action (bound_actions,
                                                       keybind_specs[i].action_name);
      if (action)
        {
          if (gtk_action_is_sensitive (action))
            gtk_action_activate (action);
          return TRUE;
        }
    }

  return FALSE;
}

static void
on_bound_button_destroy (GtkWidget *widget, gpointer data)
{
  BoundButton *item = data;
  (void) widget;
  bound_buttons = g_slist_remove (bound_buttons, item);
  g_free (item->action_name);
  g_free (item->base_tooltip);
  g_free (item);
}

void
gui_keybinds_register_button (GtkWidget *button, const gchar *action_name,
                              const gchar *base_tooltip)
{
  if (!button || !action_name)
    return;

  BoundButton *item = g_new0 (BoundButton, 1);
  item->button = button;
  item->action_name = g_strdup (action_name);
  item->base_tooltip = g_strdup (base_tooltip ? base_tooltip : "");
  bound_buttons = g_slist_prepend (bound_buttons, item);
  g_signal_connect (button, "destroy", G_CALLBACK (on_bound_button_destroy), item);
}

void
gui_keybinds_init (GtkWidget *window, GtkActionGroup *actions)
{
  bound_window = window;
  bound_actions = actions;
  load_all_keybinds ();
  g_signal_connect (window, "key-press-event", G_CALLBACK (on_window_key_press), NULL);
}

void
gui_keybinds_get (const gchar *action_name, guint *keyval, GdkModifierType *mods)
{
  const gint idx = find_spec_index (action_name);
  if (keyval)
    *keyval = (idx >= 0) ? active_binds[idx].keyval : 0;
  if (mods)
    *mods = (idx >= 0) ? active_binds[idx].mods : 0;
}

gboolean
gui_keybinds_set (const gchar *action_name, guint keyval, GdkModifierType mods)
{
  const gint idx = find_spec_index (action_name);
  if (idx < 0)
    return FALSE;

  normalize_binding (&keyval, &mods);
  if (keyval != 0)
    {
      for (guint i = 0; i < G_N_ELEMENTS (keybind_specs); ++i)
        if ((gint) i != idx &&
            active_binds[i].keyval == keyval &&
            active_binds[i].mods == mods)
          {
            active_binds[i].keyval = 0;
            active_binds[i].mods = 0;
            apply_binding_to_accel_map (i);
          }
    }

  active_binds[idx].keyval = keyval;
  active_binds[idx].mods = mods;
  apply_binding_to_accel_map ((guint) idx);
  refresh_button_tooltips ();
  save_all_keybinds ();
  return TRUE;
}

void
gui_keybinds_reset_defaults (void)
{
  for (guint i = 0; i < G_N_ELEMENTS (keybind_specs); ++i)
    {
      guint key = 0;
      GdkModifierType mods = 0;
      if (keybind_specs[i].default_accel)
        gtk_accelerator_parse (keybind_specs[i].default_accel, &key, &mods);
      normalize_binding (&key, &mods);
      active_binds[i].keyval = key;
      active_binds[i].mods = mods;
      apply_binding_to_accel_map (i);
    }
  refresh_button_tooltips ();
  save_all_keybinds ();
}

enum
{
  KB_COL_INDEX,
  KB_COL_LABEL,
  KB_COL_KEYVAL,
  KB_COL_MODS,
  KB_COL_COUNT
};

typedef struct
{
  GtkListStore *store;
  GtkTreeView *view;
  GtkTreeViewColumn *accel_column;
  GtkCellRenderer *accel_renderer;
  GtkLabel *status;
} KeybindDialogUI;

static void
populate_keybind_store (GtkListStore *store)
{
  GtkTreeIter iter;
  gtk_list_store_clear (store);
  for (guint i = 0; i < G_N_ELEMENTS (keybind_specs); ++i)
    {
      gtk_list_store_insert_with_values (store, &iter, -1,
        KB_COL_INDEX, i,
        KB_COL_LABEL, _(keybind_specs[i].label),
        KB_COL_KEYVAL, active_binds[i].keyval,
        KB_COL_MODS, (guint) active_binds[i].mods,
        -1);
    }
}

static void
refresh_keybind_store_rows (GtkListStore *store)
{
  GtkTreeIter iter;
  gboolean ok = gtk_tree_model_get_iter_first (GTK_TREE_MODEL (store), &iter);
  while (ok)
    {
      guint idx = 0;
      gtk_tree_model_get (GTK_TREE_MODEL (store), &iter, KB_COL_INDEX, &idx, -1);
      if (idx < G_N_ELEMENTS (keybind_specs))
        gtk_list_store_set (store, &iter,
                            KB_COL_KEYVAL, active_binds[idx].keyval,
                            KB_COL_MODS, (guint) active_binds[idx].mods,
                            -1);
      ok = gtk_tree_model_iter_next (GTK_TREE_MODEL (store), &iter);
    }
}

static void
on_accel_edited (GtkCellRendererAccel *accel, gchar *path_string,
                 guint accel_key, GdkModifierType accel_mods,
                 guint hardware_keycode, gpointer user_data)
{
  KeybindDialogUI *ui = user_data;
  GtkTreeIter iter;
  guint idx = 0;

  (void) accel;
  (void) hardware_keycode;
  if (!gtk_tree_model_get_iter_from_string (GTK_TREE_MODEL (ui->store), &iter, path_string))
    return;

  gtk_tree_model_get (GTK_TREE_MODEL (ui->store), &iter, KB_COL_INDEX, &idx, -1);
  if (idx >= G_N_ELEMENTS (keybind_specs))
    return;

  if (accel_key == GDK_KEY_Escape && accel_mods == 0)
    return;

  gui_keybinds_set (keybind_specs[idx].action_name, accel_key, accel_mods);
  refresh_keybind_store_rows (ui->store);

  gchar *shortcut = gtk_accelerator_get_label (active_binds[idx].keyval, active_binds[idx].mods);
  gchar *msg = g_strdup_printf (_("Bound %s to %s."),
                                _(keybind_specs[idx].label), shortcut);
  gtk_label_set_text (ui->status, msg);
  g_free (msg);
  g_free (shortcut);
}

static void
on_accel_cleared (GtkCellRendererAccel *accel, gchar *path_string, gpointer user_data)
{
  KeybindDialogUI *ui = user_data;
  GtkTreeIter iter;
  guint idx = 0;

  (void) accel;
  if (!gtk_tree_model_get_iter_from_string (GTK_TREE_MODEL (ui->store), &iter, path_string))
    return;

  gtk_tree_model_get (GTK_TREE_MODEL (ui->store), &iter, KB_COL_INDEX, &idx, -1);
  if (idx >= G_N_ELEMENTS (keybind_specs))
    return;

  gui_keybinds_set (keybind_specs[idx].action_name, 0, 0);
  refresh_keybind_store_rows (ui->store);

  gchar *msg = g_strdup_printf (_("Cleared shortcut for %s."),
                                _(keybind_specs[idx].label));
  gtk_label_set_text (ui->status, msg);
  g_free (msg);
}

static void
on_edit_selected_clicked (GtkButton *button, gpointer user_data)
{
  KeybindDialogUI *ui = user_data;
  GtkTreeSelection *sel = gtk_tree_view_get_selection (ui->view);
  GtkTreeModel *model = NULL;
  GtkTreeIter iter;

  (void) button;
  if (!gtk_tree_selection_get_selected (sel, &model, &iter))
    return;

  GtkTreePath *path = gtk_tree_model_get_path (model, &iter);
  gtk_widget_grab_focus (GTK_WIDGET (ui->view));
  gtk_tree_view_set_cursor_on_cell (ui->view, path, ui->accel_column,
                                    ui->accel_renderer, TRUE);
  gtk_tree_path_free (path);
}

static void
on_clear_selected_clicked (GtkButton *button, gpointer user_data)
{
  KeybindDialogUI *ui = user_data;
  GtkTreeSelection *sel = gtk_tree_view_get_selection (ui->view);
  GtkTreeModel *model = NULL;
  GtkTreeIter iter;
  guint idx = 0;

  (void) button;
  if (!gtk_tree_selection_get_selected (sel, &model, &iter))
    return;

  gtk_tree_model_get (model, &iter, KB_COL_INDEX, &idx, -1);
  if (idx < G_N_ELEMENTS (keybind_specs))
    {
      gui_keybinds_set (keybind_specs[idx].action_name, 0, 0);
      refresh_keybind_store_rows (ui->store);
      gchar *msg = g_strdup_printf (_("Cleared shortcut for %s."),
                                    _(keybind_specs[idx].label));
      gtk_label_set_text (ui->status, msg);
      g_free (msg);
    }
}

static void
on_reset_defaults_clicked (GtkButton *button, gpointer user_data)
{
  KeybindDialogUI *ui = user_data;
  (void) button;
  gui_keybinds_reset_defaults ();
  refresh_keybind_store_rows (ui->store);
  gtk_label_set_text (ui->status, _("Restored default keyboard shortcuts."));
}

void
gui_keybinds_show_dialog (GtkWindow *parent)
{
  KeybindDialogUI ui = { 0 };
  GtkWidget *dialog = gtk_dialog_new_with_buttons (_("Keybindings"),
    parent, GTK_DIALOG_MODAL | GTK_DIALOG_DESTROY_WITH_PARENT,
    _("_Close"), GTK_RESPONSE_CLOSE, NULL);
  gtk_window_set_default_size (GTK_WINDOW (dialog), 480, 440);

  GtkWidget *content = gtk_dialog_get_content_area (GTK_DIALOG (dialog));
  gtk_box_set_spacing (GTK_BOX (content), 8);
  gtk_container_set_border_width (GTK_CONTAINER (content), 12);

  GtkWidget *hint = gtk_label_new (
    _("Click a shortcut or select an action and click Change Shortcut, then press the new key combination."));
  gtk_label_set_xalign (GTK_LABEL (hint), 0);
  gtk_label_set_line_wrap (GTK_LABEL (hint), TRUE);
  gtk_box_pack_start (GTK_BOX (content), hint, FALSE, FALSE, 0);

  ui.store = gtk_list_store_new (KB_COL_COUNT,
                                 G_TYPE_UINT, G_TYPE_STRING,
                                 G_TYPE_UINT, G_TYPE_UINT);
  populate_keybind_store (ui.store);

  ui.view = GTK_TREE_VIEW (gtk_tree_view_new_with_model (GTK_TREE_MODEL (ui.store)));
  g_object_unref (ui.store);
  gtk_tree_view_set_enable_search (ui.view, FALSE);

  GtkCellRenderer *action_renderer = gtk_cell_renderer_text_new ();
  g_object_set (action_renderer, "xpad", 6, "ypad", 4, NULL);
  GtkTreeViewColumn *action_col = gtk_tree_view_column_new_with_attributes (
    _("Action"), action_renderer, "text", KB_COL_LABEL, NULL);
  gtk_tree_view_column_set_expand (action_col, TRUE);
  gtk_tree_view_append_column (ui.view, action_col);

  ui.accel_renderer = gtk_cell_renderer_accel_new ();
  g_object_set (ui.accel_renderer,
                "editable", TRUE,
                "accel-mode", GTK_CELL_RENDERER_ACCEL_MODE_OTHER,
                "xpad", 8, "ypad", 4, NULL);
  g_signal_connect (ui.accel_renderer, "accel-edited",
                    G_CALLBACK (on_accel_edited), &ui);
  g_signal_connect (ui.accel_renderer, "accel-cleared",
                    G_CALLBACK (on_accel_cleared), &ui);
  ui.accel_column = gtk_tree_view_column_new_with_attributes (
    _("Shortcut"), ui.accel_renderer,
    "accel-key", KB_COL_KEYVAL,
    "accel-mods", KB_COL_MODS,
    NULL);
  gtk_tree_view_column_set_min_width (ui.accel_column, 150);
  gtk_tree_view_append_column (ui.view, ui.accel_column);

  GtkWidget *scroller = gtk_scrolled_window_new (NULL, NULL);
  gtk_scrolled_window_set_policy (GTK_SCROLLED_WINDOW (scroller),
                                  GTK_POLICY_AUTOMATIC, GTK_POLICY_AUTOMATIC);
  gtk_scrolled_window_set_shadow_type (GTK_SCROLLED_WINDOW (scroller), GTK_SHADOW_NONE);
  gtk_style_context_add_class (gtk_widget_get_style_context (scroller), "zt47-table-frame");
  gtk_container_add (GTK_CONTAINER (scroller), GTK_WIDGET (ui.view));
  gtk_box_pack_start (GTK_BOX (content), scroller, TRUE, TRUE, 0);

  GtkWidget *actions_bar = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 6);
  GtkWidget *edit_btn = gtk_button_new_with_mnemonic (_("C_hange Shortcut"));
  GtkWidget *clear_btn = gtk_button_new_with_mnemonic (_("C_lear"));
  GtkWidget *reset_btn = gtk_button_new_with_mnemonic (_("_Reset Defaults"));
  g_signal_connect (edit_btn, "clicked", G_CALLBACK (on_edit_selected_clicked), &ui);
  g_signal_connect (clear_btn, "clicked", G_CALLBACK (on_clear_selected_clicked), &ui);
  g_signal_connect (reset_btn, "clicked", G_CALLBACK (on_reset_defaults_clicked), &ui);
  gtk_box_pack_start (GTK_BOX (actions_bar), edit_btn, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (actions_bar), clear_btn, FALSE, FALSE, 0);
  gtk_box_pack_end (GTK_BOX (actions_bar), reset_btn, FALSE, FALSE, 0);
  gtk_box_pack_start (GTK_BOX (content), actions_bar, FALSE, FALSE, 0);

  ui.status = GTK_LABEL (gtk_label_new (_("Note: Ctrl + Scroll Up/Down also zooms editor font size.")));
  gtk_label_set_xalign (ui.status, 0);
  gtk_style_context_add_class (gtk_widget_get_style_context (GTK_WIDGET (ui.status)),
                               "zt47-section-title");
  gtk_box_pack_start (GTK_BOX (content), GTK_WIDGET (ui.status), FALSE, FALSE, 0);

  GtkTreePath *first = gtk_tree_path_new_first ();
  gtk_tree_selection_select_path (gtk_tree_view_get_selection (ui.view), first);
  gtk_tree_path_free (first);

  gtk_widget_show_all (content);
  gtk_dialog_run (GTK_DIALOG (dialog));
  gtk_widget_destroy (dialog);
}
