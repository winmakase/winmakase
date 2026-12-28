#!/bin/bash
# What the program got, and when.
printf '%s %s\n' "$(date +%T.%3N)" "$(cat)"
