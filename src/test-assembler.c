/* AZ47 8085 Sim assembler regressions, 2026-12-09.
 * SPDX-License-Identifier: GPL-2.0-or-later
 */

#include "8085-asm.h"
#include "8085-link.h"
#include "8085.h"
#include "gui-list-message.h"

static guint errors;
static gint first_error_line;
static gchar *last_error_text;

/* Keep the assembler tests independent of the GTK window. */
void
gui_list_message_clear (void)
{
  errors = 0;
  first_error_line = -1;
  g_clear_pointer (&last_error_text, g_free);
}

void
gui_list_message_add (const gchar *message, gint line, gint type)
{
  if (type == ASM_ERR_ERROR)
    {
      g_assert_nonnull (message);
      if (errors == 0)
        {
          first_error_line = line;
          g_free (last_error_text);
          last_error_text = g_strdup (message);
        }
      errors++;
    }
}

static void
check_malformed_source (void)
{
  g_assert_cmpuint (eef_asm_validate ("hlt\ndb 1,,2", 0x4200), ==, 1);
  g_assert_cmpint (first_error_line, ==, 2);
  g_assert_cmpuint (eef_asm_validate ("mvi a,\njmp undefined\n", 0x4200), ==, 1);
  g_assert_cmpint (first_error_line, ==, 1);
  g_assert_cmpuint (eef_asm_validate ("mvi a,256\njmp undefined\n", 0x4200), ==, 2);
  g_assert_cmpint (first_error_line, ==, 1);
  g_assert_cmpuint (eef_asm_validate ("mvi a,42h\nhlt", 0x4200), ==, 0);
  g_assert_cmpuint (errors, ==, 0);
}

static void
check_source_limits (void)
{
  gchar *label = g_strnfill (ASM_DS_MAX_IDENTIFIER_LENGTH, 'a');
  gchar *source = g_strdup_printf ("%s: hlt", label);
  g_assert_cmpuint (eef_asm_validate (source, 0), ==, 1);
  g_free (source);
  g_free (label);

  gchar *operand = g_strnfill (ASM_DS_MAX_OPERAND, '2');
  source = g_strdup_printf ("db %s", operand);
  g_assert_cmpuint (eef_asm_validate (source, 0), ==, 1);
  g_free (source);
  g_free (operand);

  source = g_strnfill (ASM_SOURCE_MAX_LINES, '\n');
  g_assert_cmpuint (eef_asm_validate (source, 0), ==, 1);
  g_assert_cmpint (first_error_line, ==, ASM_SOURCE_MAX_LINES + 1);
  g_free (source);
}

static void
check_load_limits (void)
{
  AsmSource *source;
  EefMemBlock *block;
  g_assert_cmpuint (eef_asm_validate ("hlt", -1), ==, 1);
  g_assert_cmpuint (eef_asm_validate ("hlt", 0x10000), ==, 1);
  g_assert_cmpuint (eef_asm_validate ("mvi a,1", 0xffff), ==, 1);

  GString *full_memory = g_string_new ("");
  for (gint i = 0; i < 131; i++)
    g_string_append (full_memory, "ds 500\n");
  g_string_append (full_memory, "ds 35\nhlt");
  eef_asm_init ();
  g_assert (eef_asm_assemble (full_memory->str, 0, &source, &block));
  g_assert_cmpuint (block->size, ==, 65536);
  g_assert_cmpuint (sys.mem[65535], ==, 0x76);
  g_assert_cmpint (eef_link_get_line_no (65535), ==, 132);
  eef_mem_block_delete (block, TRUE);
  asm_source_destroy (source);
  g_string_free (full_memory, TRUE);
}

