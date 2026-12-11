# macOS App Bundle configuration (supports both Apple Silicon /opt/homebrew and Intel /usr/local)
infoplistconf = configuration_data()
infoplistconf.set('PACKAGE', packagename)
infoplistconf.set('VERSION', meson.project_version())
infoplistconf.set('COPYRIGHT_STRING', 'Copyright (C) 2003-2026 GNUSim8085 &amp; ZT47 Contributors (GPL-2.0+)')
configure_file(
  input : 'Info.plist.in',
  output : 'Info.plist',
  configuration : infoplistconf,
  install_dir : 'Contents'
)

install_data('gnusim8085.sh', install_dir : bindir, install_mode : 'rwxr-xr-x')
