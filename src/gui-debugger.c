/* SPDX-License-Identifier: GPL-2.0-or-later
 * Created for AZ47 8085 Sim, 2026-12-09.
 */

#include "gui-debugger.h"
#include "asm-id.h"
#include "8085-instructions.h"
#include "bridge.h"
#include "gui-app.h"
#include "gui-list-memory.h"
#include "gui-list-io.h"

#define TRACE_CAPACITY 160
#define RECENT_WRITE_STEPS 12

enum
{
  REG_A, REG_B, REG_C, REG_D, REG_E, REG_H, REG_L, REG_SP, REG_PSW,
  REG_INT, FLAG_S, FLAG_Z, FLAG_AC, FLAG_P, FLAG_CY, FLAG_IE, FIELD_COUNT
};

static const gchar *const field_names[FIELD_COUNT] = {
  "A", "B", "C", "D", "E", "H", "L", "SP", "PSW",
  "INT", "S", "Z", "AC", "P", "CY", "IE"
};

typedef struct
{
  EefInstructionTrace instruction;
  guint16 values[FIELD_COUNT];
  eef_addr_t next_pc;
} TraceEntry;

enum { TRACE_SEQUENCE, TRACE_ADDRESS, TRACE_OPCODE, TRACE_CHANGES, TRACE_COLUMNS };
enum { DISASM_MARKER, DISASM_ADDR_TEXT, DISASM_BYTES, DISASM_MNEMONIC, DISASM_WEIGHT, DISASM_ADDR_VALUE, DISASM_COLUMNS };

static TraceEntry trace[TRACE_CAPACITY];
static guint64 memory_write_sequence[EEF_ADDR_T_MAX + 1];
static guint64 latest_sequence, published_sequence;
static const IdOpcode *instruction_by_opcode[EEF_DATA_T_MAX + 1];
static GtkWidget *pc_box, *pc_label, *status_label, *instruction_label;
static GtkWidget *field_boxes[FIELD_COUNT];
static GtkWidget *field_labels[FIELD_COUNT];
static GtkWidget *pair_cards[3];
static GtkWidget *pair_value_labels[3];
static GtkWidget *trace_detail, *write_buttons[2];
static GtkNotebook *inspector_notebook;
static GtkListStore *trace_store;
static GtkTreeView *trace_view;
static GtkListStore *disassembly_store;
static GtkWidget *disassembly_view;
static gboolean showing_next_instruction;
static eef_addr_t next_instruction_address;
static guint pulse_timeout;

static void on_trace_destroy (GtkWidget *widget, gpointer user_data);

static void
read_values (const EefReg *reg, const EefFlag *flag, gboolean interrupt_enabled,
             guint16 values[FIELD_COUNT])
{
  const guint16 snapshot[FIELD_COUNT] = {
    reg->a, reg->b, reg->c, reg->d, reg->e, reg->h, reg->l,
    eef_join16 (reg->sph, reg->spl), eef_join16 (reg->pswh, reg->pswl),
    reg->int_reg, flag->s != 0, flag->z != 0, flag->ac != 0,
    flag->p != 0, flag->c != 0, interrupt_enabled != 0
  };

  memcpy (values, snapshot, sizeof snapshot);
}

static GtkWidget *
debug_label (const gchar *text, const gchar *style)
{
  GtkWidget *label = gtk_label_new (text);

  gtk_widget_set_halign (label, GTK_ALIGN_START);
  if (style)
    gtk_style_context_add_class (gtk_widget_get_style_context (label), style);
  return label;
}

static gchar *
format_instruction (eef_data_t opcode, guint length, eef_addr_t operand)
{
  const IdOpcode *entry = instruction_by_opcode[opcode];
  GString *text;

  if (!entry)
    return g_strdup_printf (_("Invalid opcode %02Xh"), opcode);

  text = g_string_new (entry->op_str);
  if (entry->num_args > 0)
    g_string_append_printf (text, " %s", entry->arg1);
  if (entry->num_args > 1)
    g_string_append_printf (text, ", %s", entry->arg2);
  if (length > 1)
    g_string_append_printf (text, "%s%0*Xh", entry->num_args ? ", " : " ",
                            length == 2 ? 2 : 4, operand);

  return g_string_free (text, FALSE);
}

static gchar *
disassemble_at (eef_addr_t address, gint *out_length)
{
  const eef_data_t opcode = eef_get_op_at_addr (address);
  const gint length = CLAMP (eef_instruction_length (opcode), 1, 3);
  const eef_data_t second = eef_get_op_at_addr ((eef_addr_t) (address + 1));
  const eef_data_t third = eef_get_op_at_addr ((eef_addr_t) (address + 2));
  const eef_addr_t operand = length == 3 ? eef_join16 (third, second) : second;

  if (out_length)
    *out_length = length;
  return format_instruction (opcode, length, operand);
}

