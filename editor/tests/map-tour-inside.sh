#!/bin/bash
exec "$(dirname "$(realpath "$0")")/tour" "$1" inside 1024 768
