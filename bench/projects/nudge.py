"""toolshed: the `nudge` request (benchmark D). See toolshed.py."""

from projects import buried, toolshed

globals().update(buried.request(toolshed, "nudge"))