static gchar *
format_changes (const TraceEntry *step)
{
  const EefInstructionTrace *instruction = &step->instruction;
  guint16 before[FIELD_COUNT];
  GString *changes = g_string_new (NULL);

  read_values (&instruction->before_reg, &instruction->before_flag,
               instruction->before_interrupt_enable, before);
  for (guint i = 0; i < FIELD_COUNT; ++i)
    {
      if (before[i] == step->values[i])
        continue;

      if (changes->len)
        g_string_append (changes, "  ·  ");
      const guint width = i >= FLAG_S ? 1 : (i == REG_SP || i == REG_PSW ? 4 : 2);
      g_string_append_printf (changes, "%s %0*X → %0*X", field_names[i],
                              (gint) width, before[i], (gint) width, step->values[i]);
    }

  if (step->next_pc != (eef_addr_t) (instruction->address + instruction->length))
    {
      if (changes->len)
        g_string_append (changes, "  ·  ");
      g_string_append_printf (changes, "PC %04X → %04X", instruction->address,
                              step->next_pc);
    }

  for (guint i = 0; i < instruction->write_count; ++i)
    {
      const EefWrite *write = &instruction->writes[i];
      if (changes->len)
        g_string_append (changes, "  ·  ");
      g_string_append_printf (changes,
                              write->port ? _("Port %02Xh %02X → %02X") :
                                            _("Memory %04Xh %02X → %02X"),
                              write->address, write->before, write->after);
    }

  if (!changes->len)
    g_string_append (changes, _("No register, flag, or bus changes"));

  return g_string_free (changes, FALSE);
}

static const TraceEntry *
trace_entry (guint64 sequence)
{
  if (sequence == 0 || sequence > latest_sequence ||
      latest_sequence - sequence >= TRACE_CAPACITY)
    return NULL;

  return &trace[(sequence - 1) % TRACE_CAPACITY];
}

static void
refresh_instruction_summary (void)
{
  const TraceEntry *step = trace_entry (latest_sequence);
  gchar *text = NULL;

  if (!instruction_label)
    return;

  if (showing_next_instruction)
    {
      gchar *mnemonic = disassemble_at (next_instruction_address, NULL);
      text = g_strdup_printf (_("Next  %s"), mnemonic);
      g_free (mnemonic);
    }
  else if (step)
    {
      const EefInstructionTrace *last = &step->instruction;
      gchar *mnemonic = format_instruction (last->opcode, last->length, last->operand);
      text = g_strdup_printf (_("Last  %04Xh  %s"), last->address, mnemonic);
      g_free (mnemonic);
    }

  gtk_label_set_text (GTK_LABEL (instruction_label), text ? text : _("Awaiting assembly"));
  gtk_widget_set_tooltip_text (instruction_label, text);
  g_free (text);
}

static void
focus_destination (eef_addr_t address, gboolean port)
{
  if (port)
    {
      GtkWidget *page = lookup_widget (app->window_main, "vbox20");
      GtkEntry *entry = GTK_ENTRY (lookup_widget (app->window_main, "io_list_start"));
      gchar text[6];

      g_snprintf (text, sizeof text, "%02Xh", address);
      gtk_entry_set_text (entry, text);
      gui_list_io_set_start (address);
      gui_list_io_update ();
      gtk_notebook_set_current_page (inspector_notebook,
                                    gtk_notebook_page_num (inspector_notebook, page));
      gtk_widget_grab_focus (GTK_WIDGET (entry));
    }
  else
    gui_list_memory_focus_address (address);
}

static void
show_write (GtkButton *button, gpointer user_data)
{
  const gint address = GPOINTER_TO_INT (g_object_get_data (G_OBJECT (button), "address"));
  const gboolean port = GPOINTER_TO_INT (g_object_get_data (G_OBJECT (button), "port"));
  (void) user_data;
  focus_destination (address, port);
}

static void
on_trace_selection (GtkTreeSelection *selection, gpointer user_data)
{
  GtkTreeModel *model;
  GtkTreeIter iter;
  guint64 sequence = 0;

  (void) user_data;
  if (gtk_tree_selection_get_selected (selection, &model, &iter))
    gtk_tree_model_get (model, &iter, TRACE_SEQUENCE, &sequence, -1);

  const TraceEntry *step = trace_entry (sequence);
  for (guint i = 0; i < G_N_ELEMENTS (write_buttons); ++i)
    {
      const gboolean has_write = step && i < step->instruction.write_count;
      if (has_write)
        {
          const EefWrite *write = &step->instruction.writes[i];
          gchar *text = g_strdup_printf (write->port ? _("Port %02Xh") :
                                                       _("Memory %04Xh"),
                                         write->address);
          gtk_button_set_label (GTK_BUTTON (write_buttons[i]), text);
          g_free (text);
          g_object_set_data (G_OBJECT (write_buttons[i]), "address", GINT_TO_POINTER (write->address));
          g_object_set_data (G_OBJECT (write_buttons[i]), "port", GINT_TO_POINTER (write->port));
        }
      gtk_widget_set_visible (write_buttons[i], has_write);
    }

  gchar *label = step ? format_changes (step) :
                 g_strdup (latest_sequence ? _("Select an instruction to inspect its changes.") :
                                             _("Run or step to capture instructions."));
  gtk_label_set_text (GTK_LABEL (trace_detail), label);
  g_free (label);
}

static void
on_trace_activate (GtkTreeView *view, GtkTreePath *path, GtkTreeViewColumn *column,
                   gpointer user_data)
{
  GtkTreeIter iter;
  guint64 sequence;

  (void) view;
  (void) column;
  (void) user_data;
  if (!gtk_tree_model_get_iter (GTK_TREE_MODEL (trace_store), &iter, path))
    return;

  gtk_tree_model_get (GTK_TREE_MODEL (trace_store), &iter, TRACE_SEQUENCE, &sequence, -1);
  const TraceEntry *step = trace_entry (sequence);
  if (!step)
    return;

  if (step->instruction.write_count)
    focus_destination (step->instruction.writes[0].address,
                       step->instruction.writes[0].port);
  else
    gui_list_memory_focus_address (step->instruction.address);
}

