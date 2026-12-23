"""parish: the `queue` request (benchmark D). See parish.py."""

from projects import parish

globals().update(parish.request("queue"))
