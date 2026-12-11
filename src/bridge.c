/*
  Copyright (C) 2003  Sridhar Ratnakumar <srid@srid.ca>
	
  This file is part of GNUSim8085.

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

/* AZ47 8085 Sim changes, 2026-12-09: drive the live debugger in bounded slices. */

#include "bridge.h"
#include "8085-asm.h"
#include "8085-link.h"
#include "asm-err-comm.h"
#include "config.h"
#include "gui-app.h"
#include "gui-debugger.h"
#include "gui-list-memory.h"
#include "gui-list-message.h"
#include "gui-list-stack.h"
#include "gui-view.h"

#define RUN_SLICE_INSTRUCTIONS 512
#define RUN_SLICE_MS 12
#define DISPLAY_INTERVAL_US 50000

static BState state = B_STATE_IDLE;
static gboolean assembled;
static gboolean stepping;
static BTraceMode trace_mode;
static guint run_source;
static gint64 last_refresh;
static gint call_depth;
static gboolean step_over_call, first_observation;
static eef_addr_t starting_sp;
static eef_addr_t last_loaded_address;
static EefExecution execution;
static gchar *execution_problem;
static gint run_to_address = -1;
static guint8 memory_watchpoints[EEF_ADDR_T_MAX + 1];
static EefInstructionTrace watchpoint_hit;
static guint watchpoint_writes;
static AsmSource *ds_source;
static EefMemBlock *ds_memblock;
static GtkWidget *statusbar;

BState
b_get_state (void)
{
  return state;
}

static void
update_gui_state (void)
{
  const gboolean idle = state == B_STATE_IDLE;
  const gboolean running = state == B_STATE_RUNNING;
  const gchar *idle_actions[] = {
    "newfile", "openfile", "resetregisters", "resetflags", "resetports",
    "resetmemory", "assemble", "start_debug", "listing", "examples"
  };
  const gchar *available_when_paused[] = {
    "savefile", "savefileas", "run", "step_in", "step_over", "step_out", "run_to_cursor"
  };

  for (guint i = 0; i < G_N_ELEMENTS (idle_actions); ++i)
    gtk_action_set_sensitive (lookup_action_widget (app->window_main, idle_actions[i]), idle);
  for (guint i = 0; i < G_N_ELEMENTS (available_when_paused); ++i)
    gtk_action_set_sensitive (lookup_action_widget (app->window_main, available_when_paused[i]),
                              !running);
  gtk_action_set_sensitive (lookup_action_widget (app->window_main, "resetall"), TRUE);
  gtk_action_set_sensitive (lookup_action_widget (app->window_main, "stop_debug"), !idle);
  gtk_action_set_sensitive (lookup_action_widget (app->window_main, "pause"), running);
  gtk_action_set_sensitive (lookup_action_widget (app->window_main, "continue"),
                            state == B_STATE_DEBUG);
}

static void
set_sim_status (const gchar *text)
{
  GtkStatusbar *bar = GTK_STATUSBAR (statusbar);
  const guint context = gtk_statusbar_get_context_id (bar, SIM_CONTEXT);
  gtk_statusbar_pop (bar, context);
  gtk_statusbar_push (bar, context, text);
}

static void
ds_clean_up (void)
{
  if (ds_memblock)
    eef_mem_block_delete (ds_memblock, TRUE);
  if (ds_source)
    asm_source_destroy (ds_source);
  ds_memblock = NULL;
  ds_source = NULL;
}

static void
highlight_line (gint line)
{
  gui_editor_clear_all_highlights (app->editor);
  if (line >= 0)
    {
      gui_editor_set_highlight (app->editor, line, TRUE);
      gui_editor_goto_line (app->editor, line + 1);
    }
}

static void
pause_at (eef_addr_t address, gint line, const gchar *reason)
{
  state = B_STATE_DEBUG;
  run_to_address = -1;
  gui_editor_set_readonly (app->editor, TRUE);
  gtk_text_view_set_cursor_visible (GTK_TEXT_VIEW (app->editor->widget), TRUE);
  highlight_line (line);
  set_sim_status (reason);
  update_gui_state ();
  gui_view_update_all ();
  gui_debugger_publish (reason, TRUE, address, stepping);
}