static void
on_trace_map (GtkWidget *widget, gpointer user_data)
{
  GtkTreeSelection *selection = gtk_tree_view_get_selection (GTK_TREE_VIEW (widget));
  GtkTreeModel *model;
  GtkTreeIter iter;

  (void) user_data;
  if (gtk_tree_selection_get_selected (selection, &model, &iter))
    {
      GtkTreePath *path = gtk_tree_model_get_path (model, &iter);
      if (path)
        {
          gtk_tree_view_scroll_to_cell (GTK_TREE_VIEW (widget), path, NULL, FALSE, 0, 0);
          gtk_tree_path_free (path);
        }
    }
}

static void
add_trace_column (const gchar *title, gint field, gboolean fixed_glyphs)
{
  GtkCellRenderer *renderer = gtk_cell_renderer_text_new ();
  g_object_set (renderer, "ellipsize", PANGO_ELLIPSIZE_END, NULL);
  if (fixed_glyphs)
    g_object_set (renderer, "family", "monospace", NULL);

  GtkTreeViewColumn *column =
    gtk_tree_view_column_new_with_attributes (title, renderer, "text", field, NULL);
  gtk_tree_view_column_set_resizable (column, TRUE);
  if (field == TRACE_CHANGES)
    {
      gtk_tree_view_column_set_expand (column, TRUE);
      gtk_tree_view_column_set_min_width (column, 80);
    }
  gtk_tree_view_append_column (trace_view, column);
}

static void
build_trace (GtkNotebook *notebook)
{
  GtkWidget *scroller = gtk_scrolled_window_new (NULL, NULL);
  GtkWidget *actions = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 6);

  GtkWidget *trace_page = gtk_box_new (GTK_ORIENTATION_VERTICAL, 6);
  g_signal_connect (trace_page, "destroy", G_CALLBACK (on_trace_destroy), NULL);
  gtk_container_set_border_width (GTK_CONTAINER (trace_page), 8);
  gtk_scrolled_window_set_shadow_type (GTK_SCROLLED_WINDOW (scroller), GTK_SHADOW_NONE);
  gtk_style_context_add_class (gtk_widget_get_style_context (scroller), "zt47-table-frame");
  trace_store = gtk_list_store_new (TRACE_COLUMNS, G_TYPE_UINT64, G_TYPE_STRING,
                                   G_TYPE_STRING, G_TYPE_STRING);
  trace_view = GTK_TREE_VIEW (gtk_tree_view_new_with_model (GTK_TREE_MODEL (trace_store)));
  g_object_unref (trace_store);
  atk_object_set_name (gtk_widget_get_accessible (GTK_WIDGET (trace_view)), _("Instruction trace"));
  gtk_style_context_add_class (gtk_widget_get_style_context (GTK_WIDGET (trace_view)),
                               "az47-trace");
  add_trace_column (_("Address"), TRACE_ADDRESS, TRUE);
  add_trace_column (_("Instruction"), TRACE_OPCODE, TRUE);
  add_trace_column (_("Changes"), TRACE_CHANGES, FALSE);
  gtk_scrolled_window_set_policy (GTK_SCROLLED_WINDOW (scroller), GTK_POLICY_AUTOMATIC,
                                  GTK_POLICY_AUTOMATIC);
  gtk_container_add (GTK_CONTAINER (scroller), GTK_WIDGET (trace_view));
  gtk_box_pack_start (GTK_BOX (trace_page), scroller, TRUE, TRUE, 0);

  trace_detail = debug_label (_("Run or step to capture instructions."), "az47-debug-status");
  gtk_label_set_line_wrap (GTK_LABEL (trace_detail), TRUE);
  gtk_label_set_line_wrap_mode (GTK_LABEL (trace_detail), PANGO_WRAP_WORD_CHAR);
  gtk_label_set_max_width_chars (GTK_LABEL (trace_detail), 31);
  gtk_label_set_selectable (GTK_LABEL (trace_detail), TRUE);
  gtk_box_pack_start (GTK_BOX (trace_page), trace_detail, FALSE, TRUE, 0);
  gtk_box_pack_start (GTK_BOX (trace_page), actions, FALSE, FALSE, 0);
  for (guint i = 0; i < G_N_ELEMENTS (write_buttons); ++i)
    {
      write_buttons[i] = gtk_button_new ();
      gtk_widget_set_no_show_all (write_buttons[i], TRUE);
      gtk_box_pack_start (GTK_BOX (actions), write_buttons[i], FALSE, FALSE, 0);
      g_signal_connect (write_buttons[i], "clicked", G_CALLBACK (show_write), NULL);
    }

  g_signal_connect (gtk_tree_view_get_selection (trace_view), "changed",
                    G_CALLBACK (on_trace_selection), NULL);
  g_signal_connect (trace_view, "row-activated", G_CALLBACK (on_trace_activate), NULL);
  g_signal_connect (trace_view, "map", G_CALLBACK (on_trace_map), NULL);
  gtk_widget_show_all (trace_page);
  gtk_notebook_append_page (notebook, trace_page, gtk_label_new (_("Trace")));
  g_object_set_data (G_OBJECT (notebook), "Trace", trace_page);
}

