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


/* AZ47 8085 Sim changes, 2026-12-09: observe instructions and bus writes. */

#include "8085.h"
#include "8085-instructions.h"
#include "8085-memblock.h"
#include "config.h"

/* errors */
char *err_regname = "None of RegName"; 

/* signal handlers */
EefSigHandle hdl_mm_update = NULL;
EefSigHandle hdl_io_update = NULL;
EefSigHandle hdl_error = NULL;

/* Only one System */
EefSystem sys;

/* cb */
static EefTraceCallback trace_cb = NULL;
static EefInstructionCallback instruction_cb = NULL;
static EefInstructionTrace *active_instruction = NULL;
static EefStackModifiedCallBack stack_cb = NULL;
/* reset */
void
eef_reset_reg (void)
{
  EEF_CLEAR (sys.reg);

  sys.reg.sph = 0xff;
  sys.reg.spl = 0xff;
}

void
eef_reset_flag (void)
{
  EEF_CLEAR (sys.flag);
}

void
eef_reset_io (void)
{
  EEF_CLEAR (sys.io);
}

void
eef_reset_mem (void)
{
  EEF_CLEAR (sys.mem);
}

void
eef_reset_all (void)
{
  EEF_CLEAR (sys);
  sys.reg.sph = 0xff;
  sys.reg.spl = 0xff;
}

#undef EEF_CLEAR

eef_addr_t
eef_swap_bytes (eef_addr_t data)
{
  eef_addr_t r = 0;
  r = (eef_data_t) data;
  r <<= 8;
  r |= (data >> 8);
  return r;
}

eef_addr_t
eef_swap_bytes_in_addr (eef_addr_t addr)
{
  eef_addr_t r = 0;
  r = sys.mem[(eef_addr_t) (addr + 1)];
  r <<= 8;
  r |= (sys.mem[addr]);
  return r;
}

void
eef_split16 (eef_addr_t data, eef_data_t * h, eef_data_t * l)
{
  g_assert (h);
  g_assert (l);

  *l = (eef_data_t) data;
  *h = (eef_data_t) (data >> 8);

}

eef_addr_t
eef_join16 (eef_data_t h, eef_data_t l)
{
  eef_addr_t r;
  r = h;
  r <<= 8;
  r |= l;
  return r;
}


eef_addr_t
eef_mem16_get (eef_addr_t addr)
{
  return eef_swap_bytes_in_addr (addr);
}

void
eef_mem16_put (eef_addr_t addr, eef_addr_t bigendi)
{
  eef_mem_put (addr, (eef_data_t) bigendi);
  eef_mem_put ((eef_addr_t) (addr + 1), (eef_data_t) (bigendi >> 8));
}

static void
record_write (eef_addr_t address, eef_data_t before, eef_data_t after,
              gboolean port)
{
  EefWrite *write;

  if (!active_instruction ||
      active_instruction->write_count >= G_N_ELEMENTS (active_instruction->writes))
    return;

  write = &active_instruction->writes[active_instruction->write_count++];
  *write = (EefWrite) { address, before, after, port };
}

void
eef_mem_put (eef_addr_t address, eef_data_t data)
{
  record_write (address, sys.mem[address], data, FALSE);
  sys.mem[address] = data;
}

/* reg pairs - x = 'B'(BC) or 'D'(DE) or 'H'(HL) */
void
eef_regpair_put (gchar x, eef_addr_t data)
{
  eef_data_t h, l;
  eef_split16 (data, &h, &l);

  switch (x)
	{
	case 'B':
	  sys.reg.b = h;
	  sys.reg.c = l;
	  break;

	case 'D':
	  sys.reg.d = h;
	  sys.reg.e = l;
	  break;

	case 'H':
	  sys.reg.h = h;
	  sys.reg.l = l;
	  break;

	case 'S':
	  sys.reg.sph = h;
	  sys.reg.spl = l;
	  break;

	default:
	  g_assert (!err_regname);
	  break;
	}
}

/* reg pairs - x = 'B'(BC) or 'D'(DE) or 'H'(HL) */
eef_addr_t
eef_regpair_get (gchar x)
{
  switch (x)
	{
	case 'B':
	  return eef_join16 (sys.reg.b, sys.reg.c);

	case 'D':
	  return eef_join16 (sys.reg.d, sys.reg.e);

	case 'H':
	  return eef_join16 (sys.reg.h, sys.reg.l);

	case 'S':
	  return eef_join16 (sys.reg.sph, sys.reg.spl);

	}
  g_assert (!err_regname);
  return 0;
}

eef_data_t *
eef_loc_of_reg (gchar x)
{
  switch (x)
	{
	case 'A':
	  return &sys.reg.a;
	case 'B':
	  return &sys.reg.b;
	case 'C':
	  return &sys.reg.c;
	case 'D':
	  return &sys.reg.d;
	case 'E':
	  return &sys.reg.e;
	case 'H':
	  return &sys.reg.h;
	case 'L':
	  return &sys.reg.l;
	case 'M':
	  return NULL;
	}
  g_assert (!err_regname);
  return NULL;
}

