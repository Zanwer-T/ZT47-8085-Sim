# Modified for AZ47 8085 Sim on 2026-12-09 to build the shared file workflow, themes, and debugger.
assembler_sources = [
'8085-asm.c',
'8085.c',
'8085-instructions.c',
'8085-link.c',
'8085-memblock.c',
'asm-ds-symtable.c',
'asm-err-comm.c',
'asm-genobj.c',
'asm-gensym.c',
'asm-id.c',
'asm-source.c',
'asm-token.c'
]

workbench_sources = assembler_sources + [
'asm-id-info.c',
'asm-listing.c',
'bridge.c',
'callbacks.c',
'file-op.c',
'gui-app.c',
'gui-debugger.c',
'gui-editor.c',
'gui-input-symbol.c',
'gui-keybinds.c',
'gui-keypad.c',
'gui-list-data.c',
'gui-list-io.c',
'gui-list-memory.c',
'gui-list-message.c',
'gui-list-stack.c',
'gui-theme.c',
'gui-view.c',
'memory-input.c',
'interface.c',
'support.c'
]

compiler = meson.get_compiler('c')
compiler.has_header('libintl.h')
compiler.has_header('stdlib.h')
compiler.has_header('string.h')
compiler.has_header('unistd.h')
compiler.has_function('memset')
compiler.has_function('setlocale')
compiler.has_function('strtol')
compiler.has_function('strtoul')

gtkdep = dependency(gtk_api, version : '>=' + gtk_required)
gtksourceviewdep = dependency(gtksourceview_api, version : '>=' + gtksourceview_required)

gnusim8085_dependencies = [gtkdep, gtksourceviewdep]
if host_machine.system() != 'windows'
  dldep = compiler.find_library('dl', required : false)
  if dldep.found()
    gnusim8085_dependencies += [dldep]
  endif
endif

if get_option('enable-gio')
  giodep = dependency('gio-2.0')
  gnusim8085_dependencies += [giodep]
  workbench_sources += ['file-op-gio.c']
endif

app_executable = 'gnusim8085'
win_resources = []
if host_machine.system() == 'windows'
  app_executable = 'ZT47-8085-Sim'
  windows_mod = import('windows')
  win_resources = windows_mod.compile_resources('zt47.rc')
endif

executable(
  app_executable,
  workbench_sources + ['main.c'] + win_resources,
  include_directories: include_directories('..'),
  dependencies : gnusim8085_dependencies,
  gui_app : true,
  install : true
)

test('assembler', executable(
  'test-assembler',
  assembler_sources + ['test-assembler.c'],
  include_directories : include_directories('..'),
  dependencies : dependency('glib-2.0')
))

test('workbench', executable(
  'test-workbench',
  workbench_sources + ['test-workbench.c'],
  include_directories : include_directories('..'),
  dependencies : gnusim8085_dependencies
), timeout : 60)
