#!/bin/bash
# Copyright (c) 2026 AI Venture Holdings LLC
# Licensed under the Business Source License 1.1
#
# CX Terminal Shell Integration for Bash
# Records the last failed command and its exit code for 'cx fix'.
#
# It does not capture the command's output: that would mean putting a pipe
# between every program and the terminal, which turns off colors and progress
# bars and can store secrets on disk. Pass the message yourself when it matters:
#   cx fix "permission denied on /var/www"
#
# Commands your shell keeps out of history (HISTCONTROL=ignorespace) are skipped.
# So is an immediate repeat of the same command under HISTCONTROL=ignoredups: bash
# gives both the same history entry, and the two cases cannot be told apart.

# Only run in interactive shells
if [[ $- != *i* ]]; then
    return
fi

__cx_record_failure() {
    local exit_code=$? entry number command
    entry=$(HISTTIMEFORMAT="" builtin history 1)
    if [[ $entry =~ ^[[:space:]]*([0-9]+)[*]?[[:space:]]+(.*)$ ]]; then
        number=${BASH_REMATCH[1]}
        command=${entry#*"$number"}
        command=${command#"${command%%[!* ]*}"}
        # Skip the first prompt, an empty Enter and unrecorded commands, where
        # the newest history entry is not the command that just ran. Skip Ctrl+C.
        # The text is compared too: with erasedups a new command can reuse a number.
        if [[ -n ${__cx_history_number-} && "$number $command" != "$__cx_history_number" ]] &&
            ((exit_code != 0 && exit_code != 130)) &&
            [[ ! $command =~ ^(cx|cx-terminal)[[:space:]]+fix ]]; then
            (
                umask 077
                mkdir -p "$HOME/.cx" && rm -f "$HOME/.cx/last_error" &&
                    printf 'Command: %s\nExit Code: %s\n' "$command" "$exit_code" >"$HOME/.cx/last_error"
            ) 2>/dev/null
        fi
        __cx_history_number="$number $command"
    else
        # History is still empty, so the next entry will be a new command.
        __cx_history_number=0
    fi
    # Later prompt hooks still need to see the command's own exit code.
    return "$exit_code"
}

if [[ ! "${PROMPT_COMMAND-}" =~ __cx_record_failure ]]; then
    PROMPT_COMMAND="__cx_record_failure${PROMPT_COMMAND:+; $PROMPT_COMMAND}"
fi
