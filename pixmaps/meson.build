# Cross-platform icon installation (Windows, Linux hicolor scalable + 256x256, macOS .icns)
if host_machine.system() == 'windows'
  install_data('gnusim8085.ico', install_dir : join_paths(get_option('datadir'), 'pixmaps', 'gnusim8085'))
  install_data('gnusim8085.svg', install_dir : packagepixmapsdir)
  install_data('gnusim8085.png', install_dir : packagepixmapsdir)
  install_data('gnusim8085.ico', install_dir : packagepixmapsdir)
else
  install_data('gnusim8085.svg', install_dir : packagepixmapsdir)
  install_data('gnusim8085.png', install_dir : join_paths(get_option('datadir'), 'icons', 'hicolor', '256x256', 'apps'))
endif

if get_option('build-macos-app') == true
  install_data('gnusim8085.icns', install_dir : 'Contents/Resources')
  install_data('gnusim8085.png', install_dir : packagepixmapsdir)
endif