void
eef_loc_of_regpair (gchar x, eef_data_t ** h, eef_data_t ** l)
{
  switch (x)
	{
	case 'B':
	  *h = &sys.reg.b;
	  *l = &sys.reg.c;
	  break;
	case 'D':
	  *h = &sys.reg.d;
	  *l = &sys.reg.e;
	  break;
	case 'H':
	  *h = &sys.reg.h;
	  *l = &sys.reg.l;
	  break;
	case 'S':
	  *h = &sys.reg.sph;
	  *l = &sys.reg.spl;
	  break;
	case 'P':
	  *h = &sys.reg.pswh;
	  *l = &sys.reg.pswl;
	  g_warning ("Unwanted %c reached", x);
	  break;
	case 'M':
	  *h = NULL;
	  *l = NULL;
	  break;
	default:
	  g_critical (_("Unwanted %c reached"), x);
	  g_assert (!err_regname);
	}

  return;
}

void
eef_pc_set (eef_addr_t val)
{
  eef_data_t h, l;

  eef_split16 (val, &h, &l);
  sys.reg.pch = h;
  sys.reg.pcl = l;
}

eef_addr_t
eef_pc_get (void)
{
  return eef_join16 (sys.reg.pch, sys.reg.pcl);
}

void
eef_stack_push_byte (eef_data_t data)
{
  eef_regpair_put ('S', eef_regpair_get ('S') - 1);
  eef_mem_put (eef_regpair_get ('S'), data);
}

eef_data_t
eef_stack_pop_byte (void)
{
  eef_regpair_put ('S', eef_regpair_get ('S') + 1);
  return sys.mem[(eef_addr_t) (eef_regpair_get ('S') - 1)];
}

/* calls stack changed callback */
void
eef_call_stack_cb (gboolean pushed, gchar x)
{
  if (stack_cb)
	(*stack_cb) (eef_join16 (sys.reg.sph, sys.reg.spl), pushed,
			     x);
}

void
eef_save_pc_into_stack (void)
{
  eef_stack_push_byte (sys.reg.pch);
  eef_stack_push_byte (sys.reg.pcl);

  eef_call_stack_cb (TRUE, 'P');
}

void
eef_peek_pc_from_stack (void)
{
  sys.reg.pcl = eef_stack_pop_byte ();
  sys.reg.pch = eef_stack_pop_byte ();

  eef_call_stack_cb (FALSE, 'P');
}

eef_data_t
eef_port_get (eef_data_t addr)
{
  return sys.io[addr];
}

void
eef_port_put (eef_data_t addr, eef_data_t data)
{
  record_write (addr, sys.io[addr], data, TRUE);
  sys.io[addr] = data;
}

void
eef_interrupt_enable (gboolean val)
{
  sys.int_enable = val;
}

static gboolean
eef_fetch_pcinc_execute (eef_addr_t *executed_bytes, gboolean *is_halt_inst)
{
  const eef_addr_t address = eef_pc_get ();
  const eef_data_t opcode = sys.mem[address];
  const gint length = eef_instruction_length (opcode);
  EefInstructionTrace instruction = { 0 };
  eef_addr_t consumed;
  gboolean success;

  if (instruction_cb)
    {
      instruction.address = address;
      instruction.opcode = opcode;
      instruction.length = length;
      instruction.operand = length == 3 ? eef_mem16_get (address + 1) :
                            length == 2 ? sys.mem[(eef_addr_t) (address + 1)] : 0;
      instruction.before_reg = sys.reg;
      instruction.before_flag = sys.flag;
      instruction.before_interrupt_enable = sys.int_enable;
      instruction.write_count = 0;
      active_instruction = &instruction;
    }

  eef_pc_set (address + length);
  success = eef_inst_execute (address, &consumed, is_halt_inst);
  active_instruction = NULL;

  if (!success || consumed + 1 != length)
    {
      eef_pc_set (address);
      return FALSE;
    }

  *executed_bytes = length;
  if (instruction_cb)
    instruction_cb (&instruction);
  return TRUE;
}

void
eef_execution_start (EefExecution *execution, eef_addr_t address)
{
  *execution = (EefExecution) { address, 0, TRUE };
  eef_pc_set (address);
}

EefExecutionResult
eef_execution_slice (EefExecution *execution, guint instruction_limit)
{
  for (guint i = 0; i < instruction_limit; ++i)
    {
      const eef_addr_t address = eef_pc_get ();
      eef_addr_t bytes;
      gboolean halted;

      if (!execution->first && trace_cb &&
          !trace_cb (address, execution->previous_address, FALSE))
        return EEF_EXECUTION_PAUSED;

      execution->first = FALSE;
      execution->previous_address = address;
      if (!eef_fetch_pcinc_execute (&bytes, &halted))
        return EEF_EXECUTION_ERROR;

      execution->executed_bytes += bytes;
      if (halted)
        {
          if (trace_cb)
            trace_cb (0, 0, TRUE);
          return EEF_EXECUTION_HALTED;
        }
    }

  return EEF_EXECUTION_MORE;
}