static void
end_execution (const gchar *status, gboolean pulse)
{
  state = B_STATE_IDLE;
  stepping = FALSE;
  assembled = FALSE;
  run_to_address = -1;
  watchpoint_writes = 0;
  gui_editor_set_readonly (app->editor, FALSE);
  highlight_line (-1);
  set_sim_status (status);
  update_gui_state ();
  gui_view_update_all ();
  gui_debugger_publish (status, FALSE, 0, pulse);
}

static void
report_execution_error (const gchar *message)
{
  gui_list_message_add (message, 0, ASM_ERR_ERROR);
  end_execution (_("Execution stopped"), FALSE);
  set_sim_status (message);
}

static void
on_instruction (const EefInstructionTrace *instruction)
{
  const eef_addr_t old_sp = eef_join16 (instruction->before_reg.sph,
                                        instruction->before_reg.spl);
  const eef_addr_t sp = eef_regpair_get ('S');

  const gboolean call_taken = eef_is_call_instr (instruction->opcode) &&
                              sp == (eef_addr_t) (old_sp - 2);
  const gboolean return_taken = eef_is_ret_instr (instruction->opcode) &&
                                sp == (eef_addr_t) (old_sp + 2);

  if (stepping && trace_mode == B_TRACE_OVER && first_observation)
    step_over_call = call_taken;
  if (stepping && trace_mode == B_TRACE_OUT)
    call_depth += call_taken - return_taken;
  first_observation = FALSE;

  gui_debugger_observe (instruction);

  for (guint i = 0; i < instruction->write_count; i++)
    {
      const EefWrite *write = &instruction->writes[i];
      if (!write->port && memory_watchpoints[write->address] == B_WATCHPOINT_ENABLED)
        watchpoint_writes |= 1u << i;
    }
  if (watchpoint_writes)
    watchpoint_hit = *instruction;
}

static gboolean
before_instruction (eef_addr_t address, eef_addr_t previous, gboolean finished)
{
  if (finished)
    return TRUE;

  if (watchpoint_writes || address == run_to_address)
    return FALSE;

  const gint line = eef_link_get_line_no (address);
  if (line < 0)
    {
      execution_problem = g_strdup_printf (
        _("No instruction is mapped at %04Xh. Check the branch target or add HLT."),
        address);
      return FALSE;
    }

  if (gui_editor_is_marked (app->editor, line))
    return FALSE;
  if (!stepping)
    return TRUE;

  switch (trace_mode)
    {
    case B_TRACE_IN:
      return FALSE;
    case B_TRACE_OVER:
      return step_over_call && eef_regpair_get ('S') != starting_sp;
    case B_TRACE_OUT:
      return call_depth >= 0;
    }

  return FALSE;
}

static void
pause_for_watchpoint (eef_addr_t pc)
{
  gint source_line = eef_link_get_line_no (watchpoint_hit.address);

  pause_at (pc, eef_link_get_line_no (pc), _("Watchpoint hit"));
  for (guint i = 0; i < watchpoint_hit.write_count; i++)
    {
      if (!(watchpoint_writes & (1u << i)))
        continue;
      const EefWrite *write = &watchpoint_hit.writes[i];
      gchar *message = g_strdup_printf (
        _("Watchpoint at %04Xh: instruction at %04Xh wrote %02Xh → %02Xh."),
        write->address, watchpoint_hit.address, write->before, write->after);
      gui_list_message_add (message, source_line + 1, ASM_ERR_MESSAGE);
      set_sim_status (message);
      g_free (message);
    }
  watchpoint_writes = 0;
}

