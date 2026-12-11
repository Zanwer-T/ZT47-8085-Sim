## Process this file with automake to produce Makefile.in
## Modified for AZ47 8085 Sim on 2026-12-09 to build the shared file workflow, themes, and debugger.

AM_CPPFLAGS = \
        -I$(top_srcdir) \
        $(GTK_CFLAGS) \
        $(GTKSOURCEVIEW_CFLAGS)

gnusim8085_CFLAGS =\
	 -DPACKAGE_DOC_DIR=\"$(docdir)\"

if WIN32
gnusim8085_CFLAGS += \
	 -DLOCALEDIR=\"locale\"\
        -mms-bitfields  \
        -mwindows
else
gnusim8085_CFLAGS += \
	 -DLOCALEDIR=\"$(localedir)\"
endif

bin_PROGRAMS = gnusim8085

gnusim8085_SOURCES = \
	callbacks.c\
	interface.c\
	main.c\
	support.c\
	callbacks.h\
	interface.h\
	support.h\
	8085.c\
	8085-instructions.c\
	8085-memblock.c\
	asm-ds-symtable.c\
	asm-err-comm.c\
	asm-source.c\
	asm-token.c\
	asm-id.c\
	asm-gensym.c\
	asm-genobj.c\
	8085-asm.c\
	file-op.c\
	file-op.h\
	gui-app.c\
	gui-debugger.c\
	gui-debugger.h\
	gui-editor.c\
	gui-theme.c\
	gui-theme.h\
	8085-link.c\
	gui-view.c\
	bridge.c\
	gui-list-io.c\
	gui-list-memory.c\
	memory-input.c\
	gui-list-message.c\
	gui-list-data.c\
	asm-listing.c\
	gui-list-stack.c\
	8085-asm.h\
	8085-instructions.h\
	8085-link.h\
	8085-memblock.h\
	8085.h\
	asm-ds-limits.h\
	asm-ds-symtable.h\
	asm-err-comm.h\
	asm-genobj.h\
	asm-gensym.h\
	asm-id.h\
	asm-listing.h\
	asm-source.h\
	asm-token.h\
	bridge.h\
	gui-app.h\
	gui-editor.h\
	gui-list-data.h\
	gui-list-io.h\
	gui-list-memory.h\
	memory-input.h\
	gui-list-message.h\
	gui-list-stack.h\
	gui-view.h\
	gui-keypad.h\
	gui-keypad.c\
	gui-input-symbol.h\
	gui-input-symbol.c\
	asm-id-info.h\
	asm-id-info.c

gnusim8085_LDFLAGS = 

gnusim8085_LDADD =  \
        $(GTK_LIBS)\
        $(GTKSOURCEVIEW_LIBS)

if USE_GIO
AM_CPPFLAGS += \
        $(GIO_CFLAGS)

gnusim8085_SOURCES += \
	file-op-gio.h\
	file-op-gio.c

gnusim8085_LDADD +=  \
        $(GIO_LIBS)
endif

LDADD = @LIBINTL@

EXTRA_DIST = test-assembler.c