static void
check_validation_preserves_loaded_program (void)
{
  AsmSource *source;
  EefMemBlock *block;

  eef_asm_init ();
  g_assert (eef_asm_assemble ("live: mvi a,1\nhlt", 0x4200, &source, &block));
  sys.reg.pch = 0x42;
  sys.reg.pcl = 0x00;
  eef_regpair_put ('S', 0x6ffc);
  EefSystem *before = g_new (EefSystem, 1);
  memcpy (before, &sys, sizeof sys);
  AsmSymEntry *live = asm_sym_query ("live");
  g_assert_nonnull (live);

  g_assert_cmpuint (eef_asm_validate ("trial: mvi a,2\nhlt", 0x4210), ==, 0);
  g_assert_cmpuint (eef_asm_validate ("trial: db 9,,7\nhlt", 0x4210), ==, 1);
  g_assert_cmpint (memcmp (before, &sys, sizeof sys), ==, 0);
  g_assert (asm_sym_query ("live") == live);
  g_assert_null (asm_sym_query ("trial"));
  g_assert_cmpint (eef_link_get_line_no (0x4200), ==, 0);
  g_assert_cmpint (eef_link_get_line_no (0x4210), ==, -1);

  g_free (before);
  eef_mem_block_delete (block, TRUE);
  asm_source_destroy (source);
}

static void
check_assemble_to_cursor_non_executable_preserves_state (void)
{
  AsmSource *live_src = NULL, *cursor_src = NULL;
  EefMemBlock *live_blk = NULL, *cursor_blk = NULL;
  eef_addr_t destination = 0;

  eef_reset_all ();
  eef_asm_init ();
  g_assert (eef_asm_assemble ("keep: mvi a,2Ah\nhlt", 0x4200, &live_src, &live_blk));
  sys.reg.a = 0x2A;
  sys.reg.pch = 0x42;
  sys.reg.pcl = 0x02;
  sys.mem[0xFFFF] = 0x2A;

  EefSystem *snapshot = g_new (EefSystem, 1);
  memcpy (snapshot, &sys, sizeof sys);
  AsmSymEntry *keep_sym = asm_sym_query ("keep");
  g_assert_nonnull (keep_sym);

  const gchar *candidate = "; header comment\nval: db 10h, 20h\nbuf: ds 4\nmvi a, 1\nhlt";
  /* Line 0 is a comment, line 1 is DB, line 2 is DS: none may load or disturb sys. */
  for (gint non_exec_line = 0; non_exec_line < 3; ++non_exec_line)
    {
      eef_asm_init ();
      g_assert_false (eef_asm_assemble_to_cursor (candidate, 0x4300, non_exec_line,
                                                  &cursor_src, &cursor_blk, &destination));
      g_assert_null (cursor_src);
      g_assert_null (cursor_blk);
      g_assert_cmpuint (errors, ==, 1);
      g_assert_cmpint (first_error_line, ==, non_exec_line + 1);
      g_assert_cmpint (memcmp (snapshot, &sys, sizeof sys), ==, 0);
      g_assert (asm_sym_query ("keep") == keep_sym);
      g_assert_null (asm_sym_query ("val"));
      g_assert_cmpint (eef_link_get_line_no (0x4200), ==, 0);
      g_assert_cmpint (eef_link_get_line_no (0x4300), ==, -1);
    }

  /* Line 3 ("mvi a, 1") is executable at 0x4300 + 2 + 4 = 0x4306. */
  eef_asm_init ();
  g_assert_true (eef_asm_assemble_to_cursor (candidate, 0x4300, 3,
                                             &cursor_src, &cursor_blk, &destination));
  g_assert_cmpuint (destination, ==, 0x4306);

  eef_mem_block_delete (cursor_blk, TRUE);
  asm_source_destroy (cursor_src);
  eef_mem_block_delete (live_blk, TRUE);
  asm_source_destroy (live_src);
  g_free (snapshot);
}

static guint observed_writes;
static EefInstructionTrace last_observed;

static void
record_cpu_step (const EefInstructionTrace *trace_step)
{
  last_observed = *trace_step;
  observed_writes += trace_step->write_count;
}