void
gui_debugger_refresh_disassembly (void)
{
  refresh_instruction_summary ();

  if (!disassembly_view || !disassembly_store)
    return;
  if (b_get_state () == B_STATE_RUNNING && !gtk_widget_get_mapped (disassembly_view))
    return;

  const eef_addr_t pc = eef_pc_get ();
  const TraceEntry *previous = trace_entry (latest_sequence);
  eef_addr_t address = pc;
  if (previous)
    {
      const eef_addr_t prior = previous->instruction.address;
      const gint length = eef_instruction_length (eef_get_op_at_addr (prior));
      if (length > 0 && (eef_addr_t) (prior + length) == pc)
        address = prior;
    }

  gtk_list_store_clear (disassembly_store);
  for (guint row = 0; row < 24; ++row)
    {
      gchar position[6], bytes[9];
      gint length = 1;
      const eef_data_t opcode = eef_get_op_at_addr (address);
      const eef_data_t second = eef_get_op_at_addr ((eef_addr_t) (address + 1));
      const eef_data_t third = eef_get_op_at_addr ((eef_addr_t) (address + 2));
      gchar *instruction = disassemble_at (address, &length);
      GtkTreeIter iter;

      g_snprintf (position, sizeof position, "%04Xh", address);
      if (length == 3)
        g_snprintf (bytes, sizeof bytes, "%02X %02X %02X", opcode, second, third);
      else if (length == 2)
        g_snprintf (bytes, sizeof bytes, "%02X %02X", opcode, second);
      else
        g_snprintf (bytes, sizeof bytes, "%02X", opcode);
      gtk_list_store_insert_with_values (disassembly_store, &iter, -1,
        DISASM_MARKER, address == pc ? "PC" : "",
        DISASM_ADDR_TEXT, position,
        DISASM_BYTES, bytes,
        DISASM_MNEMONIC, instruction,
        DISASM_WEIGHT, address == pc ? PANGO_WEIGHT_BOLD : PANGO_WEIGHT_NORMAL,
        DISASM_ADDR_VALUE, (guint) address,
        -1);
      if (address == pc)
        gtk_tree_selection_select_iter (
          gtk_tree_view_get_selection (GTK_TREE_VIEW (disassembly_view)), &iter);
      g_free (instruction);
      address = (eef_addr_t) (address + length);
    }
}

static void
map_disassembly (GtkWidget *widget, gpointer data)
{
  (void) widget;
  (void) data;
  gui_debugger_refresh_disassembly ();
}

static void
on_disassembly_activate (GtkTreeView *view, GtkTreePath *path,
                         GtkTreeViewColumn *column, gpointer user_data)
{
  GtkTreeIter iter;
  guint address = 0;

  (void) view;
  (void) column;
  (void) user_data;
  if (!gtk_tree_model_get_iter (GTK_TREE_MODEL (disassembly_store), &iter, path))
    return;
  gtk_tree_model_get (GTK_TREE_MODEL (disassembly_store), &iter, DISASM_ADDR_VALUE, &address, -1);
  gui_list_memory_focus_address ((eef_addr_t) address);
}

static void
build_disassembly (GtkNotebook *notebook)
{
  GtkWidget *page = gtk_scrolled_window_new (NULL, NULL);
  const gchar *headings[] = { "", _("Address"), _("Bytes"), _("Instruction") };
  disassembly_store = gtk_list_store_new (DISASM_COLUMNS, G_TYPE_STRING, G_TYPE_STRING,
                                       G_TYPE_STRING, G_TYPE_STRING, G_TYPE_INT, G_TYPE_UINT);
  disassembly_view = gtk_tree_view_new_with_model (GTK_TREE_MODEL (disassembly_store));
  g_object_unref (disassembly_store);
  g_object_add_weak_pointer (G_OBJECT (disassembly_view), (gpointer *) &disassembly_view);
  gtk_style_context_add_class (gtk_widget_get_style_context (disassembly_view), "zt47-disassembly");
  atk_object_set_name (gtk_widget_get_accessible (disassembly_view), _("Live disassembly"));
  gtk_tree_view_set_enable_search (GTK_TREE_VIEW (disassembly_view), FALSE);
  for (guint i = 0; i < G_N_ELEMENTS (headings); ++i)
    {
      GtkCellRenderer *renderer = gtk_cell_renderer_text_new ();
      g_object_set (renderer, "family", "monospace", NULL);
      GtkTreeViewColumn *col = gtk_tree_view_column_new_with_attributes (
        headings[i], renderer, "text", i, "weight", DISASM_WEIGHT, NULL);
      gtk_tree_view_column_set_resizable (col, i > 0);
      if (i == DISASM_MNEMONIC)
        gtk_tree_view_column_set_expand (col, TRUE);
      gtk_tree_view_append_column (GTK_TREE_VIEW (disassembly_view), col);
    }
  gtk_scrolled_window_set_policy (GTK_SCROLLED_WINDOW (page),
                                  GTK_POLICY_AUTOMATIC, GTK_POLICY_AUTOMATIC);
  gtk_scrolled_window_set_shadow_type (GTK_SCROLLED_WINDOW (page), GTK_SHADOW_NONE);
  gtk_style_context_add_class (gtk_widget_get_style_context (page), "zt47-table-frame");
  g_object_set (page, "margin", 8, NULL);
  gtk_container_add (GTK_CONTAINER (page), disassembly_view);
  g_signal_connect (disassembly_view, "map", G_CALLBACK (map_disassembly), NULL);
  g_signal_connect (disassembly_view, "row-activated", G_CALLBACK (on_disassembly_activate), NULL);
  gtk_widget_show_all (page);
  gtk_notebook_append_page (notebook, page, gtk_label_new (_("Disassembly")));
  g_object_set_data (G_OBJECT (notebook), "Disassembly", page);
}

