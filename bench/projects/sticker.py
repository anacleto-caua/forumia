"""foodbank: the `sticker` request (benchmark D). See foodbank.py."""

from projects import foodbank

globals().update(foodbank.request("sticker"))
