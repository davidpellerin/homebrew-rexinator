#!/bin/sh
# One tab, three named side-by-side panes, equal widths.
#
#   +-----------+-----------+-----------+
#   | LEFT_PANE |MIDDLE_PANE|RIGHT_PANE |
#   +-----------+-----------+-----------+

# Left pane: `rex run` opens a new tab whose first pane is the left one.
LEFT_PANE=$(rex run --label left -- zsh -l)

# Middle pane: split the left pane to the right. The new pane takes 67% of
# the width, leaving the left pane with 1/3 of the tab.
MIDDLE_PANE=$(rex split -b "$LEFT_PANE" --split=right --ratio 67 --label middle -- zsh -l)

# Right pane: split the middle pane in half, so each pane ends up with 1/3.
RIGHT_PANE=$(rex split -b "$MIDDLE_PANE" --split=right --ratio 50 --label right -- zsh -l)

# Print the right pane's ID, as the original script did.
echo "$RIGHT_PANE"