static const gchar *
field_default_tooltip (guint field)
{
  switch (field)
    {
    case REG_A:   return _("Accumulator (8-bit)");
    case REG_B:   return _("Register B (BC high byte)");
    case REG_C:   return _("Register C (BC low byte)");
    case REG_D:   return _("Register D (DE high byte)");
    case REG_E:   return _("Register E (DE low byte)");
    case REG_H:   return _("Register H (HL high byte)");
    case REG_L:   return _("Register L (HL low byte)");
    case REG_SP:  return _("Stack pointer (16-bit)");
    case REG_PSW: return _("Program status word (Accumulator and Flags)");
    case REG_INT: return _("Interrupt mask / latch register");
    case FLAG_S:  return _("Sign flag (bit 7)");
    case FLAG_Z:  return _("Zero flag (bit 6)");
    case FLAG_AC: return _("Auxiliary carry flag (bit 4)");
    case FLAG_P:  return _("Parity flag (bit 2)");
    case FLAG_CY: return _("Carry flag (bit 0)");
    case FLAG_IE: return _("Interrupt enable flip-flop");
    default:      return NULL;
    }
}

static GtkWidget *
make_cpu_box (const gchar *title_text, const gchar *initial_value,
              const gchar *box_class, const gchar *value_class,
              gboolean horizontal, GtkWidget **out_value_label)
{
  GtkWidget *box = gtk_box_new (horizontal ? GTK_ORIENTATION_HORIZONTAL : GTK_ORIENTATION_VERTICAL,
                                horizontal ? 4 : 1);
  GtkWidget *name = debug_label (title_text, "zt47-box-title");
  GtkWidget *value = debug_label (initial_value, value_class);

  gtk_style_context_add_class (gtk_widget_get_style_context (box), "zt47-cpu-box");
  if (box_class)
    gtk_style_context_add_class (gtk_widget_get_style_context (box), box_class);

  if (horizontal)
    {
      gtk_widget_set_halign (value, GTK_ALIGN_END);
      gtk_label_set_xalign (GTK_LABEL (value), 1.0f);
      gtk_box_pack_start (GTK_BOX (box), name, FALSE, FALSE, 0);
      gtk_box_pack_end (GTK_BOX (box), value, TRUE, TRUE, 0);
    }
  else
    {
      gtk_box_pack_start (GTK_BOX (box), name, FALSE, FALSE, 0);
      gtk_box_pack_start (GTK_BOX (box), value, FALSE, FALSE, 0);
    }

  *out_value_label = value;
  return box;
}

static GtkWidget *
make_pair_card (const gchar *pair_title, const gchar *pair_tooltip,
                guint high_field, guint low_field,
                GtkWidget **out_pair_value)
{
  GtkWidget *card = gtk_box_new (GTK_ORIENTATION_VERTICAL, 3);
  GtkWidget *header = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 4);
  GtkWidget *title = debug_label (pair_title, "zt47-pair-title");
  GtkWidget *pair_val = debug_label ("0000h", "zt47-pair-value");
  GtkWidget *row = gtk_grid_new ();

  gtk_style_context_add_class (gtk_widget_get_style_context (card), "zt47-pair-card");
  gtk_widget_set_tooltip_text (card, pair_tooltip);

  gtk_widget_set_halign (pair_val, GTK_ALIGN_END);
  gtk_label_set_xalign (GTK_LABEL (pair_val), 1.0f);
  gtk_box_pack_start (GTK_BOX (header), title, FALSE, FALSE, 0);
  gtk_box_pack_end (GTK_BOX (header), pair_val, TRUE, TRUE, 0);
  gtk_box_pack_start (GTK_BOX (card), header, FALSE, TRUE, 0);

  gtk_grid_set_column_homogeneous (GTK_GRID (row), TRUE);
  gtk_grid_set_column_spacing (GTK_GRID (row), 5);
  field_boxes[high_field] = make_cpu_box (field_names[high_field], "00", "zt47-reg-box",
                                          "az47-value", TRUE, &field_labels[high_field]);
  field_boxes[low_field] = make_cpu_box (field_names[low_field], "00", "zt47-reg-box",
                                         "az47-value", TRUE, &field_labels[low_field]);
  gtk_style_context_add_class (gtk_widget_get_style_context (field_boxes[high_field]),
                               "zt47-reg-pair-cell");
  gtk_style_context_add_class (gtk_widget_get_style_context (field_boxes[low_field]),
                               "zt47-reg-pair-cell");
  gtk_grid_attach (GTK_GRID (row), field_boxes[high_field], 0, 0, 1, 1);
  gtk_grid_attach (GTK_GRID (row), field_boxes[low_field], 1, 0, 1, 1);
  gtk_box_pack_start (GTK_BOX (card), row, FALSE, TRUE, 0);

  *out_pair_value = pair_val;
  return card;
}

