#!/bin/bash
# Declare recipe timers. AlarmKit schedules nothing without a usage description.
set -euo pipefail
plutil -replace NSAlarmKitUsageDescription -string "List to Ladle sets the cooking timers you start from a recipe." "$1"
plutil -replace NSSupportsLiveActivities -bool true "$1"
