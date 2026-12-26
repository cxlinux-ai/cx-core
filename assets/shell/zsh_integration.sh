#!/bin/zsh
# Copyright (c) 2026 AI Venture Holdings LLC
# Licensed under the Business Source License 1.1
#
# CX Terminal Shell Integration for Zsh
# Records the last failed command and its exit code for 'cx fix'.
#
# It does not capture the command's output: that would mean putting a pipe
# between every program and the terminal, which turns off colors and progress
# bars and can store secrets on disk. Pass the message yourself when it matters:
#   cx fix "permission denied on /var/www"
#
# Commands that start with a space are skipped.

# Only run in interactive shells
if [[ ! -o interactive ]]; then
    return
fi

__cx_remember_command() {
    __cx_command=$1
}

__cx_record_failure() {
    local exit_code=$? command=${__cx_command-}
    __cx_command=
    # Empty after a bare Enter; 130 is Ctrl+C.
    if [[ -n $command && $command != ' '* ]] &&
        ((exit_code != 0 && exit_code != 130)) &&
        [[ ! $command =~ '^(cx|cx-terminal) +fix' ]]; then
        (
            umask 077
            mkdir -p "$HOME/.cx" && rm -f "$HOME/.cx/last_error" &&
                printf 'Command: %s\nExit Code: %s\n' "$command" "$exit_code" >"$HOME/.cx/last_error"
        ) 2>/dev/null
    fi
}

autoload -Uz add-zsh-hook
add-zsh-hook preexec __cx_remember_command
add-zsh-hook precmd __cx_record_failure