void
gui_debugger_attach (GtkWidget *panel, GtkNotebook *notebook)
{
  GtkWidget *inspector = gtk_box_new (GTK_ORIENTATION_VERTICAL, 7);
  GtkWidget *heading = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 6);
  GtkWidget *reg_group = gtk_box_new (GTK_ORIENTATION_VERTICAL, 5);
  GtkWidget *pointers_grid = gtk_grid_new ();
  GtkWidget *instr_box = gtk_box_new (GTK_ORIENTATION_HORIZONTAL, 4);
  GtkWidget *acc_psw_grid = gtk_grid_new ();
  GtkWidget *flag_group = gtk_box_new (GTK_ORIENTATION_VERTICAL, 5);
  GtkWidget *flags_grid = gtk_grid_new ();
  GtkWidget *title = debug_label (_("Registers"), "zt47-section-title");
  const struct
  {
    const gchar *title;
    const gchar *tooltip;
    guint high_field;
    guint low_field;
  } reg_pairs[3] = {
    { "BC", _("BC register pair (16-bit)"), REG_B, REG_C },
    { "DE", _("DE register pair (16-bit)"), REG_D, REG_E },
    { "HL", _("HL register pair (16-bit memory pointer M)"), REG_H, REG_L }
  };

  inspector_notebook = notebook;
  for (gint i = 0; i < asm_id_total_opcodes (); ++i)
    {
      const IdOpcode *entry = asm_id_get_opcode () + i;
      if (entry->op_num >= 0 && entry->op_num <= EEF_DATA_T_MAX)
        instruction_by_opcode[entry->op_num] = entry;
    }

  gtk_style_context_add_class (gtk_widget_get_style_context (inspector), "az47-inspector");
  gtk_style_context_add_class (gtk_widget_get_style_context (reg_group), "zt47-cpu-group");
  gtk_style_context_add_class (gtk_widget_get_style_context (flag_group), "zt47-cpu-group");
  gtk_container_set_border_width (GTK_CONTAINER (inspector), 2);

  gtk_box_pack_start (GTK_BOX (heading), title, FALSE, FALSE, 0);
  status_label = debug_label (_("Ready"), "az47-debug-status");
  gtk_widget_set_halign (status_label, GTK_ALIGN_END);
  gtk_label_set_xalign (GTK_LABEL (status_label), 1.0f);
  gtk_label_set_ellipsize (GTK_LABEL (status_label), PANGO_ELLIPSIZE_END);
  gtk_box_pack_end (GTK_BOX (heading), status_label, TRUE, TRUE, 0);
  gtk_box_pack_start (GTK_BOX (reg_group), heading, FALSE, TRUE, 0);

  /* 16-bit control pointers: PC beside SP */
  gtk_grid_set_column_homogeneous (GTK_GRID (pointers_grid), TRUE);
  gtk_grid_set_column_spacing (GTK_GRID (pointers_grid), 5);
  pc_box = make_cpu_box ("PC", "0000h", "zt47-reg-box", "az47-pc", FALSE, &pc_label);
  gtk_widget_set_tooltip_text (pc_box, _("Program counter (16-bit)"));
  field_boxes[REG_SP] = make_cpu_box ("SP", "FFFFh", "zt47-reg-box", "az47-sp",
                                      FALSE, &field_labels[REG_SP]);
  gtk_grid_attach (GTK_GRID (pointers_grid), pc_box, 0, 0, 1, 1);
  gtk_grid_attach (GTK_GRID (pointers_grid), field_boxes[REG_SP], 1, 0, 1, 1);
  gtk_box_pack_start (GTK_BOX (reg_group), pointers_grid, FALSE, TRUE, 0);

  /* Live next/last instruction banner */
  gtk_style_context_add_class (gtk_widget_get_style_context (instr_box), "zt47-cpu-box");
  gtk_style_context_add_class (gtk_widget_get_style_context (instr_box), "zt47-instr-box");
  instruction_label = debug_label (_("Awaiting assembly"), "az47-value");
  gtk_label_set_xalign (GTK_LABEL (instruction_label), 0);
  gtk_label_set_ellipsize (GTK_LABEL (instruction_label), PANGO_ELLIPSIZE_END);
  gtk_widget_set_hexpand (instruction_label, TRUE);
  gtk_widget_set_halign (instruction_label, GTK_ALIGN_FILL);
  gtk_box_pack_start (GTK_BOX (instr_box), instruction_label, TRUE, TRUE, 0);
  gtk_box_pack_start (GTK_BOX (reg_group), instr_box, FALSE, TRUE, 0);

  /* Accumulator & Program Status Word pair: A beside PSW */
  gtk_grid_set_column_homogeneous (GTK_GRID (acc_psw_grid), TRUE);
  gtk_grid_set_column_spacing (GTK_GRID (acc_psw_grid), 5);
  field_boxes[REG_A] = make_cpu_box ("A", "00", "zt47-reg-box", "az47-reg-primary",
                                     FALSE, &field_labels[REG_A]);
  field_boxes[REG_PSW] = make_cpu_box ("PSW", "0000h", "zt47-reg-box", "az47-reg-primary",
                                       FALSE, &field_labels[REG_PSW]);
  gtk_grid_attach (GTK_GRID (acc_psw_grid), field_boxes[REG_A], 0, 0, 1, 1);
  gtk_grid_attach (GTK_GRID (acc_psw_grid), field_boxes[REG_PSW], 1, 0, 1, 1);
  gtk_box_pack_start (GTK_BOX (reg_group), acc_psw_grid, FALSE, TRUE, 0);

  /* General-purpose register pairs stacked down with high/low bytes beside each other */
  for (guint p = 0; p < 3; ++p)
    {
      pair_cards[p] = make_pair_card (reg_pairs[p].title, reg_pairs[p].tooltip,
                                      reg_pairs[p].high_field, reg_pairs[p].low_field,
                                      &pair_value_labels[p]);
      gtk_box_pack_start (GTK_BOX (reg_group), pair_cards[p], FALSE, TRUE, 0);
    }

  /* Interrupt register row */
  field_boxes[REG_INT] = make_cpu_box ("INT", "00", "zt47-reg-box",
                                       "az47-value", TRUE, &field_labels[REG_INT]);
  gtk_box_pack_start (GTK_BOX (reg_group), field_boxes[REG_INT], FALSE, TRUE, 0);
  gtk_box_pack_start (GTK_BOX (inspector), reg_group, FALSE, TRUE, 0);

  gtk_box_pack_start (GTK_BOX (flag_group), debug_label (_("Flags"), "zt47-section-title"),
                      FALSE, FALSE, 0);
  gtk_grid_set_column_homogeneous (GTK_GRID (flags_grid), TRUE);
  gtk_grid_set_column_spacing (GTK_GRID (flags_grid), 5);
  gtk_grid_set_row_spacing (GTK_GRID (flags_grid), 5);
  for (guint field = FLAG_S; field < FIELD_COUNT; ++field)
    {
      const guint idx = field - FLAG_S;
      field_boxes[field] = make_cpu_box (field_names[field], "0", "zt47-flag-box",
                                         "az47-value", TRUE, &field_labels[field]);
      gtk_grid_attach (GTK_GRID (flags_grid), field_boxes[field], idx % 3, idx / 3, 1, 1);
    }
  gtk_box_pack_start (GTK_BOX (flag_group), flags_grid, FALSE, TRUE, 0);
  gtk_box_pack_start (GTK_BOX (inspector), flag_group, FALSE, TRUE, 0);

  build_trace (notebook);
  build_disassembly (notebook);
  gtk_box_pack_start (GTK_BOX (panel), inspector, FALSE, TRUE, 0);
  gtk_box_reorder_child (GTK_BOX (panel), inspector, 0);
  gtk_widget_show_all (inspector);
  gui_debugger_refresh_registers (TRUE);
}

