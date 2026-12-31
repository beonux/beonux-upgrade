# SPDX-FileCopyrightText: 2026 Sebastien Rousseau and Beonux contributors
# SPDX-License-Identifier: MIT OR Apache-2.0
_beonux_upgrade() {
    local word=${COMP_WORDS[COMP_CWORD]}
    COMPREPLY=()
    case ${COMP_WORDS[COMP_CWORD - 1]} in
    --source) mapfile -t COMPREPLY < <(compgen -f -- "$word") ;;
    --sha256) mapfile -t COMPREPLY < <(:) ;;
    *) mapfile -t COMPREPLY < <(compgen -W 'status check apply rollback recovery verify health note parts clean --json --dry-run --reboot --source --sha256 --version -V --help -h' -- "$word") ;;
    esac
}
complete -o filenames -F _beonux_upgrade beonux-upgrade
