# Modified for AZ47 8085 Sim on 2026-12-09.
editor_data_dir = join_paths(get_option('datadir'), meson.project_name())
install_data('8085asm.lang', install_dir : editor_data_dir)
install_data('styles/az47-light.xml', 'styles/az47-dark.xml', 'styles/zt47-emerald.xml', 'styles/az47-contrast.xml',
  'styles/zt47-one-dark-pro.xml', 'styles/zt47-dracula.xml', 'styles/zt47-tokyo-night.xml',
  'styles/zt47-catppuccin.xml', 'styles/zt47-github-theme.xml', 'styles/zt47-monokai-pro.xml',
  'styles/zt47-solarized-dark.xml', 'styles/zt47-night-owl.xml',
  'styles/zt47-midnight.xml', 'styles/zt47-amber.xml', 'styles/zt47-solarized.xml',
  'styles/zt47-forest.xml', 'styles/zt47-plum.xml', 'styles/zt47-rosewood.xml',
  'styles/zt47-arctic.xml', 'styles/zt47-coffee.xml',
  'styles/zt47-nordic.xml', 'styles/zt47-gruvbox.xml',
  'styles/zt47-phosphor.xml', 'styles/zt47-sepia.xml',
  install_dir : join_paths(editor_data_dir, 'styles'))
if get_option('build-macos-app') == false
install_data('gnusim8085.appdata.xml', install_dir : join_paths(get_option('datadir'), 'metainfo'))
endif