void
gui_debugger_observe (const EefInstructionTrace *instruction)
{
  ++latest_sequence;
  TraceEntry *step = &trace[(latest_sequence - 1) % TRACE_CAPACITY];
  step->instruction = *instruction;
  step->next_pc = eef_pc_get ();
  read_values (&sys.reg, &sys.flag, sys.int_enable, step->values);

  for (guint i = 0; i < instruction->write_count; ++i)
    if (!instruction->writes[i].port)
      memory_write_sequence[instruction->writes[i].address] = latest_sequence;
}

gboolean
gui_debugger_memory_written (eef_addr_t address)
{
  const guint64 sequence = memory_write_sequence[address];
  return sequence > 0 && latest_sequence - sequence < RECENT_WRITE_STEPS;
}

static gboolean
clear_pulse (gpointer user_data)
{
  (void) user_data;
  pulse_timeout = 0;
  if (pc_box)
    gtk_style_context_remove_class (gtk_widget_get_style_context (pc_box), "az47-recent");
  if (pc_label)
    gtk_style_context_remove_class (gtk_widget_get_style_context (pc_label), "az47-recent");
  return G_SOURCE_REMOVE;
}

static void
on_trace_destroy (GtkWidget *widget, gpointer user_data)
{
  (void) widget;
  (void) user_data;
  if (pulse_timeout)
    {
      g_source_remove (pulse_timeout);
      pulse_timeout = 0;
    }
}

void
gui_debugger_clear (void)
{
  latest_sequence = 0;
  published_sequence = 0;
  showing_next_instruction = FALSE;
  memset (memory_write_sequence, 0, sizeof memory_write_sequence);
  if (trace_store)
    {
      gtk_list_store_clear (trace_store);
      on_trace_selection (gtk_tree_view_get_selection (trace_view), NULL);
    }
}