static gboolean
run_slice (gpointer user_data)
{
  const EefExecutionResult result = eef_execution_slice (&execution, RUN_SLICE_INSTRUCTIONS);
  const eef_addr_t pc = eef_pc_get ();

  if (result == EEF_EXECUTION_MORE && !watchpoint_writes)
    {
      const gint64 now = g_get_monotonic_time ();
      if (now - last_refresh >= DISPLAY_INTERVAL_US)
        {
          gui_debugger_publish (_("Running"), TRUE, pc, FALSE);
          gui_list_memory_update ();
          last_refresh = now;
        }
      return G_SOURCE_CONTINUE;
    }

  run_source = 0;
  if (watchpoint_writes)
    pause_for_watchpoint (pc);
  else if (execution_problem)
    {
      report_execution_error (execution_problem);
      g_clear_pointer (&execution_problem, g_free);
    }
  else if (result == EEF_EXECUTION_ERROR)
    {
      gchar *message = g_strdup_printf (_("Cannot execute opcode %02Xh at %04Xh."),
                                        eef_get_op_at_addr (pc), pc);
      report_execution_error (message);
      g_free (message);
    }
  else if (result == EEF_EXECUTION_HALTED)
    end_execution (_("Halted"), stepping);
  else
    pause_at (pc, eef_link_get_line_no (pc),
              pc == run_to_address ? _("Cursor reached") : _("Paused"));

  return G_SOURCE_REMOVE;
}

static gboolean
check_entry (eef_addr_t address)
{
  if (eef_link_get_line_no (address) >= 0)
    return TRUE;

  gchar *message = g_strdup_printf (
    _("No instruction is mapped at %04Xh. Check the program and its load address."),
    address);
  report_execution_error (message);
  g_free (message);
  return FALSE;
}

static void
cancel_run_on_close (GtkWidget *widget, gpointer user_data)
{
  if (run_source)
    {
      g_source_remove (run_source);
      run_source = 0;
    }
  g_clear_pointer (&execution_problem, g_free);
}

static void
start_run (eef_addr_t address)
{
  first_observation = TRUE;
  step_over_call = FALSE;
  call_depth = 0;
  starting_sp = eef_regpair_get ('S');
  last_refresh = g_get_monotonic_time ();

  if (state == B_STATE_DEBUG)
    {
      /* The first resumed instruction has already passed its breakpoint. */
      execution.first = TRUE;
    }
  else
    eef_execution_start (&execution, address);
  state = B_STATE_RUNNING;
  highlight_line (-1);
  gui_editor_set_readonly (app->editor, TRUE);
  update_gui_state ();
  set_sim_status (_("Simulator: Running"));
  gui_debugger_publish (_("Running"), TRUE, address, FALSE);
  run_source = g_timeout_add (RUN_SLICE_MS, run_slice, NULL);
}

static void
start_at_entry (void)
{
  if (!check_entry (last_loaded_address))
    return;

  gui_list_stack_reset ();
  const gint line = eef_link_get_line_no (last_loaded_address);
  if (last_loaded_address == run_to_address)
    pause_at (last_loaded_address, line, _("Cursor reached"));
  else if (gui_editor_is_marked (app->editor, line))
    pause_at (last_loaded_address, line, _("Paused"));
  else
    start_run (last_loaded_address);
}

void
b_init (void)
{
  GtkWidget *panel = lookup_widget (app->window_main, "vbox_data");
  GtkNotebook *notebook = GTK_NOTEBOOK (lookup_widget (app->window_main, "notebook5"));
  statusbar = lookup_widget (app->window_main, "main_statusbar");
  eef_set_trace_callback (before_instruction);
  eef_set_instruction_callback (on_instruction);
  g_signal_connect (app->window_main, "destroy", G_CALLBACK (cancel_run_on_close), NULL);
  gui_debugger_attach (panel, notebook);
  update_gui_state ();
}

static void
program_loaded (gint start_addr)
{
  last_loaded_address = start_addr;
  assembled = TRUE;
  run_to_address = -1;
  watchpoint_writes = 0;
  eef_regpair_put ('S', 0xFFFF);
  eef_execution_start (&execution, last_loaded_address);
  gui_debugger_clear ();
  set_sim_status (_("Assembled"));
  gui_view_update_all ();
  gui_debugger_publish (_("Assembled"), eef_link_get_line_no (last_loaded_address) >= 0,
                        last_loaded_address, FALSE);
}

