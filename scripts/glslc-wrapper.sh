#!/usr/bin/env bash
# Work around shaderc 2026.5 / Vulkan SDK 1.4.370 rejecting duplicate
# RoundingModeRTE 16 execution modes emitted during spirv-opt (-O).
set -euo pipefail

real_glslc="${VV_REAL_GLSLC:-}"
if [[ -z "$real_glslc" ]]; then
    self="$(readlink -f "$0")"
    IFS=: read -ra path_dirs <<< "$PATH"
    for dir in "${path_dirs[@]}"; do
        candidate="$dir/glslc"
        if [[ -x "$candidate" && "$(readlink -f "$candidate")" != "$self" ]]; then
            real_glslc="$candidate"
            break
        fi
    done
fi

if [[ -z "$real_glslc" ]]; then
    echo "glslc-wrapper: glslc not found in PATH" >&2
    exit 127
fi

err_file="$(mktemp)"
trap 'rm -f "$err_file"' EXIT

if "$real_glslc" "$@" 2>"$err_file"; then
    cat "$err_file" >&2
    exit 0
fi
status=$?

if grep -q "RoundingModeRTE execution mode must not be specified multiple times" "$err_file"; then
    args=()
    for arg in "$@"; do
        [[ "$arg" == "-O" ]] && continue
        args+=("$arg")
    done
    exec "$real_glslc" "${args[@]}"
fi

cat "$err_file" >&2
exit "$status"