void
gui_debugger_refresh_registers (gboolean reset)
{
  guint16 current[FIELD_COUNT], before[FIELD_COUNT];
  const TraceEntry *step = reset ? NULL : trace_entry (latest_sequence);

  if (!pc_label)
    return;

  read_values (&sys.reg, &sys.flag, sys.int_enable, current);
  if (step)
    read_values (&step->instruction.before_reg, &step->instruction.before_flag,
                 step->instruction.before_interrupt_enable, before);

  for (guint i = 0; i < FIELD_COUNT; ++i)
    {
      const gboolean changed = step && current[i] == step->values[i] && current[i] != before[i];
      GtkWidget *target_box = field_boxes[i] ? field_boxes[i] : field_labels[i];
      GtkStyleContext *box_style = gtk_widget_get_style_context (target_box);
      const gboolean addr_field = (i == REG_SP || i == REG_PSW);
      gchar text[10];
      const gint width = i >= FLAG_S ? 1 : (addr_field ? 4 : 2);

      g_snprintf (text, sizeof text, "%0*X%s%s", width, current[i],
                  addr_field ? "h" : "", changed ? "*" : "");
      gtk_label_set_text (GTK_LABEL (field_labels[i]), text);
      if (changed)
        gtk_style_context_add_class (box_style, "az47-changed");
      else
        gtk_style_context_remove_class (box_style, "az47-changed");

      if (i >= FLAG_S)
        {
          if (current[i] != 0)
            gtk_style_context_add_class (box_style, "zt47-flag-active");
          else
            gtk_style_context_remove_class (box_style, "zt47-flag-active");
        }

      gtk_widget_set_tooltip_text (target_box,
        changed ? _("Changed on the last instruction") : field_default_tooltip (i));
    }

  /* Update combined 16-bit pair readouts (BC, DE, HL) and pair-card change highlights */
  const guint pair_fields[3][2] = {
    { REG_B, REG_C },
    { REG_D, REG_E },
    { REG_H, REG_L }
  };
  for (guint p = 0; p < 3; ++p)
    {
      if (!pair_value_labels[p] || !pair_cards[p])
        continue;
      const guint hi = pair_fields[p][0];
      const guint lo = pair_fields[p][1];
      const guint16 pair16 = (guint16) (((current[hi] & 0xFFu) << 8) | (current[lo] & 0xFFu));
      const gboolean pair_changed = step &&
        ((current[hi] == step->values[hi] && current[hi] != before[hi]) ||
         (current[lo] == step->values[lo] && current[lo] != before[lo]));
      GtkStyleContext *card_style = gtk_widget_get_style_context (pair_cards[p]);
      gchar ptext[8];

      g_snprintf (ptext, sizeof ptext, "%04Xh", pair16);
      gtk_label_set_text (GTK_LABEL (pair_value_labels[p]), ptext);
      if (pair_changed)
        gtk_style_context_add_class (card_style, "az47-changed");
      else
        gtk_style_context_remove_class (card_style, "az47-changed");
    }

  gchar address[6];
  g_snprintf (address, sizeof address, "%04Xh", eef_pc_get ());
  gtk_label_set_text (GTK_LABEL (pc_label), address);
  if (showing_next_instruction)
    next_instruction_address = eef_pc_get ();
  gui_debugger_refresh_disassembly ();
}

static void
publish_trace (void)
{
  const guint64 first = latest_sequence > TRACE_CAPACITY ?
    latest_sequence - TRACE_CAPACITY + 1 : 1;
  GtkTreeModel *model = GTK_TREE_MODEL (trace_store);
  GtkTreeIter iter;

  while (gtk_tree_model_get_iter_first (model, &iter))
    {
      guint64 sequence;
      gtk_tree_model_get (model, &iter, TRACE_SEQUENCE, &sequence, -1);
      if (sequence >= first)
        break;
      gtk_list_store_remove (trace_store, &iter);
    }

  for (guint64 seq = MAX (first, published_sequence + 1); seq <= latest_sequence; ++seq)
    {
      const TraceEntry *step = trace_entry (seq);
      const EefInstructionTrace *instruction = &step->instruction;
      gchar address[6];
      gchar *mnemonic = format_instruction (instruction->opcode, instruction->length,
                                            instruction->operand);
      gchar *changes = format_changes (step);

      g_snprintf (address, sizeof address, "%04Xh", instruction->address);
      gtk_list_store_insert_with_values (trace_store, &iter, -1, TRACE_SEQUENCE, seq,
                                        TRACE_ADDRESS, address, TRACE_OPCODE, mnemonic,
                                        TRACE_CHANGES, changes, -1);
      g_free (changes);
      g_free (mnemonic);
    }
  published_sequence = latest_sequence;

  GtkTreeSelection *selection = gtk_tree_view_get_selection (trace_view);
  const gint count = gtk_tree_model_iter_n_children (model, NULL);
  if (count > 0)
    {
      GtkTreePath *path = gtk_tree_path_new_from_indices (count - 1, -1);
      gtk_tree_selection_select_path (selection, path);
      if (gtk_widget_get_realized (GTK_WIDGET (trace_view)))
        gtk_tree_view_scroll_to_cell (trace_view, path, NULL, FALSE, 0, 0);
      gtk_tree_path_free (path);
    }
  else
    on_trace_selection (selection, NULL);
}

void
gui_debugger_publish (const gchar *status, gboolean has_next,
                      eef_addr_t next_address, gboolean pulse)
{
  if (!pc_label)
    return;

  const gboolean new_steps = latest_sequence != published_sequence;
  showing_next_instruction = has_next;
  next_instruction_address = next_address;

  gui_debugger_refresh_registers (FALSE);
  if (new_steps)
    publish_trace ();
  gtk_label_set_text (GTK_LABEL (status_label), status);
  gtk_widget_set_tooltip_text (status_label, status);
  refresh_instruction_summary ();

  if (pulse && new_steps)
    {
      gboolean animations;
      g_object_get (gtk_widget_get_settings (pc_label), "gtk-enable-animations", &animations, NULL);
      if (animations)
        {
          if (pulse_timeout)
            g_source_remove (pulse_timeout);
          if (pc_box)
            gtk_style_context_add_class (gtk_widget_get_style_context (pc_box), "az47-recent");
          pulse_timeout = g_timeout_add (210, clear_pulse, NULL);
        }
    }
}
