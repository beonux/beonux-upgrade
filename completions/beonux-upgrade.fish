# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
complete -c beonux-upgrade -f
complete -c beonux-upgrade -n __fish_use_subcommand -a status -d 'Show the versions on the disk'
complete -c beonux-upgrade -n __fish_use_subcommand -a check -d 'Look for a newer version'
complete -c beonux-upgrade -n __fish_use_subcommand -a apply -d 'Install a newer version beside this one'
complete -c beonux-upgrade -n __fish_use_subcommand -a rollback -d 'Start the version before from now on'
complete -c beonux-upgrade -n __fish_use_subcommand -a recovery -d 'Show or replace the recovery system'
complete -c beonux-upgrade -n __fish_use_subcommand -a verify -d 'Show how well this computer has started'
complete -c beonux-upgrade -n __fish_use_subcommand -a health -d 'Say whether the new version may be kept'
complete -c beonux-upgrade -n __fish_use_subcommand -a note -d 'Remember a version that did not pass'
complete -c beonux-upgrade -n __fish_use_subcommand -a clean -d 'Remove what is left of old versions'
complete -c beonux-upgrade -l json -d 'Answer in JSON'
complete -c beonux-upgrade -l dry-run -d 'Say what would be done'
complete -c beonux-upgrade -l reboot -d 'Restart when it is done'
complete -c beonux-upgrade -l source -r -F -d 'The new recovery system'
complete -c beonux-upgrade -l sha256 -x -d 'Its checksum'
complete -c beonux-upgrade -l version -s V -d 'Show the version, or name one'
complete -c beonux-upgrade -l help -s h -d 'Show the help'
