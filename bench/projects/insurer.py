"""toolshed: the `insurer` request (benchmark D). See toolshed.py."""

from projects import buried, toolshed

globals().update(buried.request(toolshed, "insurer"))