static void
check_cpu_write_observation_boundaries (void)
{
  AsmSource *source = NULL;
  EefMemBlock *block = NULL;
  EefExecution exec;

  eef_reset_all ();
  observed_writes = 0;
  memset (&last_observed, 0, sizeof last_observed);
  eef_set_instruction_callback (record_cpu_step);

  /* Assembly loading and direct eef_mem_put outside execution must not fire callbacks. */
  eef_asm_init ();
  g_assert_true (eef_asm_assemble (
    "mvi a, 2Ah\n"
    "sta 0FFFFh\n"
    "sta 0FFFFh\n"
    "sta 0000h\n"
    "hlt", 0x4200, &source, &block));
  eef_mem_put (0xFFFF, 0x11);
  g_assert_cmpuint (observed_writes, ==, 0);

  eef_execution_start (&exec, 0x4200);
  /* Step 1: MVI A, 2Ah */
  g_assert_cmpint (eef_execution_slice (&exec, 1), ==, EEF_EXECUTION_MORE);
  g_assert_cmpuint (sys.reg.a, ==, 0x2A);
  g_assert_cmpuint (observed_writes, ==, 0);

  /* Step 2: STA 0FFFFh (0x11 -> 0x2A at upper boundary FFFFh) */
  g_assert_cmpint (eef_execution_slice (&exec, 1), ==, EEF_EXECUTION_MORE);
  g_assert_cmpuint (last_observed.address, ==, 0x4202);
  g_assert_cmpuint (last_observed.write_count, ==, 1);
  g_assert_false (last_observed.writes[0].port);
  g_assert_cmpuint (last_observed.writes[0].address, ==, 0xFFFF);
  g_assert_cmpuint (last_observed.writes[0].before, ==, 0x11);
  g_assert_cmpuint (last_observed.writes[0].after, ==, 0x2A);
  g_assert_cmpuint (eef_pc_get (), ==, 0x4205);

  /* Step 3: STA 0FFFFh again (same-value CPU write 0x2A -> 0x2A) */
  g_assert_cmpint (eef_execution_slice (&exec, 1), ==, EEF_EXECUTION_MORE);
  g_assert_cmpuint (last_observed.address, ==, 0x4205);
  g_assert_cmpuint (last_observed.write_count, ==, 1);
  g_assert_cmpuint (last_observed.writes[0].address, ==, 0xFFFF);
  g_assert_cmpuint (last_observed.writes[0].before, ==, 0x2A);
  g_assert_cmpuint (last_observed.writes[0].after, ==, 0x2A);

  /* Step 4: STA 0000h (lower boundary 0000h) */
  g_assert_cmpint (eef_execution_slice (&exec, 1), ==, EEF_EXECUTION_MORE);
  g_assert_cmpuint (last_observed.address, ==, 0x4208);
  g_assert_cmpuint (last_observed.write_count, ==, 1);
  g_assert_cmpuint (last_observed.writes[0].address, ==, 0x0000);
  g_assert_cmpuint (last_observed.writes[0].before, ==, 0x00);
  g_assert_cmpuint (last_observed.writes[0].after, ==, 0x2A);

  /* Step 5: HLT */
  g_assert_cmpint (eef_execution_slice (&exec, 1), ==, EEF_EXECUTION_HALTED);

  eef_set_instruction_callback (NULL);
  eef_mem_block_delete (block, TRUE);
  asm_source_destroy (source);
  g_clear_pointer (&last_error_text, g_free);
}

int
main (int argc, char **argv)
{
  g_test_init (&argc, &argv, NULL);
  asm_sym_init ();
  g_test_add_func ("/assembler/malformed-source", check_malformed_source);
  g_test_add_func ("/assembler/source-limits", check_source_limits);
  g_test_add_func ("/assembler/load-limits", check_load_limits);
  g_test_add_func ("/assembler/validation-preserves-loaded-program",
                   check_validation_preserves_loaded_program);
  g_test_add_func ("/assembler/assemble-to-cursor-non-executable-preserves-state",
                   check_assemble_to_cursor_non_executable_preserves_state);
  g_test_add_func ("/cpu/write-observation-boundaries",
                   check_cpu_write_observation_boundaries);
  return g_test_run ();
}