gboolean
b_assemble (char *text, gint start_addr)
{
  if (state != B_STATE_IDLE)
    return FALSE;

  ds_clean_up ();
  eef_asm_init ();
  set_sim_status (_("Assembler: running"));
  highlight_line (-1);
  assembled = eef_asm_assemble (text, start_addr, &ds_source, &ds_memblock);

  if (!assembled)
    {
      ds_clean_up ();
      gui_debugger_clear ();
      set_sim_status (_("Assembly failed"));
      gui_debugger_publish (_("Assembly failed"), FALSE, 0, FALSE);
      return FALSE;
    }

  program_loaded (start_addr);
  return TRUE;
}

gboolean
b_assemble_to_cursor (const gchar *text, gint start_addr, gint line)
{
  AsmSource *source;
  EefMemBlock *block;
  eef_addr_t destination;

  if (state != B_STATE_IDLE)
    return FALSE;

  eef_asm_init ();
  if (!eef_asm_assemble_to_cursor (text, start_addr, line, &source, &block, &destination))
    {
      set_sim_status (_("Cannot run to cursor. Check Diagnostics."));
      return FALSE;
    }

  ds_clean_up ();
  ds_source = source;
  ds_memblock = block;
  program_loaded (start_addr);
  run_to_address = destination;
  stepping = FALSE;
  start_at_entry ();
  return TRUE;
}

gboolean
b_run_to_cursor (gint line)
{
  if (state != B_STATE_DEBUG || !ds_source)
    return FALSE;

  const gint address = eef_asm_find_instruction (ds_source, line);
  if (address < 0)
    {
      const gchar *message = _("This line has no executable instruction.");
      gui_list_message_clear ();
      gui_list_message_add (message, line + 1, ASM_ERR_ERROR);
      set_sim_status (message);
      return FALSE;
    }

  const eef_addr_t pc = eef_pc_get ();
  stepping = FALSE;
  if (address == pc)
    pause_at (pc, line, _("Cursor reached"));
  else if (check_entry (pc))
    {
      run_to_address = address;
      start_run (pc);
    }
  return TRUE;
}

gboolean
b_execute (void)
{
  if (!assembled || state == B_STATE_RUNNING)
    return FALSE;
  if (state == B_STATE_DEBUG)
    return b_continue_execution ();

  stepping = FALSE;
  start_at_entry ();
  return TRUE;
}

void
b_pause_execution (void)
{
  if (state != B_STATE_RUNNING)
    return;

  g_clear_handle_id (&run_source, g_source_remove);
  const eef_addr_t pc = eef_pc_get ();
  stepping = FALSE;
  pause_at (pc, eef_link_get_line_no (pc), _("Paused"));
}

gboolean
b_continue_execution (void)
{
  if (state != B_STATE_DEBUG)
    return FALSE;

  const eef_addr_t pc = eef_pc_get ();
  stepping = FALSE;
  if (check_entry (pc))
    start_run (pc);
  return TRUE;
}

gboolean
b_resume_execution (BTraceMode mode)
{
  if (!assembled || state == B_STATE_RUNNING)
    return FALSE;
  stepping = TRUE;
  trace_mode = mode;
  if (state == B_STATE_DEBUG)
    {
      const eef_addr_t pc = eef_pc_get ();
      if (check_entry (pc))
        start_run (pc);
    }
  else
    {
      if (!check_entry (last_loaded_address))
        return TRUE;
      gui_list_stack_reset ();
      pause_at (last_loaded_address, eef_link_get_line_no (last_loaded_address), _("Paused"));
    }
  return TRUE;
}

void
b_enter_debug_mode (void)
{
  if (state == B_STATE_IDLE)
    b_resume_execution (B_TRACE_IN);
}

void
b_debug_stop (void)
{
  if (state == B_STATE_IDLE)
    return;
  if (run_source)
    {
      g_source_remove (run_source);
      run_source = 0;
    }
  end_execution (_("Stopped"), FALSE);
}

void
b_set_memory_watchpoint (eef_addr_t address, BWatchpoint watchpoint)
{
  memory_watchpoints[address] = watchpoint;
}

BWatchpoint
b_get_memory_watchpoint (eef_addr_t address)
{
  return memory_watchpoints[address];
}

void
b_toggle_breakpoint (void)
{
  gui_editor_toggle_mark (app->editor);
}

AsmSource *
b_get_src (void)
{
  return ds_source;
}