gboolean
eef_execute_from (eef_addr_t sa, eef_addr_t *executed_bytes, eef_addr_t max_bytes)
{
  EefExecution execution;
  EefExecutionResult result;
  (void) max_bytes;

  eef_execution_start (&execution, sa);
  do
    result = eef_execution_slice (&execution, 1024);
  while (result == EEF_EXECUTION_MORE);

  EEF_SET_PTR (executed_bytes, execution.executed_bytes);
  return result != EEF_EXECUTION_ERROR;
}

void
eef_load_mem_block (gpointer mem_block)
{
  EefMemBlock *block = (EefMemBlock *) mem_block;
  g_return_if_fail (block != NULL);
  g_return_if_fail (block->size <= sizeof sys.mem - block->start_addr);
  memcpy (sys.mem + block->start_addr, block->buffer, block->size);
}

void
eef_set_trace_callback (EefTraceCallback cb)
{
  trace_cb = cb;
}

void
eef_set_instruction_callback (EefInstructionCallback cb)
{
  instruction_cb = cb;
}

void
eef_set_stack_callback (EefStackModifiedCallBack cb)
{
  stack_cb = cb;
}

eef_data_t
eef_get_op_at_addr (eef_addr_t addr)
{
  return sys.mem[addr];
}


gboolean
eef_is_call_instr (eef_data_t op)
{
  switch (op)
	{
	case 0xd4:
	case 0xc4:
	case 0xf4:
	case 0xec:
	case 0xe4:
	case 0xcc:
	case 0xcd:
	case 0xdc:
	case 0xfc:
	  return TRUE;
	}
  return FALSE;
}

gboolean
eef_is_ret_instr (eef_data_t op)
{
  switch (op)
    {
    case 0xC0: /* RNZ */
    case 0xC8: /* RZ */
    case 0xC9: /* RET */
    case 0xD0: /* RNC */
    case 0xD8: /* RC */
    case 0xE0: /* RPO */
    case 0xE8: /* RPE */
    case 0xF0: /* RP */
    case 0xF8: /* RM */
      return TRUE;
    default:
      return FALSE;
    }
}

gchar
eef_regpair_get_another (gchar x)
{
  switch (x)
	{
	case 'B':
	  return 'C';
	case 'D':
	  return 'E';
	case 'H':
	  return 'L';
	case 'S':
	  return 'P';
	}
  g_assert_not_reached ();
  return 0; /* supress warning */
}

/* Position of flag in flag register 
   sz0h0p1c
*/
#define C_FLAG_POSITION 0x01
#define AC_FLAG_POSITION 0x10
#define P_FLAG_POSITION 0x04
#define Z_FLAG_POSITION 0x40
#define S_FLAG_POSITION 0x80
/* Default value of flag register */
#define DEFAULT_FLAG 0x02

eef_data_t 
eef_flag_to_data (EefFlag flag)
{
  eef_data_t td;
  td = DEFAULT_FLAG;
  td |= (0 == flag.c) ? 0 : C_FLAG_POSITION;
  td |= (0 == flag.ac) ? 0 : AC_FLAG_POSITION;
  td |= (0 == flag.p) ? 0 : P_FLAG_POSITION;
  td |= (0 == flag.z) ? 0 : Z_FLAG_POSITION;
  td |= (0 == flag.s) ? 0 : S_FLAG_POSITION;
        
  return td;
  /*return DEFAULT_FLAG | 
	((0 == flag.c) ? 0 : C_FLAG_POSITION) |
	((0 == flag.ac) ? 0 : AC_FLAG_POSITION) | 
	((0 == flag.p) ? 0 : P_FLAG_POSITION) | 
	((0 == flag.z) ? 0 : Z_FLAG_POSITION) | 
	((0 == flag.s) ? 0 : S_FLAG_POSITION);*/
}

//EefFlag *
void
eef_data_to_flag (eef_data_t from, EefFlag *flag)
{       
  /*	flag.c  = (0 == (from && C_FLAG_POSITION)) ? 0 : 1;
		flag.ac = (0 == (from && AC_FLAG_POSITION)) ? 0 : 1;
		flag.p  = (0 == (from && P_FLAG_POSITION)) ? 0 : 1;
		flag.s  = (0 == (from && S_FLAG_POSITION)) ? 0 : 1;
		flag.z  = (0 == (from && Z_FLAG_POSITION)) ? 0 : 1;*/

  //	EefFlag * flag;
	
  flag->c  = (0 == (from & C_FLAG_POSITION)) ? 0 : 1;
  flag->ac = (0 == (from & AC_FLAG_POSITION)) ? 0 : 1;
  flag->p  = (0 == (from & P_FLAG_POSITION)) ? 0 : 1;
  flag->s  = (0 == (from & S_FLAG_POSITION)) ? 0 : 1;
  flag->z  = (0 == (from & Z_FLAG_POSITION)) ? 0 : 1; 
	
  //	return flag;
}
