# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
complete -c beonux-update -f
complete -c beonux-update -l about -d 'Show what this version is made of'
complete -c beonux-update -l try-once -d 'Install a version and start it once'
complete -c beonux-update -l keep -d 'Keep the version that runs'
complete -c beonux-update -l return-previous -d 'Start the version before from now on'
complete -c beonux-update -l efi -x -a '(__fish_complete_directories)' -d 'The folder of the start partition'
complete -c beonux-update -l dry-run -d 'Say what would be done'
complete -c beonux-update -l help -s h -d 'Show the help'
complete -c beonux-update -l version -s V -d 'Show the version'
